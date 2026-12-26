use crate::{features::sample::sample, pages::Editor};
use gpui::{prelude::*, *};
pub fn run() -> anyhow::Result<()> {
    let demo = sample()?;
    gpui_platform::application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx: &mut App| {
            let mut viewport = size(px(1260.), px(786.));
            if let Some(display) = cx.primary_display() {
                let screen = display.visible_bounds().size;
                viewport.width = viewport.width.min((screen.width - px(36.)).max(px(800.)));
                viewport.height = viewport.height.min((screen.height - px(30.)).max(px(570.)));
            }
            let bounds = Bounds::centered(None, viewport, cx);
            let opening = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(880.), px(560.))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("RustTake".into()),
                        appears_transparent: true,
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                move |window, cx| cx.new(|cx| Editor::new(demo, window, cx)),
            );
            cx.spawn(async move |cx| {
                if let Err(err) = opening.await {
                    use windows::{
                        Win32::UI::WindowsAndMessaging::*,
                        core::{HSTRING, w},
                    };
                    unsafe {
                        MessageBoxW(
                            None,
                            &HSTRING::from(format!(
                                "{}. {err}",
                                crate::shared::tr("GPUI could not start", "Ошибка запуска GPUI")
                            )),
                            w!("RustTake"),
                            MB_ICONERROR,
                        );
                    }
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
            cx.activate(true);
        });
    Ok(())
}
