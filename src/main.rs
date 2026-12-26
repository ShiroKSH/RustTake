#![windows_subsystem = "windows"]
mod app;
mod entities;
mod features;
mod pages;
mod shared;
#[cfg(test)]
mod tests;

fn main() {
    if let Err(e) = app::run() {
        use windows::{
            Win32::UI::WindowsAndMessaging::*,
            core::{HSTRING, w},
        };
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(format!("{e:#}")),
                w!("RustTake"),
                MB_ICONERROR,
            );
        }
    }
}
