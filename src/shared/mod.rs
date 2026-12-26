pub mod files;
mod locale;
pub mod ui;
use anyhow::Result;
pub use locale::tr;
use std::sync::LazyLock;
use windows::Win32::System::{
    Com::CoIncrementMTAUsage,
    WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
};

// Keep one process-wide apartment alive between short-lived capture, OCR and export
// threads. WinRT caches agile factories for the lifetime of the process.
static PROCESS_MTA: LazyLock<windows::core::Result<()>> =
    LazyLock::new(|| unsafe { CoIncrementMTAUsage().map(|_| ()) });

pub struct Runtime;
impl Runtime {
    pub fn init() -> Result<Self> {
        (*PROCESS_MTA).clone()?;
        unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
        Ok(Self)
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe { RoUninitialize() }
    }
}
