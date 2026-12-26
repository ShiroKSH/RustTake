use crate::entities::*;
use crate::shared::tr;
use anyhow::Result;
use resvg::{tiny_skia, usvg};
use std::fmt::Write as _;

pub fn raster(svg: &str, w: u32, h: u32) -> Result<image::RgbImage> {
    let mut opt = usvg::Options::default();
    let dir = std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into());
    let fonts = std::path::Path::new(&dir).join("Fonts");
    for name in [
        "segoeui.ttf",
        "segoeuib.ttf",
        "georgia.ttf",
        "georgiai.ttf",
        "arial.ttf",
    ] {
        if let Ok(data) = std::fs::read(fonts.join(name)) {
            opt.fontdb_mut().load_font_data(data);
        }
    }
    let tree = usvg::Tree::from_str(svg, &opt)?;
    let mut map = tiny_skia::Pixmap::new(w, h).unwrap();
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(
            w as f32 / tree.size().width(),
            h as f32 / tree.size().height(),
        ),
        &mut map.as_mut(),
    );
    let mut pic = image::RgbImage::new(w, h);
    for (p, s) in pic
        .as_mut()
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(map.data().as_chunks::<4>().0)
    {
        p.copy_from_slice(&s[..3]);
    }
    Ok(pic)
}

fn scene() -> Result<image::RgbImage> {
    let mut svg = include_str!("../../assets/ridge.svg").to_string();
    let mut seed = 42u32;
    let mut random = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 16) as f32 / 65535.
    };
    for (layer, color) in ["#355258", "#1c393f", "#102a32", "#081f28"]
        .iter()
        .enumerate()
    {
        let mut path = String::new();
        let mut ground = String::from("M-40 930");
        let k = layer as f32;
        let mut x = -30.;
        while x < 1640. {
            let z = ((x - 895f32) / 810.).abs();
            let y = 808. + k * 58. - z * (208. + 17. * k) + 23. * (x / 102. + k * 1.6).sin();
            write!(ground, " L{x:.1} {:.1}", y - 3. - k * 2.).unwrap();
            let h = (11. + k * k * 9.) * (random() + 0.26);
            let r = h * (0.095 + random() * 0.12);
            write!(path, "M{x:.1} 930 V{y:.1}").unwrap();
            for side in [-1., 1.] {
                for i in 0..7 {
                    let u = if side < 0. { i } else { 6 - i };
                    let size = (1. - (u as f32 / 8.)) * r;
                    let level = y - u as f32 * h / 8.;
                    let dy = if side < 0. { -1. } else { 1. };
                    write!(
                        path,
                        " L{:.1} {:.1} L{:.1} {:.1}",
                        x + size * side * (0.8 - 0.18 * dy),
                        level + random() * h * 0.08,
                        x + size * side * (0.7 + 0.18 * dy),
                        level + dy * h / 9.
                    )
                    .unwrap();
                }
                if side < 0. {
                    write!(path, " L{x:.1} {:.1}", y - h).unwrap();
                }
            }
            write!(path, " V930Z").unwrap();
            x += r * (0.26 + random());
        }
        let trees = format!(
            r#"<path fill="{color}" d="{ground} L1660 930Z"/><path fill="{color}" d="{path}"/>"#
        );
        svg = svg.replace("<!--grove-->", &(trees + "<!--grove-->"));
    }
    let mut im = raster(&svg, 1600, 900)?;
    for pixel in im.pixels_mut() {
        let noise = (random() - 0.5) * 11.;
        for c in &mut pixel.0 {
            *c = (*c as f32 + noise) as u8;
        }
    }
    Ok(im)
}

pub fn sample() -> Result<Clip> {
    let image = scene()?;
    let photo = encode(&image)?;
    let mut frames = vec![];
    let stops = [
        (0, 0.68, 0.61),
        (950, 0.65, 0.46),
        (2100, 0.72, 0.32),
        (2450, 0.72, 0.32),
        (3740, 0.57, 0.49),
        (4560, 0.56, 0.49),
        (5650, 0.26, 0.7),
        (6550, 0.24, 0.7),
        (7670, 0.51, 0.66),
        (8000, 0.56, 0.64),
    ];
    for ms in (0..8000).step_by(40) {
        let index = stops.partition_point(|p| p.0 <= ms);
        let (a, x, y) = stops[index - 1];
        let (b, u, v) = stops[index];
        let t = (ms - a) as f32 / (b - a) as f32;
        let s = t * t * (3. - 2. * t);
        let mouse = Pointer {
            x: x + (u - x) * s,
            y: y + (v - y) * s + (s * std::f32::consts::PI).sin() * 0.033,
            press: ms == 2240 || ms == 6080,
            visible: true,
        };
        frames.push(Frame {
            ms,
            photo: photo.clone(),
            mouse,
        });
    }
    let mut clip = Clip::new(frames, 1600, 900, 8000, tr("Sample clip", "Пример записи"))?;
    clip.demo = true;
    Ok(clip)
}
