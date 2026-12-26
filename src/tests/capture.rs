use crate::{entities::*, features::capture::*, shared::Runtime};
use anyhow::Result;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use windows::{
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
    core::w,
};
#[test]
fn thirty_seconds_and_interpolated_edges() -> Result<()> {
    let mut reel = Reel::new(true);
    for i in 0..=843 {
        reel.push(Frame {
            ms: i * 40,
            photo: Arc::new(vec![i as u8; 32]),
            mouse: Pointer::default(),
        });
    }
    let clip = reel.finish(640, 480, 33740)?;
    assert_eq!(clip.frames[0].photo[0], 93);
    assert_eq!(clip.duration, 30000);
    assert_eq!(clip.frames[0].ms, 0);
    assert_eq!(clip.frames.last().unwrap().ms, 29980);
    Ok(())
}
#[test]
#[ignore = "uses Windows Graphics Capture with a dedicated test window"]
fn window_capture() -> Result<()> {
    let _rt = Runtime::init()?;
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("STATIC"),
            w!("RustTake capture test"),
            WS_POPUP | WINDOW_STYLE(4),
            50,
            50,
            640,
            360,
            None,
            None,
            None,
            None,
        )?;
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = UpdateWindow(hwnd);
        let mut stream = Stream::open(Target::Window(hwnd), 1920)?;
        let start = Instant::now();
        let mut n = 0;
        let mut colors = [false; 2];
        while start.elapsed() < Duration::from_secs(2) {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let step = usize::from(start.elapsed().as_millis() > 900);
            let dc = GetDC(Some(hwnd));
            let brush = CreateSolidBrush(COLORREF([0x3e63ff, 0xa7cd63][step]));
            FillRect(
                dc,
                &RECT {
                    left: 0,
                    top: 0,
                    right: 640,
                    bottom: 360,
                },
                brush,
            );
            let _ = DeleteObject(brush.into());
            ReleaseDC(Some(hwnd), dc);
            if let Some(im) = stream.image()? {
                assert_eq!(im.dimensions(), (640, 360));
                let color = im.get_pixel(320, 180).0;
                if color[0] > 235 && color[1] < 123 {
                    colors[0] = true
                }
                if color[0] < 125 && color[1] > 165 {
                    colors[1] = true
                }
                n += 1;
            }
            std::thread::sleep(Duration::from_millis(32));
        }
        drop(stream);
        DestroyWindow(hwnd)?;
        println!("{n} frames {colors:?}");
        assert!(n > 2 && colors.iter().all(|v| *v));
        Ok(())
    }
}

#[test]
#[ignore = "restarts Windows Graphics Capture across short-lived worker threads"]
fn repeated_capture_and_export() -> Result<()> {
    for _ in 0..2 {
        std::thread::spawn(window_capture).join().unwrap()?;
        std::thread::spawn(|| -> Result<()> {
            use crate::features::{export::*, sample};
            let tmp = tempfile::tempdir()?;
            let clip = sample::sample()?;
            let report = save(
                &tmp.path().join("repeat.mp4"),
                &clip,
                &Edit::new(500),
                Options {
                    side: 640,
                    ..Default::default()
                },
                |_, _| Ok(()),
            )?;
            assert!(report.bytes > 1000);
            Ok(())
        })
        .join()
        .unwrap()?;
    }
    Ok(())
}

#[test]
#[ignore = "runs a live 32-second capture of synthetic pixels"]
fn replay_through_windows_and_mp4() -> Result<()> {
    use crate::features::export::*;
    use std::sync::atomic::{AtomicU8, Ordering};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    let _runtime = Runtime::init()?;
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            w!("STATIC"),
            w!("RustTake replay test"),
            WS_POPUP | WINDOW_STYLE(4),
            35,
            110,
            640,
            360,
            None,
            None,
            None,
            None,
        )?
    };
    let draw = |x: i32| unsafe {
        let dc = GetDC(Some(hwnd));
        let base = CreateSolidBrush(COLORREF(if x < 0 { 0x3e63ff } else { 0xa7cd63 }));
        FillRect(
            dc,
            &RECT {
                left: 0,
                top: 0,
                right: 640,
                bottom: 360,
            },
            base,
        );
        let ink = CreateSolidBrush(COLORREF(0x34210a));
        FillRect(
            dc,
            &RECT {
                left: x,
                top: 200,
                right: x + 13,
                bottom: 260,
            },
            ink,
        );
        let _ = DeleteObject(base.into());
        let _ = DeleteObject(ink.into());
        ReleaseDC(Some(hwnd), dc);
    };
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = UpdateWindow(hwnd);
    }
    draw(-100);
    let flag = Arc::new(AtomicU8::new(0));
    let mut pause_seen = false;
    let mut paused_once = false;
    let mut save_sent = false;
    let started = Instant::now();
    let result = record_target(
        Target::Window(hwnd),
        POINT { x: 120, y: 150 },
        true,
        flag.clone(),
        |ms, paused| {
            if !paused_once && ms >= 2200 {
                paused_once = true;
                flag.store(PAUSE, Ordering::Relaxed);
            }
            if paused {
                pause_seen = true;
                flag.store(PAUSE, Ordering::Relaxed);
            }
            if ms > 850 {
                draw((ms / 15 % 627) as i32);
            }
            if ms > 31_800 && !save_sent {
                save_sent = true;
                unsafe {
                    PostThreadMessageW(GetCurrentThreadId(), WM_HOTKEY, WPARAM(1), LPARAM(0))
                        .unwrap();
                }
            }
            started.elapsed().as_secs() < 40
        },
    );
    unsafe {
        DestroyWindow(hwnd)?;
    }
    let c = result?.expect("capture ended too early");
    assert!(paused_once && pause_seen && save_sent);
    assert_eq!(c.duration, 30_000);
    assert!(c.frames.len() > 300);
    let first = c.frames[0].decode()?.get_pixel(125, 75).0;
    assert!(
        first[0] < 135 && first[1] > 150,
        "unexpected replay prefix {first:?}"
    );
    let info = save(
        &super::artifacts().join("live.mp4"),
        &c,
        &Edit::new(c.duration),
        Options::default(),
        |_, _| Ok(()),
    )?;
    assert!(info.bytes < 10_000_000);
    println!(
        "live capture {} frames, {} ms retained, {} bytes. pause and WM_HOTKEY ok",
        c.frames.len(),
        c.duration,
        info.bytes
    );
    Ok(())
}

#[test]
#[ignore = "uses Windows Graphics Capture with a dedicated on-screen color fixture"]
fn monitor_region_pixels() -> Result<()> {
    let _runtime = Runtime::init()?;
    unsafe {
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            w!("STATIC"),
            w!("RustTake region test"),
            WS_POPUP | WINDOW_STYLE(4),
            100,
            110,
            400,
            260,
            None,
            None,
            None,
            None,
        )?;
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = UpdateWindow(hwnd);
        let dc = GetDC(Some(hwnd));
        let brush = CreateSolidBrush(COLORREF(0x3e63ff));
        FillRect(
            dc,
            &RECT {
                left: 0,
                top: 0,
                right: 400,
                bottom: 260,
            },
            brush,
        );
        let _ = DeleteObject(brush.into());
        ReleaseDC(Some(hwnd), dc);
        let mut stream = Stream::open(
            Target::Screen(RECT {
                left: 125,
                top: 145,
                right: 445,
                bottom: 325,
            }),
            1920,
        )?;
        let start = Instant::now();
        let mut ok = false;
        while start.elapsed() < Duration::from_secs(3) {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if let Some(im) = stream.image()? {
                assert_eq!(im.dimensions(), (320, 180));
                ok = im.pixels().all(|p| p[0] >= 240 && p[1] < 120 && p[2] < 85);
                if ok {
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(32));
        }
        drop(stream);
        DestroyWindow(hwnd)?;
        assert!(
            ok,
            "unexpected crop, capture did not contain just the test rectangle"
        );
    }
    Ok(())
}
