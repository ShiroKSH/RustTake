use crate::shared::tr;
mod overlay;
mod source;
use crate::{entities::*, shared::Runtime};
use anyhow::{Context, Result, bail, ensure};
use image::RgbImage;
use overlay::{Action, Bar};
pub use source::*;
use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    Graphics::{
        Capture::*,
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
        Imaging::SoftwareBitmap,
        SizeInt32,
    },
    Storage::Streams::Buffer,
    Win32::{
        Foundation::*,
        Graphics::{Direct3D::*, Direct3D11::*, Dxgi::IDXGIDevice},
        System::WinRT::{
            Direct3D11::CreateDirect3D11DeviceFromDXGIDevice,
            Graphics::Capture::IGraphicsCaptureItemInterop, IBufferByteAccess,
        },
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{Interface, factory},
};
const PIXEL: DirectXPixelFormat = DirectXPixelFormat::B8G8R8A8UIntNormalized;
pub struct Stream {
    device: IDirect3DDevice,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    target: Target,
    width: u32,
    height: u32,
    dim: SizeInt32,
    buffer: Buffer,
    origin: (u32, u32),
    crop: (u32, u32),
}
impl Drop for Stream {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}
impl Stream {
    pub fn open(target: Target, maximum: u32) -> Result<Self> {
        ensure!(
            GraphicsCaptureSession::IsSupported()?,
            tr(
                "Recording requires Windows Graphics Capture",
                "Для записи нужен Windows Graphics Capture"
            )
        );
        let (item, origin, crop) = unsafe {
            let interop = factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
            match target {
                Target::Window(hwnd) => {
                    let item: GraphicsCaptureItem = interop.CreateForWindow(hwnd)?;
                    let size = item.Size()?;
                    (item, (0, 0), (size.Width as u32, size.Height as u32))
                }
                Target::Screen(r) => {
                    let (monitor, bounds) = monitor_at(POINT {
                        x: r.left,
                        y: r.top,
                    })?;
                    ensure!(
                        r.left >= bounds.left
                            && r.top >= bounds.top
                            && r.bottom <= bounds.bottom
                            && r.right <= bounds.right,
                        tr(
                            "Select an area within one display",
                            "Выберите область в пределах одного монитора"
                        )
                    );
                    let item: GraphicsCaptureItem = interop.CreateForMonitor(monitor)?;
                    (
                        item,
                        ((r.left - bounds.left) as u32, (r.top - bounds.top) as u32),
                        ((r.right - r.left) as u32, (r.bottom - r.top) as u32),
                    )
                }
            }
        };
        let dim = item.Size()?;
        ensure!(
            dim.Width > 1
                && dim.Height > 1
                && dim.Width as i64 * dim.Height as i64 <= 67_108_864
                && crop.0 >= 16
                && crop.1 >= 16,
            tr("Unsupported capture size", "Неподходящий размер области")
        );
        let (width, height) = fit(crop.0.max(2) & !1, crop.1.max(2) & !1, maximum);
        let mut d3d = None;
        let device: IDirect3DDevice = unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut d3d),
                None,
                None,
            )?;
            let dx: IDXGIDevice = d3d
                .context(tr("Direct3D is unavailable", "Direct3D недоступен"))?
                .cast()?;
            CreateDirect3D11DeviceFromDXGIDevice(&dx)?.cast()?
        };
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&device, PIXEL, 2, dim)?;
        let session = pool.CreateCaptureSession(&item)?;
        session.SetIsCursorCaptureEnabled(false)?;
        let _ = session.SetMinUpdateInterval(windows::Foundation::TimeSpan { Duration: 320_000 });
        let buffer = Buffer::Create((dim.Width * dim.Height) as u32 * 4)?;
        session.StartCapture()?;
        Ok(Self {
            device,
            pool,
            session,
            target,
            width,
            height,
            dim,
            buffer,
            origin,
            crop,
        })
    }
    pub fn image(&mut self) -> Result<Option<RgbImage>> {
        let mut frame = match self.pool.TryGetNextFrame() {
            Err(e) if e.code() == E_POINTER || e.code().is_ok() => return Ok(None),
            Err(e) => return Err(e.into()),
            Ok(f) => f,
        };
        if let Ok(recent) = self.pool.TryGetNextFrame() {
            frame.Close()?;
            frame = recent;
        }
        let size = frame.ContentSize()?;
        if size.Width < 2 || size.Height < 2 {
            frame.Close()?;
            return Ok(None);
        }
        if self.dim != size {
            frame.Close()?;
            ensure!(
                matches!(self.target, Target::Window(_)),
                tr(
                    "The display resolution changed",
                    "Разрешение экрана изменилось"
                )
            );
            ensure!(
                size.Width as i64 * size.Height as i64 <= 67_108_864,
                tr("The window is too large", "Слишком большое окно")
            );
            self.pool.Recreate(&self.device, PIXEL, 2, size)?;
            self.dim = size;
            self.crop = (size.Width as u32, size.Height as u32);
            self.buffer = Buffer::Create((size.Width * size.Height) as u32 * 4)?;
            return Ok(None);
        }
        let bitmap = SoftwareBitmap::CreateCopyFromSurfaceAsync(&frame.Surface()?)?.join()?;
        frame.Close()?;
        bitmap.CopyToBuffer(&self.buffer)?;
        let access = self.buffer.cast::<IBufferByteAccess>()?;
        let pixels =
            unsafe { std::slice::from_raw_parts(access.Buffer()?, self.buffer.Length()? as usize) };
        let (w, h) = (self.width, self.height);
        let (dx, dy) = self.origin;
        let (sw, sh) = self.crop;
        ensure!(
            dx + sw <= size.Width as u32
                && dy + sh <= size.Height as u32
                && pixels.len() >= size.Width as usize * size.Height as usize * 4,
            tr("Invalid frame", "Некорректный кадр")
        );
        let mut img = RgbImage::new(w, h);
        let cols: Vec<usize> = (0..w).map(|x| ((dx + x * sw / w) * 4) as usize).collect();
        for (y, row) in img.as_mut().chunks_exact_mut(w as usize * 3).enumerate() {
            let src = &pixels[((dy + y as u32 * sh / h) * size.Width as u32 * 4) as usize..];
            for (p, &x) in row.as_chunks_mut::<3>().0.iter_mut().zip(&cols) {
                p.copy_from_slice(&[src[x + 2], src[x + 1], src[x]]);
            }
        }
        Ok(Some(img))
    }
}
const REPLAY_MS: u32 = 30_000;
pub struct Reel {
    frames: VecDeque<Frame>,
    bytes: usize,
    rolling: bool,
}
impl Reel {
    pub fn new(rolling: bool) -> Self {
        Self {
            frames: VecDeque::new(),
            bytes: 0,
            rolling,
        }
    }
    pub fn push(&mut self, frame: Frame) {
        let now = frame.ms;
        if !self
            .frames
            .back()
            .is_some_and(|p| Arc::ptr_eq(&p.photo, &frame.photo))
        {
            self.bytes += frame.photo.len();
        }
        self.frames.push_back(frame);
        if self.rolling {
            while self
                .frames
                .get(1)
                .is_some_and(|f| f.ms <= now.saturating_sub(REPLAY_MS))
            {
                let old = self.frames.pop_front().unwrap();
                if !Arc::ptr_eq(&old.photo, &self.frames[0].photo) {
                    self.bytes -= old.photo.len();
                }
            }
        }
    }
    pub fn finish(self, w: u32, h: u32, ms: u32) -> Result<Clip> {
        let cut = if self.rolling {
            ms.saturating_sub(REPLAY_MS)
        } else {
            0
        };
        let mut frames: Vec<_> = self.frames.into();
        if frames.is_empty() {
            bail!(tr("No frames were captured", "Не получено ни одного кадра"))
        }
        let skip = frames.partition_point(|f| f.ms <= cut).saturating_sub(1);
        frames.drain(..skip);
        for f in &mut frames {
            if f.ms < cut {
                f.mouse.press = false;
            }
            f.ms = f.ms.saturating_sub(cut);
        }
        frames[0].ms = 0;
        Clip::new(
            frames,
            w,
            h,
            (ms - cut).max(1),
            if self.rolling {
                tr("Replay", "Повтор")
            } else {
                tr("Recording", "Запись")
            },
        )
    }
}
pub fn record(
    mode: Mode,
    point: POINT,
    rolling: bool,
    control: Arc<AtomicU8>,
    status: impl FnMut(u32, bool) -> bool,
) -> Result<Option<Clip>> {
    let _runtime = Runtime::init()?;
    thread::sleep(Duration::from_millis(240));
    let target = match mode {
        Mode::Screen => Target::Screen(monitor_at(point)?.1),
        _ => match overlay::pick(mode, point, &control)? {
            Some(t) => t,
            None => return Ok(None),
        },
    };
    thread::sleep(Duration::from_millis(180));
    record_target(target, point, rolling, control, status)
}

pub(crate) fn record_target(
    target: Target,
    point: POINT,
    rolling: bool,
    control: Arc<AtomicU8>,
    mut status: impl FnMut(u32, bool) -> bool,
) -> Result<Option<Clip>> {
    let bar = Bar::new(point, rolling)?;
    let mut stream = Stream::open(target, 1920)
        .context(tr("Could not start recording", "Не удалось начать запись"))?;
    let (w, h) = (stream.width, stream.height);
    let mut reel = Reel::new(rolling);
    let mut recent = None;
    let mut last_photo = None;
    let mut ms = 0;
    let mut start = Instant::now();
    let mut last_notify = Instant::now();
    let mut paused = false;
    let mut was_down = false;
    let mut click = false;
    let mut next = Instant::now();
    let mut cursor = POINT::default();
    let mut last_stamp = 0;
    loop {
        let action = match control.swap(0, Ordering::Relaxed) {
            STOP => Action::Save,
            DISCARD => Action::Discard,
            PAUSE => Action::Pause,
            _ => bar.poll(),
        };
        match action {
            Action::Save => break,
            Action::Discard => return Ok(None),
            Action::Pause => {
                paused = !paused;
                if !paused {
                    start = Instant::now() - Duration::from_millis(ms as u64);
                    next = Instant::now();
                }
                bar.update(ms, paused);
            }
            Action::Idle => {}
        }
        if !paused {
            ms = start.elapsed().as_millis() as u32;
        }
        if last_notify.elapsed() >= Duration::from_millis(160) {
            bar.update(ms, paused);
            if !status(ms, paused) {
                return Ok(None);
            }
            last_notify = Instant::now();
        }
        if let Target::Window(hwnd) = target
            && !unsafe { IsWindow(Some(hwnd)) }.as_bool()
        {
            break;
        }
        if paused {
            thread::sleep(Duration::from_millis(16));
            continue;
        }
        let down = unsafe {
            GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0 || GetAsyncKeyState(VK_RBUTTON.0 as i32) < 0
        };
        click |= down && !was_down;
        was_down = down;
        if Instant::now() < next {
            thread::sleep(Duration::from_millis(5));
            continue;
        }
        next = Instant::now() + Duration::from_millis(41);
        unsafe {
            GetCursorPos(&mut cursor)?;
        }
        let r = target.rect()?;
        let visible = cursor.x >= r.left
            && cursor.y >= r.top
            && cursor.x < r.right
            && cursor.y < r.bottom
            && !bar.contains(cursor)
            && match target {
                Target::Window(hwnd) => unsafe {
                    GetAncestor(WindowFromPoint(cursor), GA_ROOT) == hwnd
                },
                Target::Screen(_) => true,
            };
        let mouse = Pointer {
            x: (cursor.x - r.left) as f32 / (r.right - r.left).max(1) as f32,
            y: (cursor.y - r.top) as f32 / (r.bottom - r.top).max(1) as f32,
            visible,
            press: click,
        };
        click = false;
        if let Some(img) = stream.image()?
            && recent.as_ref() != Some(&img)
        {
            last_photo = Some(encode(&img)?);
            recent = Some(img);
        }
        let Some(photo) = last_photo.clone() else {
            ensure!(
                ms < 4500,
                tr(
                    "Windows returned no image. Check screen recording permissions.",
                    "Windows не передала изображение. Проверьте доступ к записи экрана"
                )
            );
            continue;
        };
        if reel.frames.is_empty() {
            start = Instant::now();
            ms = 0;
        }
        reel.push(Frame { ms, photo, mouse });
        last_stamp = ms;
        if !rolling && (reel.bytes >= 1_200_000_000 || ms >= 600_000) {
            break;
        }
    }
    Ok(Some(reel.finish(w, h, ms.max(last_stamp + 1))?))
}
