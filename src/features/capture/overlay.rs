use super::source::{DISCARD, Mode, Target, monitor_at};
use crate::shared::tr;
use anyhow::{Result, ensure};
use std::{
    sync::atomic::{AtomicU8, Ordering},
    time::Duration,
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};

struct Popup(HWND);
impl Popup {
    fn new(x: i32, y: i32, w: i32, h: i32, alpha: u8) -> Result<Self> {
        unsafe {
            let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let ex = if alpha != 255 { ex | WS_EX_LAYERED } else { ex };
            let win = CreateWindowExW(
                ex,
                w!("STATIC"),
                w!("RustTake"),
                WS_POPUP | WINDOW_STYLE(4 | 0x100),
                x,
                y,
                w,
                h,
                None,
                None,
                None,
                None,
            )?;
            let popup = Self(win);
            if alpha != 255 {
                SetLayeredWindowAttributes(win, COLORREF(0), alpha, LWA_ALPHA)?;
            } else {
                let r = CreateRoundRectRgn(0, 0, w + 1, h + 1, 19, 19);
                if SetWindowRgn(win, Some(r), true) == 0 {
                    let _ = DeleteObject(r.into());
                }
                let _ = SetWindowDisplayAffinity(win, WDA_EXCLUDEFROMCAPTURE);
            }
            let _ = ShowWindow(win, SW_SHOWNOACTIVATE);
            let _ = UpdateWindow(win);
            Ok(popup)
        }
    }
    fn label(&self, parts: &[(&str, i32, u32, u32)]) {
        unsafe {
            let dst = GetDC(Some(self.0));
            let dc = CreateCompatibleDC(Some(dst));
            let mut r = RECT::default();
            let _ = GetClientRect(self.0, &mut r);
            let bmp = CreateCompatibleBitmap(dst, r.right, r.bottom);
            let prev = SelectObject(dc, bmp.into());
            let font = CreateFontW(
                -16,
                0,
                0,
                0,
                600,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Segoe UI"),
            );
            let old = SelectObject(dc, font.into());
            SetBkMode(dc, TRANSPARENT);
            let mut cell = r;
            for (txt, width, bg, fg) in parts {
                cell.right = cell.left + width;
                let brush = CreateSolidBrush(COLORREF(*bg));
                FillRect(dc, &cell, brush);
                let _ = DeleteObject(brush.into());
                SetTextColor(dc, COLORREF(*fg));
                let mut wide: Vec<_> = txt.encode_utf16().collect();
                DrawTextW(
                    dc,
                    &mut wide,
                    &mut cell,
                    DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
                cell.left = cell.right;
            }
            let _ = BitBlt(dst, 0, 0, r.right, r.bottom, Some(dc), 0, 0, SRCCOPY);
            SelectObject(dc, old);
            SelectObject(dc, prev);
            let _ = DeleteObject(font.into());
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(dc);
            ReleaseDC(Some(self.0), dst);
        }
    }
}
impl Drop for Popup {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
fn pump(mut callback: impl FnMut(&MSG)) {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            callback(&msg);
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
fn rect(a: POINT, b: POINT) -> RECT {
    RECT {
        left: a.x.min(b.x),
        top: a.y.min(b.y),
        right: a.x.max(b.x),
        bottom: a.y.max(b.y),
    }
}
pub fn pick(mode: Mode, point: POINT, control: &AtomicU8) -> Result<Option<Target>> {
    unsafe {
        let left = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let top = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        let monitor = monitor_at(point)?.1;
        let tint = Popup::new(
            left,
            top,
            width,
            height,
            if mode == Mode::Region { 104 } else { 48 },
        )?;
        let tip = Popup::new(
            (monitor.left + monitor.right - 510) / 2,
            monitor.top + 28,
            510,
            44,
            255,
        )?;
        let mut anchor: Option<POINT> = None;
        let mut last = POINT {
            x: i32::MIN,
            y: i32::MIN,
        };
        let cross = LoadCursorW(None, IDC_CROSS)?;
        loop {
            let mut begin = None;
            let mut finish = None;
            let mut cancel = false;
            pump(|msg| match msg.message {
                WM_LBUTTONDOWN => begin = Some(msg.pt),
                WM_LBUTTONUP => finish = Some(msg.pt),
                WM_RBUTTONDOWN => cancel = true,
                _ => {}
            });
            SetCursor(Some(cross));
            if cancel
                || GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0
                || GetAsyncKeyState(VK_RBUTTON.0 as i32) < 0
                || control.load(Ordering::Relaxed) == DISCARD
            {
                return Ok(None);
            }
            let mut p = POINT::default();
            GetCursorPos(&mut p)?;
            if let Some(first) = begin {
                anchor = Some(first);
            }
            if let Some(final_pos) = finish {
                p = final_pos;
            }
            let down = finish.is_none() && GetAsyncKeyState(VK_LBUTTON.0 as i32) < 0;
            if down && anchor.is_none() {
                anchor = Some(p);
            }
            if let Some(start) = anchor {
                let r = rect(start, p);
                if !down {
                    drop(tip);
                    drop(tint);
                    if mode == Mode::Window {
                        let hwnd = GetAncestor(WindowFromPoint(p), GA_ROOT);
                        let mut pid = 0;
                        GetWindowThreadProcessId(hwnd, Some(&mut pid));
                        ensure!(
                            !hwnd.is_invalid()
                                && pid != std::process::id()
                                && hwnd != GetDesktopWindow()
                                && hwnd != GetShellWindow(),
                            tr(
                                "Choose a window from another app",
                                "Выберите окно другого приложения"
                            )
                        );
                        return Ok(Some(Target::Window(hwnd)));
                    }
                    ensure!(
                        r.right - r.left >= 48 && r.bottom - r.top >= 48,
                        tr(
                            "Choose an area of at least 48 by 48 pixels",
                            "Выберите область не меньше 48 на 48 пикселей"
                        )
                    );
                    return Ok(Some(Target::Screen(r)));
                }
                if mode == Mode::Region && p != last {
                    let outer = CreateRectRgn(0, 0, width, height);
                    let hole =
                        CreateRectRgn(r.left - left, r.top - top, r.right - left, r.bottom - top);
                    CombineRgn(Some(outer), Some(outer), Some(hole), RGN_DIFF);
                    if SetWindowRgn(tint.0, Some(outer), true) == 0 {
                        let _ = DeleteObject(outer.into());
                    }
                    let _ = DeleteObject(hole.into());
                    tip.label(&[(
                        &format!(
                            "{} × {} px      {}",
                            r.right - r.left,
                            r.bottom - r.top,
                            tr("Release to start recording", "Отпустите кнопку для записи")
                        ),
                        510,
                        0x211e1d,
                        0xffffff,
                    )]);
                }
            } else if p != last {
                let msg = if mode == Mode::Region {
                    tr("Drag to select a region", "Выделите область мышью")
                } else {
                    tr("Click the window to record", "Нажмите на нужное окно")
                };
                tip.label(&[
                    (msg, 329, 0x221f1f, 0xffffff),
                    (tr("Esc   Cancel", "Esc   Отмена"), 181, 0x343130, 0xcccccc),
                ]);
            }
            last = p;
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
pub enum Action {
    Save,
    Discard,
    Pause,
    Idle,
}
pub struct Bar {
    panel: Popup,
    replay: bool,
    key: bool,
    paused_key: bool,
}
impl Bar {
    pub fn new(point: POINT, replay: bool) -> Result<Self> {
        let screen = monitor_at(point)?.1;
        let panel = Popup::new(
            (screen.left + screen.right - 500) / 2,
            screen.top + 18,
            500,
            43,
            255,
        )?;
        let (key, paused_key) = unsafe {
            (
                RegisterHotKey(
                    None,
                    1,
                    MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                    VK_F9.0 as u32,
                )
                .is_ok(),
                RegisterHotKey(
                    None,
                    2,
                    MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
                    VK_F8.0 as u32,
                )
                .is_ok(),
            )
        };
        let bar = Self {
            panel,
            replay,
            key,
            paused_key,
        };
        bar.update(0, false);
        Ok(bar)
    }
    pub fn update(&self, ms: u32, paused: bool) {
        let s = if self.replay { ms.min(30000) } else { ms } / 1000;
        let caption = if self.replay {
            tr("Replay", "Повтор")
        } else {
            tr("Recording", "Запись")
        };
        let label = format!("{caption}  {:02}:{:02}", s / 60, s % 60);
        let action = if paused {
            tr("Resume", "Продолжить")
        } else {
            tr("Pause", "Пауза")
        };
        let stop = if self.key {
            tr("Done   Ctrl Shift F9", "Готово   Ctrl Shift F9")
        } else {
            tr("Done", "Готово")
        };
        self.panel.label(&[
            (&label, 134, 0x211e1d, 0x6087ff),
            (action, 116, 0x342f2c, 0xffffff),
            (stop, 184, 0x466fff, 0x191715),
            (tr("Cancel", "Отмена"), 66, 0x211e1d, 0xdddddd),
        ]);
    }
    pub fn poll(&self) -> Action {
        let mut ret = Action::Idle;
        pump(|msg| {
            if msg.message == WM_HOTKEY {
                ret = if msg.wParam.0 == 1 {
                    Action::Save
                } else {
                    Action::Pause
                }
            }
            if msg.hwnd == self.panel.0 && msg.message == WM_LBUTTONDOWN {
                ret = match msg.lParam.0 & 65535 {
                    134..=249 => Action::Pause,
                    250..=433 => Action::Save,
                    434.. => Action::Discard,
                    _ => Action::Idle,
                };
            }
        });
        ret
    }
    pub fn contains(&self, p: POINT) -> bool {
        unsafe { WindowFromPoint(p) == self.panel.0 }
    }
}
impl Drop for Bar {
    fn drop(&mut self) {
        unsafe {
            if self.key {
                let _ = UnregisterHotKey(None, 1);
            }
            if self.paused_key {
                let _ = UnregisterHotKey(None, 2);
            }
        }
    }
}
