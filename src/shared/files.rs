use crate::shared::tr;
use anyhow::{Context, Result, bail, ensure};
use std::{
    ffi::OsString,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::CoTaskMemFree, DataExchange::*, Memory::*},
        UI::{Controls::Dialogs::*, Shell::*},
    },
    core::{HSTRING, PCWSTR, PWSTR},
};

fn suggested(ext: &str) -> String {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    format!("RustTake-{}.{ext}", t.as_millis())
}
pub fn automatic(ext: &str) -> Result<PathBuf> {
    let dir = unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_Videos, KF_FLAG_DEFAULT, None)?;
        let dir = PathBuf::from(OsString::from_wide(p.as_wide()));
        CoTaskMemFree(Some(p.0.cast()));
        dir.join("RustTake")
    };
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(suggested(ext));
    ensure!(
        !path.exists(),
        tr("The file already exists", "Имя файла уже занято")
    );
    Ok(path)
}
pub fn dialog(owner: HWND, ext: &str) -> Result<Option<PathBuf>> {
    let mut buffer = vec![0u16; 32768];
    let suggested = suggested(ext).encode_utf16().collect::<Vec<_>>();
    buffer[..suggested.len()].copy_from_slice(&suggested);
    let kind = HSTRING::from(ext);
    let title = HSTRING::from(tr("Export from RustTake", "Экспорт из RustTake"));
    let filter = format!("{} (*.{ext})\0*.{ext}\0\0", ext.to_uppercase())
        .encode_utf16()
        .collect::<Vec<_>>();
    let mut info = OPENFILENAMEW {
        lStructSize: size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrTitle: PCWSTR(title.as_ptr()),
        lpstrFilter: PCWSTR(filter.as_ptr()),
        nFilterIndex: 1,
        lpstrFile: PWSTR(buffer.as_mut_ptr()),
        nMaxFile: buffer.len() as u32,
        lpstrDefExt: PCWSTR(kind.as_ptr()),
        Flags: OFN_PATHMUSTEXIST
            | OFN_NOCHANGEDIR
            | OFN_OVERWRITEPROMPT
            | OFN_EXPLORER
            | OFN_DONTADDTORECENT,
        ..Default::default()
    };
    if !unsafe { GetSaveFileNameW(&mut info) }.as_bool() {
        let code = unsafe { CommDlgExtendedError() };
        ensure!(
            code.0 == 0,
            "{} ({})",
            tr("Save dialog unavailable", "Диалог сохранения недоступен"),
            code.0
        );
        return Ok(None);
    }
    let count = buffer
        .iter()
        .position(|v| *v == 0)
        .context(tr("File name too long", "Слишком длинное имя"))?;
    let path = PathBuf::from(OsString::from_wide(&buffer[..count]));
    ensure!(
        path.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case(ext)),
        "{} .{ext}",
        tr("Expected extension", "Нужно расширение")
    );
    Ok(Some(path))
}
fn file_drop(path: &Path) -> Result<HGLOBAL> {
    ensure!(
        path.is_file(),
        tr("The file was moved or deleted", "Файл перемещён или удалён")
    );
    let list: Vec<u16> = path.as_os_str().encode_wide().chain([0, 0]).collect();
    unsafe {
        // DROPFILES with fWide set, followed by a double-NUL terminated UTF-16 file list.
        let mem = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, 20 + list.len() * 2)?;
        let ptr = GlobalLock(mem).cast::<u8>();
        if ptr.is_null() {
            let _ = GlobalFree(Some(mem));
            bail!(tr(
                "Could not allocate clipboard memory",
                "Нет памяти для буфера обмена"
            ))
        }
        ptr.cast::<u32>().write_unaligned(20);
        ptr.add(16).cast::<u32>().write_unaligned(1);
        std::ptr::copy_nonoverlapping(list.as_ptr(), ptr.add(20).cast(), list.len());
        let _ = GlobalUnlock(mem);
        Ok(mem)
    }
}
pub fn copy_file(owner: HWND, path: &Path) -> Result<()> {
    let mem = file_drop(path)?;
    unsafe {
        if let Err(e) = OpenClipboard(Some(owner)) {
            let _ = GlobalFree(Some(mem));
            return Err(e.into());
        }
        let result = EmptyClipboard().and_then(|_| SetClipboardData(15, Some(HANDLE(mem.0))));
        let _ = CloseClipboard();
        if let Err(e) = result {
            let _ = GlobalFree(Some(mem));
            return Err(e.into());
        }
    }
    Ok(())
}
pub fn reveal(path: &Path) -> Result<()> {
    let root = std::env::var_os("SystemRoot")
        .context(tr("Windows directory not found", "Windows не найдена"))?;
    let mut child = std::process::Command::new(PathBuf::from(root).join("explorer.exe"));
    child.arg("/select,").arg(path).spawn()?;
    Ok(())
}

#[test]
fn windows_decodes_unicode_clipboard_file() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("Мой ролик.mp4");
    std::fs::write(&path, b"fixture")?;
    let mem = file_drop(&path)?;
    let mut list = [0u16; 2048];
    let n = unsafe {
        let count = DragQueryFileW(HDROP(mem.0), u32::MAX, None);
        assert_eq!(count, 1);
        let n = DragQueryFileW(HDROP(mem.0), 0, Some(&mut list));
        let _ = GlobalFree(Some(mem));
        n as usize
    };
    assert_eq!(OsString::from_wide(&list[..n]), path.as_os_str());
    Ok(())
}
