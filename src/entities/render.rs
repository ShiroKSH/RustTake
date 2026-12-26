use super::clip::*;
use crate::shared::tr;
use anyhow::{Result, ensure};
use resvg::tiny_skia::*;
use std::sync::Arc;

pub const COLORS: [[u32; 3]; 8] = [
    [0x273b61, 0x7094bf, 0xe5ccbb],
    [0x721f3b, 0xf25a42, 0xffd692],
    [0x084442, 0x3e9484, 0xc0e2bb],
    [0x31235d, 0x927ac9, 0xf3aec3],
    [0x887459, 0xdfc79e, 0xfff3d9],
    [0x252731, 0x484b55, 0x767881],
    [0x141418; 3],
    [0xf6f5f2; 3],
];
pub fn backdrop(theme: usize, w: u32, h: u32) -> Pixmap {
    let mut px = Pixmap::new(w, h).unwrap();
    let pal = COLORS[theme];
    let mut seed = 994219u32;
    for (j, p) in px.data_mut().as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = (j as u32 % w) as f32 / w as f32;
        let y = (j as u32 / w) as f32 / h as f32;
        let bend = (x * 4.4 + y * 1.1).sin() * 0.22;
        let wave = y - bend + x * 0.19;
        let glow = 1. - ((x - 0.8).powi(2) + (y - 0.18).powi(2)).sqrt();
        let satin = ((wave * 6.3).sin() * 0.12 + 0.12) * ((wave * 3.).cos() + 0.95);
        let t = ((glow * 0.65 + 0.09 + 0.13 * x - 0.09 * y + satin) * 2.).clamp(0., 1.999);
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = if theme >= 6 {
            0.
        } else {
            (seed >> 24) as f32 / 27. - 4.7
        };
        for (i, c) in p[..3].iter_mut().enumerate() {
            let val = |k: usize| ((pal[k] >> (16 - 8 * i)) & 255) as f32;
            *c = (val(t as usize) * (1. - t.fract()) + val(t as usize + 1) * t.fract() + noise)
                as u8;
        }
        p[3] = 255;
    }
    px
}

#[derive(Clone, Copy)]
pub struct View {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub crop: Area,
}
impl View {
    pub fn to_source(self, u: f32, v: f32) -> (f32, f32) {
        let s = |coord: f32, offset: f32, span: f32, base: f32, range: f32| {
            ((coord - offset) / span).clamp(0., 1.) * range + base
        };
        (
            s(u, self.x, self.w, self.crop.x, self.crop.w),
            s(v, self.y, self.h, self.crop.y, self.crop.h),
        )
    }
    fn map(&self, x: f32, y: f32) -> (f32, f32) {
        (
            self.x + (x - self.crop.x) / self.crop.w * self.w,
            self.y + (y - self.crop.y) / self.crop.h * self.h,
        )
    }
}
fn ease(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
pub fn view(clip: &Clip, edit: &Edit, ms: u32, w: u32, h: u32) -> View {
    let inset = edit.style.pad as f32 / 100.;
    let cursor = clip.point(ms);
    let mut strength = 0f32;
    let (mut anchor_x, mut anchor_y, mut sum) = (0., 0., 0.);
    for hit in clip
        .clicks(ms.saturating_sub(2100), ms + 330)
        .filter(|f| f.ms >= edit.start && f.ms < edit.end)
    {
        let age = ms as f32 - hit.ms as f32;
        let s = ease((age + 330.) / 430.) * ease((2100. - age) / 590.);
        let weight = s * ease((age + 330.) / 520.);
        strength = strength.max(s);
        sum += weight;
        anchor_x += hit.mouse.x * weight;
        anchor_y += hit.mouse.y * weight;
    }
    if edit.style.follow {
        let mut weight_sum = 0.;
        let mut center = (0., 0.);
        // A short, symmetric sampling window avoids camera jitter and gives the same
        // framing whether the user scrubs backwards or plays from the beginning.
        for i in -10i32..=10 {
            let t = ms
                .saturating_add_signed(i * 32)
                .clamp(edit.start, edit.end - 1);
            let p = clip.at(t).mouse;
            if p.visible {
                let weight = (11 - i.abs()) as f32;
                center.0 += p.x * weight;
                center.1 += p.y * weight;
                weight_sum += weight;
            }
        }
        if weight_sum > 0. {
            anchor_x = center.0;
            anchor_y = center.1;
            sum = weight_sum;
            let ramp = ease(ms.saturating_sub(edit.start) as f32 / 470.);
            strength = strength.max(ramp * ease(weight_sum / 121.));
        }
    }
    let zoom = 1. + (edit.style.zoom as f32 / 100. - 1.) * strength;
    let frac = 1. / zoom;
    let origin = |focus: f32, p: f32| {
        let anchor = if sum > 0. { focus / sum } else { p };
        let aim = if cursor.visible && !edit.style.follow {
            anchor * 0.72 + p * 0.28
        } else {
            anchor
        };
        (aim - frac * 0.5).clamp(0., 1. - frac)
    };
    View {
        x: w as f32 * inset,
        y: h as f32 * inset,
        w: w as f32 * (1. - 2. * inset),
        h: h as f32 * (1. - 2. * inset),
        crop: Area {
            x: origin(anchor_x, cursor.x),
            y: origin(anchor_y, cursor.y),
            w: frac,
            h: frac,
        },
    }
}

pub struct Studio {
    matte: Pixmap,
    shape: Mask,
    photo: Option<(Arc<Vec<u8>>, Pixmap)>,
}
impl Studio {
    pub fn new(w: u32, h: u32, s: &Style) -> Self {
        let mut matte = backdrop(s.theme, w, h);
        let mut shape = Mask::new(w, h).unwrap();
        let unit = w.min(h) as f32 / 720.;
        let pad = s.pad as f32 / 100.;
        let r = (s.radius as f32 * unit).min(w.min(h) as f32 * 0.24);
        let (hx, hy) = (w as f32 * 0.5, h as f32 * 0.5);
        let (bx, by) = (hx * (1. - 2. * pad) - r, hy * (1. - 2. * pad) - r);
        for (j, alpha) in shape.data_mut().iter_mut().enumerate() {
            let x = (j as u32 % w) as f32 + 0.5 - hx;
            let y = (j as u32 / w) as f32 + 0.5 - hy;
            let dx = (x.abs() - bx).max(0.);
            let distance = |v: f32| {
                let dy = (v.abs() - by).max(0.);
                (dx * dx + dy * dy).sqrt() - r
            };
            let edge = distance(y);
            *alpha = if r == 0. && x.abs() <= bx && y.abs() <= by {
                255
            } else {
                ((0.5 - edge) * 255.) as u8
            };
            if *alpha < 255 && s.shadow != 0 {
                let d = distance(y - 10. * unit).max(0.) / unit;
                let k = 1. - s.shadow as f32 * 0.009 * (-d / 18.).exp();
                for b in &mut matte.data_mut()[4 * j..4 * j + 3] {
                    *b = (*b as f32 * k) as u8;
                }
            }
        }
        Self {
            matte,
            shape,
            photo: None,
        }
    }
    pub fn render(&mut self, clip: &Clip, edit: &Edit, ms: u32) -> Result<Pixmap> {
        let frame = clip.at(ms);
        if !self
            .photo
            .as_ref()
            .is_some_and(|(key, _)| Arc::ptr_eq(key, &frame.photo))
        {
            let pixels = frame.decode()?;
            ensure!(
                pixels.dimensions() == (clip.w, clip.h),
                tr("The frame size changed", "Изменился размер кадра")
            );
            let mut map = Pixmap::new(clip.w, clip.h).unwrap();
            for (p, s) in map
                .data_mut()
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(pixels.as_raw().as_chunks::<3>().0)
            {
                p[..3].copy_from_slice(s);
                p[3] = 255;
            }
            self.photo = Some((frame.photo.clone(), map));
        }
        let mut out = self.matte.clone();
        let (w, h) = (out.width(), out.height());
        let v = view(clip, edit, ms, w, h);
        let (tx, ty) = v.map(0., 0.);
        let tr = Transform::from_row(
            v.w / v.crop.w / clip.w as f32,
            0.,
            0.,
            v.h / v.crop.h / clip.h as f32,
            tx,
            ty,
        );
        let paint = PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..Default::default()
        };
        out.draw_pixmap(
            0,
            0,
            self.photo.as_ref().unwrap().1.as_ref(),
            &paint,
            tr,
            Some(&self.shape),
        );
        for cover in &edit.covers {
            if !cover.enabled || ms < cover.start || ms >= cover.end {
                continue;
            }
            let a = cover.area;
            let (x, y) = v.map(a.x, a.y);
            let (right, bottom) = v.map(a.x + a.w, a.y + a.h);
            if let Some(rect) = Rect::from_ltrb(
                x.floor() - 2.,
                y.floor() - 2.,
                right.ceil() + 2.,
                bottom.ceil() + 2.,
            ) {
                let mut fill = Paint::default();
                fill.set_color_rgba8(25, 27, 32, 255);
                fill.anti_alias = false;
                out.fill_rect(rect, &fill, Transform::identity(), Some(&self.shape));
            }
        }
        let unit = w.min(h) as f32 / 720.;
        if edit.style.ripple {
            for press in clip.clicks(ms.saturating_sub(490).max(edit.start), ms) {
                let (x, y) = v.map(press.mouse.x, press.mouse.y);
                let t = (ms - press.ms) as f32 / 500.;
                let mut paint = Paint::default();
                paint.set_color_rgba8(255, 209, 127, (240. * (1. - t)) as u8);
                if let Some(ring) = PathBuilder::from_circle(x, y, (9. + 32. * ease(t)) * unit) {
                    out.stroke_path(
                        &ring,
                        &paint,
                        &Stroke {
                            width: 3.5 * unit,
                            ..Default::default()
                        },
                        Transform::identity(),
                        Some(&self.shape),
                    );
                    paint.set_color_rgba8(255, 139, 69, ((1. - t) * 78.) as u8);
                    out.fill_path(
                        &ring,
                        &paint,
                        FillRule::Winding,
                        Transform::identity(),
                        Some(&self.shape),
                    );
                }
            }
        }
        let m = clip.point(ms);
        if m.visible && edit.style.cursor != 0 {
            let (x, y) = v.map(m.x, m.y);
            let click = clip
                .clicks(ms.saturating_sub(220), ms)
                .last()
                .map_or(0., |f| {
                    ((ms - f.ms) as f32 / 220. * std::f32::consts::PI).sin()
                });
            let k = edit.style.cursor as f32 * 0.01 * unit * (1. - 0.19 * click);
            let mut p = PathBuilder::new();
            p.move_to(0., 0.);
            for (u, y) in [
                (2., 21.),
                (7., 16.),
                (11., 24.),
                (15., 22.),
                (11., 14.),
                (18., 13.),
            ] {
                p.line_to(u, y)
            }
            p.close();
            let arrow = p.finish().unwrap();
            let tr = Transform::from_row(k, 0., 0., k, x, y);
            let mut paint = Paint::default();
            paint.set_color_rgba8(12, 14, 20, 255);
            out.stroke_path(
                &arrow,
                &paint,
                &Stroke {
                    width: 3.,
                    line_join: LineJoin::Round,
                    ..Default::default()
                },
                tr,
                Some(&self.shape),
            );
            paint.set_color_rgba8(255, 255, 255, 255);
            out.fill_path(&arrow, &paint, FillRule::Winding, tr, Some(&self.shape));
        }
        Ok(out)
    }
}
