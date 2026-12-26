use gpui::{prelude::*, *};
use resvg::tiny_skia::Pixmap;
use std::sync::Arc;
pub const BASE: u32 = 0x111214;
pub const PANEL: u32 = 0x1b1c20;
pub const RAISED: u32 = 0x282a2f;
pub const HOVER: u32 = 0x35373d;
pub const LINE: u32 = 0x323339;
pub const WHITE: u32 = 0xf5f5f6;
pub const SOFT: u32 = 0xc6c7cf;
pub const MUTED: u32 = 0xa1a3ae;
pub const ACCENT: u32 = 0xff754f;
pub const PALE: u32 = 0xff9a78;
pub const LIME: u32 = 0x88d5ad;
pub type Art = Arc<RenderImage>;
pub fn art(mut pic: Pixmap) -> Art {
    let (w, h) = (pic.width(), pic.height());
    for p in pic.data_mut().as_chunks_mut::<4>().0 {
        p.swap(0, 2);
    }
    let pixels = image::RgbaImage::from_raw(w, h, pic.take()).unwrap();
    Arc::new(RenderImage::new(vec![image::Frame::new(pixels)]))
}
pub fn logo() -> Art {
    let tree =
        resvg::usvg::Tree::from_str(include_str!("../../assets/mark.svg"), &Default::default())
            .unwrap();
    let mut px = Pixmap::new(128, 128).unwrap();
    resvg::render(&tree, Default::default(), &mut px.as_mut());
    art(px)
}
pub fn row() -> Div {
    div().flex().flex_row().items_center()
}
pub fn col() -> Div {
    div().flex().flex_col()
}
pub fn text(s: impl Into<SharedString>, pt: f32, color: u32) -> Div {
    div()
        .text_size(px(pt))
        .line_height(px(pt + 6.))
        .text_color(rgb(color))
        .child(s.into())
}
pub fn label(s: impl Into<SharedString>, pt: f32, color: u32) -> Div {
    text(s, pt, color).font_weight(FontWeight::SEMIBOLD)
}
pub fn sep() -> Div {
    div().h(px(20.)).w(px(1.)).bg(rgb(LINE)).flex_none()
}
pub fn line() -> Div {
    div().w_full().h(px(1.)).bg(rgb(LINE)).flex_none()
}
pub fn btn(id: impl Into<ElementId>) -> Stateful<Div> {
    row()
        .id(id)
        .h(px(33.))
        .px(px(11.))
        .gap(px(8.))
        .justify_center()
        .rounded(px(7.))
        .flex_none()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(WHITE))
        .cursor_pointer()
        .hover(|s| s.bg(rgb(HOVER)))
        .active(|s| s.bg(rgb(0x45464c)))
}
pub fn hot(id: impl Into<ElementId>) -> Stateful<Div> {
    btn(id)
        .bg(rgb(ACCENT))
        .text_color(rgb(0x221811))
        .font_weight(FontWeight::SEMIBOLD)
        .hover(|s| s.bg(rgb(0xff906b)))
        .active(|s| s.bg(rgb(0xef6038)))
}
pub fn toggle(on: bool) -> Div {
    row()
        .w(px(32.))
        .h(px(18.))
        .px(px(3.))
        .rounded_full()
        .bg(rgb(if on { ACCENT } else { 0x4b4d55 }))
        .when(on, |d| d.justify_end())
        .child(
            div()
                .size(px(12.))
                .rounded_full()
                .bg(rgb(if on { 0x281a16 } else { WHITE })),
        )
}

pub fn icon(key: &str, sz: f32, color: u32) -> Svg {
    let path = match key {
        "display" => {
            r#"<rect x="2" y="3" width="20" height="14" rx="2"/><path d="M12 17v4M7 21h10"/>"#
        }
        "region" => r#"<path d="M3 8V3h5m8 0h5v5M3 16v5h5m8 0h5v-5M8 12h8m-4-4v8"/>"#,
        "window" => {
            r#"<rect x="2" y="4" width="20" height="16" rx="2"/><path d="M2 9h20M6 6.5h.2M9 6.5h.2"/>"#
        }
        "arrow" => r#"<path d="m6 9 6 6 6-6"/>"#,
        "back" => r#"<path d="M20 12H4m7-7-7 7 7 7"/>"#,
        "reset" => r#"<path d="M3 4v6h6M3.3 10a9 9 0 1 1 2.4 8.6"/>"#,
        "history" => r#"<path d="M3 4v6h6M3.3 10a9 9 0 1 1 2.4 8.6M12 7v5l3 2"/>"#,
        "rec" => r#"<circle cx="12" cy="12" r="7.5" fill="black"/>"#,
        "stop" => r#"<rect x="5" y="5" width="14" height="14" rx="2" fill="black"/>"#,
        "pause" => r#"<path fill="black" d="M5 4h4v16H5zm10 0h4v16h-4z"/>"#,
        "play" => r#"<path d="M6 4v16l14-8z" fill="black"/>"#,
        "prev" => r#"<path d="M5 5v14m14 0L8 12l11-7z" fill="black"/>"#,
        "next" => r#"<path d="M19 5v14M5 5l11 7-11 7z" fill="black"/>"#,
        "copy" => {
            r#"<rect x="8" y="8" width="13" height="13" rx="2"/><path d="M15 5V4q0-2-2-2H5Q3 2 3 4v10q0 2 2 2"/>"#
        }
        "export" => r#"<path d="M12 15V3m-5 5 5-5 5 5M4 13v6q0 2 2 2h12q2 0 2-2v-6"/>"#,
        "file" => {
            r#"<rect x="2" y="4" width="20" height="16" rx="3"/><path d="M9.8 8.5v7l6-3.5z"/>"#
        }
        "trim" => r#"<path d="M3 5v14M21 5v14M7 8v8h10V8z"/>"#,
        "undo" => r#"<path d="m9 4-6 6 6 6M4 10h10q7 0 7 8"/>"#,
        "redo" => r#"<path d="m15 4 6 6-6 6m5-6H10q-7 0-7 8"/>"#,
        "style" => {
            r#"<path d="M3 7h3m5 0h10M3 17h10m5 0h3"/><circle cx="8.5" cy="7" r="2.5"/><circle cx="15.5" cy="17" r="2.5"/>"#
        }
        "palette" => {
            r#"<rect x="3" y="3" width="18" height="18" rx="3"/><path d="m3 17 6-6 4 4 3-3 5 5"/><circle cx="15.5" cy="8" r="1.5"/>"#
        }
        "shield" => r#"<path d="m12 2-8 3v6q0 7 8 11 8-4 8-11V5zM8.5 12l2.5 2.5 5-5"/>"#,
        "cursor" => r#"<path d="m4 3 4 17 3.5-6 5 6 3-3-6-5L20 9z"/>"#,
        "eye" => r#"<path d="M2 12q10-16 20 0-10 16-20 0Z"/><circle cx="12" cy="12" r="3"/>"#,
        "zoom" => {
            r#"<circle cx="10.5" cy="10.5" r="7.5"/><path d="m16 16 6 6M7.5 10.5h6M10.5 7.5v6"/>"#
        }
        "tick" => r#"<path d="m4 12 5 5L20 6" stroke-width="2.6"/>"#,
        "min" => r#"<path d="M4 12h16"/>"#,
        "max" => r#"<rect x="5" y="5" width="14" height="14" rx="1"/>"#,
        "close" => r#"<path d="m5 5 14 14m0-14L5 19"/>"#,
        "plus" => r#"<path d="M4 12h16M12 4v16"/>"#,
        "folder" => r#"<path d="M2 6q0-2 2-2h6l2 3h8q2 0 2 2v9q0 2-2 2H4q-2 0-2-2z"/>"#,
        "expand" => r#"<path d="M3 9V3h6m6 0h6v6M3 15v6h6m6 0h6v-6"/>"#,
        "contract" => r#"<path d="M9 3v6H3m12-6v6h6M3 15h6v6m6 0v-6h6"/>"#,
        "help" => {
            r#"<circle cx="12" cy="12" r="9"/><path d="M9 9q.3-3 3.5-3 3 .3 2.5 3.3-.1 1.1-1.6 2T12 14m0 3h.01"/>"#
        }
        "cut" => {
            r#"<circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M8 8l13 12M8 16 21 4"/>"#
        }
        "minus" => r#"<path d="M5 12h14"/>"#,
        _ => r#"<circle cx="12" cy="12" r="9"/>"#,
    };
    let svg_data = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{path}</svg>"#
    );
    svg()
        .data(svg_data.as_bytes())
        .size(px(sz))
        .text_color(rgb(color))
        .flex_none()
}
