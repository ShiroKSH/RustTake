use crate::shared::tr;
use crate::{entities::*, shared::Runtime};
use anyhow::{Context, Result, ensure};
use regex::Regex;
use std::sync::{Arc, LazyLock};
use windows::{
    Globalization::Language,
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::Buffer,
    Win32::System::WinRT::IBufferByteAccess,
    core::{HSTRING, Interface},
};

static MAIL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)[\pL\d._%+\-]+[@＠][\pL\d.\-]+[.][\pL]{2,}").unwrap());
static PASSWORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(pass(w(or)?d|code|phrase)|парол|пинкод|pwd[:=]|[●•*]{5,})").unwrap()
});
static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(api[_-]?key|authorization|access[_-]?key|token|bearer|секрет|токен|ключapi|secret|github_pat_|gh[pousr][_-]|sk[-_][a-z0-9_\-]{8,}|eyj[\w-]{10,}\.[\w.-]+)").unwrap()
});
static OPAQUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[a-zA-Z0-9_+/=-]{28,}").unwrap());
fn kind(line: &str) -> Option<&'static str> {
    let s = line.split_whitespace().collect::<String>();
    if PASSWORD.is_match(&s) {
        Some(tr("Password", "Пароль"))
    } else if TOKEN.is_match(&s)
        || OPAQUE
            .find_iter(line)
            .any(|s| s.as_str().bytes().any(|c| c.is_ascii_digit()))
    {
        Some(tr("Token", "Токен"))
    } else if MAIL.is_match(&s) {
        Some(tr("Email", "Почта"))
    } else {
        None
    }
}
pub fn scan(
    clip: &Clip,
    thorough: bool,
    mut progress: impl FnMut(u32) -> Result<()>,
) -> Result<Vec<Cover>> {
    let _runtime = Runtime::init()?;
    let mut engines = vec![];
    for tag in ["en-US", "ru-RU"] {
        if let Ok(engine) =
            OcrEngine::TryCreateFromLanguage(&Language::CreateLanguage(&HSTRING::from(tag))?)
        {
            engines.push(engine);
        }
    }
    if engines.is_empty() {
        engines.push(OcrEngine::TryCreateFromUserProfileLanguages().context(tr(
            "Install a Windows OCR language pack",
            "Установите компонент распознавания текста Windows",
        ))?);
    }
    let mut covers = vec![];
    let interval = if thorough {
        0
    } else {
        400u32.max(clip.duration / 160)
    };
    let mut due = 0;
    let mut prev: Option<&Arc<Vec<u8>>> = None;
    for (i, f) in clip.frames.iter().enumerate() {
        if f.ms < due && i != clip.frames.len() - 1 {
            continue;
        }
        progress((100 * i / clip.frames.len()) as u32)?;
        if prev.is_some_and(|p| Arc::ptr_eq(p, &f.photo)) {
            continue;
        }
        prev = Some(&f.photo);
        due = f.ms + interval;
        let rgb = f.decode()?;
        let (w, h) = rgb.dimensions();
        ensure!(
            w * h <= 4096 * 4096,
            tr(
                "The frame is too large to scan",
                "Кадр слишком большой для анализа"
            )
        );
        let bytes = w * h * 4;
        let buffer = Buffer::Create(bytes)?;
        buffer.SetLength(bytes)?;
        let access = buffer.cast::<IBufferByteAccess>()?;
        let addr = unsafe { access.Buffer()? };
        let bgra = unsafe { std::slice::from_raw_parts_mut(addr, bytes as usize) };
        for (src, dst) in rgb
            .as_raw()
            .as_chunks::<3>()
            .0
            .iter()
            .zip(bgra.as_chunks_mut::<4>().0)
        {
            dst.copy_from_slice(&[src[2], src[1], src[0], 255]);
        }
        let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
            &buffer,
            BitmapPixelFormat::Bgra8,
            w as i32,
            h as i32,
        )?;
        for engine in &engines {
            let result = engine.RecognizeAsync(&bitmap)?.join()?;
            for line in result.Lines()? {
                let Some(label) = kind(&line.Text()?.to_string_lossy()) else {
                    continue;
                };
                let (mut l, mut t, mut r, mut b) = (w as f32, h as f32, 0f32, 0f32);
                for word in line.Words()? {
                    let rect = word.BoundingRect()?;
                    l = l.min(rect.X);
                    t = t.min(rect.Y);
                    r = r.max(rect.X + rect.Width);
                    b = b.max(rect.Y + rect.Height);
                }
                if l >= r || t >= b {
                    continue;
                }
                let (w, h) = (w as f32, h as f32);
                let mut x = (l - 14.).max(0.);
                let y = (t - 9.).max(0.);
                // Cover the value field too when OCR recognizes its label but not the value.
                if label != tr("Email", "Почта") {
                    r = r.max(l + w * 0.43);
                    b += (b - t) * 2.1 + 14.;
                } else {
                    x = (x - 12.).max(0.);
                    r += 20.;
                }
                let area = Area {
                    x: x / w,
                    y: y / h,
                    w: ((r + 16.).min(w) - x) / w,
                    h: ((b + 9.).min(h) - y) / h,
                };
                merge(
                    &mut covers,
                    Cover {
                        area,
                        start: f.ms.saturating_sub(interval.max(160) + 80),
                        end: (f.ms + interval.max(160) + 160).min(clip.duration),
                        enabled: true,
                        label,
                    },
                );
            }
        }
        // Extend across skipped identical frames without keeping recognized strings.
        let mut j = i + 1;
        while j < clip.frames.len() && Arc::ptr_eq(&f.photo, &clip.frames[j].photo) {
            j += 1
        }
        let until = clip.frames.get(j).map_or(clip.duration, |q| q.ms);
        for mask in covers
            .iter_mut()
            .filter(|m| m.start <= f.ms && m.end >= f.ms)
        {
            mask.end = mask.end.max(until);
        }
    }
    progress(100)?;
    Ok(covers)
}
fn merge(covers: &mut Vec<Cover>, mask: Cover) {
    let b = mask.area;
    for m in covers.iter_mut().rev() {
        let a = m.area;
        if m.label == mask.label
            && m.end + 120 >= mask.start
            && (a.x - b.x).abs() < 0.035
            && (a.y - b.y).abs() < 0.023
        {
            let x = a.x.min(b.x);
            let y = a.y.min(b.y);
            m.area = Area {
                x,
                y,
                w: (a.x + a.w).max(b.x + b.w) - x,
                h: (a.y + a.h).max(b.y + b.h) - y,
            };
            m.end = m.end.max(mask.end);
            return;
        }
    }
    covers.push(mask);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detection() {
        for text in [
            "Password: example",
            "пароль от сайта",
            "mail dev @ example.org",
            "token = demo",
            "api_key = dummy",
        ] {
            assert!(kind(text).is_some(), "{text}")
        }
        assert_eq!(kind("Just a normal line"), None);
    }
}
