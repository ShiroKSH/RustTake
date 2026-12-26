use crate::shared::tr;
use crate::{
    entities::{render::Studio, *},
    shared::Runtime,
};
use anyhow::{Result, bail, ensure};
use resvg::tiny_skia::Pixmap;
use std::{
    borrow::Cow,
    fs::File,
    io::{BufWriter, Write},
    path::Path,
};
use windows::{Win32::Media::MediaFoundation::*, core::HSTRING};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    Mp4,
    Gif,
}
impl Format {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Mp4 => "mp4",
            Self::Gif => "gif",
        }
    }
}
#[derive(Clone, Copy)]
pub struct Options {
    pub format: Format,
    pub side: u32,
    pub fps: u32,
    pub mb: u32,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            format: Format::Mp4,
            side: 1920,
            fps: 24,
            mb: 10,
        }
    }
}
pub struct Report {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bytes: u64,
}

pub fn save(
    path: &Path,
    clip: &Clip,
    edit: &Edit,
    opt: Options,
    mut progress: impl FnMut(u32, u32) -> Result<()>,
) -> Result<Report> {
    ensure!(
        edit.start < edit.end && edit.end <= clip.duration,
        tr("The selection is empty", "Пустой фрагмент")
    );
    ensure!(
        opt.side >= 64 && (1..=60).contains(&opt.fps),
        tr("Invalid export settings", "Параметры экспорта недопустимы")
    );
    let limit = if opt.mb == 0 {
        u64::MAX
    } else {
        u64::from(opt.mb) * 1_000_000
    };
    let (mut width, mut height) = fit(clip.w, clip.h, opt.side);
    let mut fps = opt.fps;
    let budget = (limit as f64 * 7_200.0 / edit.length() as f64).min(32_000_000.) as u32;
    let mut bps = budget
        .min((width as f64 * height as f64 * fps as f64 * 0.23) as u32)
        .max(64_000);
    let _runtime = Runtime::init()?;
    for pass in 1..=10 {
        progress(pass, 0)?;
        let tmp = tempfile::Builder::new()
            .prefix(".rusttake-")
            .suffix(&format!(".{}", opt.format.extension()))
            .tempfile_in(path.parent().unwrap_or_else(|| Path::new(".")))?
            .into_temp_path();
        let count = (u64::from(edit.length()) * fps as u64)
            .div_ceil(1000)
            .max(1) as u32;
        let mut render = Studio::new(width, height, &edit.style);
        let warmup = if opt.format == Format::Gif {
            count.min(8)
        } else {
            0
        };
        let mut rendered = 0;
        let mut next = |i: u32| -> Result<Pixmap> {
            progress(pass, 100 * rendered / (count + warmup))?;
            rendered += 1;
            let ms = edit.start + (i as f64 * 1000. * edit.speed as f64 / fps as f64) as u32;
            render.render(clip, edit, ms.min(edit.end - 1))
        };
        match opt.format {
            Format::Gif => animated(&tmp, width, height, fps, count, limit, &mut next)?,
            Format::Mp4 => mp4(&tmp, (width, height), fps, bps, count, &mut next).map_err(|e| {
                if e.is::<windows::core::Error>() {
                    e.context(tr(
                        "H.264 encoding failed. Check whether the Media Feature Pack is installed.",
                        "Не удалось записать H.264. Проверьте наличие Media Feature Pack",
                    ))
                } else {
                    e
                }
            })?,
        }
        let bytes = tmp.metadata()?.len();
        ensure!(
            bytes > 0,
            tr(
                "The encoder returned an empty file",
                "Кодировщик вернул пустой файл"
            )
        );
        if bytes <= limit {
            progress(pass, 100)?;
            tmp.persist(path).map_err(|e| e.error)?;
            return Ok(Report {
                width,
                height,
                fps,
                bytes,
            });
        }
        let ratio = limit as f64 / bytes as f64;
        bps = ((bps as f64 * ratio * 0.88) as u32).max(32_000);
        if pass % 2 == 0 || opt.format == Format::Gif {
            let k = (ratio.sqrt() * 0.88).clamp(0.42, 0.84);
            if fps > 8 && pass % 2 == 0 {
                fps = (fps * 2 / 3).max(8);
            }
            let side = ((width.max(height) as f64 * k) as u32).max(96);
            (width, height) = fit(clip.w, clip.h, side);
        }
    }
    bail!(tr(
        "Trim the clip or increase the file size limit.",
        "Лимит слишком мал. Сократите фрагмент или увеличьте размер файла"
    ))
}

struct Media;
impl Drop for Media {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
        }
    }
}
fn mp4(
    path: &Path,
    (w, h): (u32, u32),
    fps: u32,
    bitrate: u32,
    count: u32,
    mut next: impl FnMut(u32) -> Result<Pixmap>,
) -> Result<()> {
    unsafe {
        MFStartup(MF_VERSION, MFSTARTUP_LITE)?;
        let _media = Media;
        let sink = MFCreateSinkWriterFromURL(&HSTRING::from(path.as_os_str()), None, None)?;
        let video = |kind: &windows::core::GUID| -> Result<IMFMediaType> {
            let ty = MFCreateMediaType()?;
            ty.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            ty.SetGUID(&MF_MT_SUBTYPE, kind)?;
            ty.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
            ty.SetUINT64(&MF_MT_FRAME_SIZE, ((w as u64) << 32) | h as u64)?;
            ty.SetUINT64(&MF_MT_FRAME_RATE, ((fps as u64) << 32) | 1)?;
            ty.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1)?;
            Ok(ty)
        };
        let output = video(&MFVideoFormat_H264)?;
        output.SetUINT32(&MF_MT_AVG_BITRATE, bitrate)?;
        let stream = sink.AddStream(&output)?;
        let input = video(&MFVideoFormat_NV12)?;
        input.SetUINT32(&MF_MT_DEFAULT_STRIDE, w)?;
        sink.SetInputMediaType(stream, &input, None)?;
        sink.BeginWriting()?;
        let bytes = w * h * 3 / 2;
        let clock = |i: u32| i as i64 * 10_000_000 / fps as i64;
        for i in 0..count {
            let map = next(i)?;
            let buf = MFCreateMemoryBuffer(bytes)?;
            let mut addr = std::ptr::null_mut();
            buf.Lock(&mut addr, None, None)?;
            // A fresh MF buffer stays locked only while filling its tightly packed NV12 planes.
            nv12(
                map.data(),
                w as usize,
                h as usize,
                std::slice::from_raw_parts_mut(addr, bytes as usize),
            );
            buf.Unlock()?;
            buf.SetCurrentLength(bytes)?;
            let sample = MFCreateSample()?;
            sample.AddBuffer(&buf)?;
            sample.SetSampleTime(clock(i))?;
            sample.SetSampleDuration(clock(i + 1) - clock(i))?;
            sink.WriteSample(stream, &sample)?;
        }
        sink.Finalize()?;
    }
    Ok(())
}
fn nv12(rgba: &[u8], w: usize, h: usize, planes: &mut [u8]) {
    let (y, uv) = planes.split_at_mut(w * h);
    for (p, luma) in rgba.as_chunks::<4>().0.iter().zip(y) {
        *luma = (((66 * p[0] as i32 + 129 * p[1] as i32 + 25 * p[2] as i32 + 128) >> 8) + 16) as u8;
    }
    for j in (0..h).step_by(2) {
        for i in (0..w).step_by(2) {
            let base = (j * w + i) * 4;
            let sample = |k: usize| {
                let a = base + k;
                let b = a + 4 * w;
                (rgba[a] as i32 + rgba[a + 4] as i32 + rgba[b] as i32 + rgba[b + 4] as i32 + 2) / 4
            };
            let (r, g, b) = (sample(0), sample(1), sample(2));
            let offset = j / 2 * w + i;
            uv[offset] = (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128) as u8;
            uv[offset + 1] = (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128) as u8;
        }
    }
}
fn bin(p: &[u8]) -> usize {
    ((p[0] as usize >> 3) << 10) | ((p[1] as usize >> 3) << 5) | (p[2] as usize >> 3)
}
fn rgb(i: usize) -> [i32; 3] {
    [
        (i >> 10) as i32 * 8 + 4,
        ((i >> 5) & 31) as i32 * 8 + 4,
        (i & 31) as i32 * 8 + 4,
    ]
}

// Weighted median cut and a reusable 15-bit lookup table keep static regions stable between frames.
fn palette(hist: &[usize]) -> (Vec<u8>, Vec<u8>) {
    let mut groups = vec![(0..32768).filter(|&x| hist[x] != 0).collect::<Vec<usize>>()];
    while groups.len() < 255 {
        let Some((id, _)) = groups
            .iter()
            .enumerate()
            .filter(|(_, v)| v.len() > 1)
            .max_by_key(|(_, v)| v.len() * v.iter().map(|&x| hist[x]).sum::<usize>())
        else {
            break;
        };
        let set = &mut groups[id];
        let mut lo = [255; 3];
        let mut hi = [0; 3];
        let mut total = 0;
        for &idx in set.iter() {
            let c = rgb(idx);
            total += hist[idx];
            for k in 0..3 {
                lo[k] = lo[k].min(c[k]);
                hi[k] = hi[k].max(c[k]);
            }
        }
        let axis = (0..3).max_by_key(|&k| hi[k] - lo[k]).unwrap();
        set.sort_unstable_by_key(|&x| rgb(x)[axis]);
        let mut half = 0;
        let split = set
            .iter()
            .position(|&x| {
                half += hist[x];
                half * 2 >= total
            })
            .unwrap_or(0)
            + 1;
        let b = set.split_off(split.min(set.len() - 1));
        groups.push(b);
    }
    let mut colors = vec![];
    for group in groups {
        let mut sums = [0; 3];
        let mut total = 0;
        for x in group {
            total += hist[x];
            for (sum, component) in sums.iter_mut().zip(rgb(x)) {
                *sum += hist[x] * component as usize;
            }
        }
        for sum in sums {
            colors.push((sum / total.max(1)) as u8);
        }
    }
    let lookup = (0..32768)
        .map(|v| {
            let [r, g, b] = rgb(v);
            colors
                .as_chunks::<3>()
                .0
                .iter()
                .enumerate()
                .min_by_key(|(_, p)| {
                    2 * (r - p[0] as i32).pow(2)
                        + 3 * (g - p[1] as i32).pow(2)
                        + (b - p[2] as i32).pow(2)
                })
                .unwrap()
                .0 as u8
        })
        .collect();
    colors.resize(768, 0);
    (colors, lookup)
}
fn animated(
    path: &Path,
    w: u32,
    h: u32,
    fps: u32,
    count: u32,
    limit: u64,
    mut next: impl FnMut(u32) -> Result<Pixmap>,
) -> Result<()> {
    let mut hist = vec![0usize; 32768];
    let steps = count.min(8);
    for k in 0..steps {
        let px = next(k * (count - 1) / (steps - 1).max(1))?;
        for p in px.data().as_chunks::<4>().0.iter().step_by(7) {
            hist[bin(p)] += 1;
        }
    }
    let (colors, lookup) = palette(&hist);
    let file = File::create(path)?;
    let mut enc = gif::Encoder::new(BufWriter::new(&file), w as u16, h as u16, &colors)?;
    enc.set_repeat(gif::Repeat::Infinite)?;
    let mut last = vec![255; (w * h) as usize];
    let (w, h) = (w as usize, h as usize);
    let hundredths = |i: u32| (100 * i + fps / 2) / fps;
    for i in 0..count {
        let map = next(i)?;
        let mut idx = Vec::with_capacity(w * h);
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for (j, p) in map.data().as_chunks::<4>().0.iter().enumerate() {
            let c = lookup[bin(p)];
            if c == last[j] {
                idx.push(255);
                continue;
            }
            last[j] = c;
            idx.push(c);
            x0 = x0.min(j % w);
            x1 = x1.max(j % w);
            y0 = y0.min(j / w);
            y1 = y1.max(j / w);
        }
        if x0 == w {
            x0 = 0;
            y0 = 0;
        }
        let delta: Vec<u8> = (y0..=y1)
            .flat_map(|y| idx[y * w + x0..=y * w + x1].iter().copied())
            .collect();
        enc.write_frame(&gif::Frame {
            left: x0 as u16,
            top: y0 as u16,
            width: (x1 - x0 + 1) as u16,
            height: (y1 - y0 + 1) as u16,
            delay: (hundredths(i + 1) - hundredths(i)) as u16,
            dispose: gif::DisposalMethod::Keep,
            transparent: Some(255),
            buffer: Cow::Owned(delta),
            ..Default::default()
        })?;
        if i % 10 == 0 && file.metadata()?.len() > limit {
            break;
        }
    }
    enc.into_inner()?.flush()?;
    Ok(())
}
