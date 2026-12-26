use std::sync::LazyLock;
use windows::Win32::Globalization::GetUserDefaultUILanguage;

fn russian(override_arg: Option<&str>, language: u16) -> bool {
    match override_arg {
        Some("--lang=ru") => true,
        Some("--lang=en") => false,
        _ => language & 0x03ff == 0x19,
    }
}

static RUSSIAN: LazyLock<bool> = LazyLock::new(|| {
    let arg = std::env::args_os()
        .skip(1)
        .find(|a| a == "--lang=ru" || a == "--lang=en");
    russian(arg.as_deref().and_then(|a| a.to_str()), unsafe {
        GetUserDefaultUILanguage()
    })
});

pub fn tr(english: &'static str, russian: &'static str) -> &'static str {
    if *RUSSIAN { russian } else { english }
}

#[test]
fn language_follows_windows_unless_overridden() {
    assert!(russian(None, 0x0419));
    assert!(!russian(None, 0x0409));
    assert!(!russian(None, 0x040c));
    assert!(russian(Some("--lang=ru"), 0x0409));
    assert!(!russian(Some("--lang=en"), 0x0419));
}
