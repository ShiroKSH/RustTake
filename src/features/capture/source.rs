use anyhow::Result;
use windows::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    UI::WindowsAndMessaging::*,
};
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Screen,
    Region,
    Window,
}
#[derive(Clone, Copy)]
pub enum Target {
    Screen(RECT),
    Window(HWND),
}
impl Target {
    pub fn rect(self) -> Result<RECT> {
        match self {
            Self::Screen(r) => Ok(r),
            Self::Window(hwnd) => unsafe {
                let mut r = RECT::default();
                if DwmGetWindowAttribute(
                    hwnd,
                    DWMWA_EXTENDED_FRAME_BOUNDS,
                    (&mut r as *mut RECT).cast(),
                    size_of::<RECT>() as u32,
                )
                .is_err()
                {
                    GetWindowRect(hwnd, &mut r)?;
                }
                Ok(r)
            },
        }
    }
}
pub fn monitor_at(point: POINT) -> Result<(HMONITOR, RECT)> {
    unsafe {
        let h = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(h, &mut info).ok()?;
        Ok((h, info.rcMonitor))
    }
}
pub const STOP: u8 = 1;
pub const DISCARD: u8 = 2;
pub const PAUSE: u8 = 3;
