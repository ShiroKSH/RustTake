use crate::shared::tr;
use anyhow::{Result, ensure};
use image::RgbImage;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default)]
pub struct Pointer {
    pub x: f32,
    pub y: f32,
    pub visible: bool,
    pub press: bool,
}
#[derive(Clone)]
pub struct Frame {
    pub ms: u32,
    pub photo: Arc<Vec<u8>>,
    pub mouse: Pointer,
}
pub fn encode(rgb: &RgbImage) -> Result<Arc<Vec<u8>>> {
    let mut data = Vec::with_capacity((rgb.width() * rgb.height() / 8) as usize);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut data, 90).encode(
        rgb.as_raw(),
        rgb.width(),
        rgb.height(),
        image::ExtendedColorType::Rgb8,
    )?;
    Ok(Arc::new(data))
}
impl Frame {
    pub fn decode(&self) -> Result<RgbImage> {
        Ok(image::load_from_memory_with_format(&self.photo, image::ImageFormat::Jpeg)?.into_rgb8())
    }
}

pub struct Clip {
    pub frames: Vec<Frame>,
    pub w: u32,
    pub h: u32,
    pub duration: u32,
    pub name: String,
    pub demo: bool,
}
impl Clip {
    pub fn new(
        frames: Vec<Frame>,
        w: u32,
        h: u32,
        duration: u32,
        name: impl Into<String>,
    ) -> Result<Self> {
        ensure!(
            !frames.is_empty() && w >= 2 && h >= 2 && duration > 0,
            tr("No frames available", "Нет доступных кадров")
        );
        ensure!(
            frames.windows(2).all(|p| p[0].ms <= p[1].ms),
            tr("Frames are out of order", "Неверный порядок кадров")
        );
        Ok(Self {
            frames,
            w,
            h,
            duration,
            name: name.into(),
            demo: false,
        })
    }
    pub fn index(&self, ms: u32) -> usize {
        self.frames
            .partition_point(|f| f.ms <= ms)
            .saturating_sub(1)
    }
    pub fn at(&self, ms: u32) -> &Frame {
        &self.frames[self.index(ms)]
    }
    pub fn point(&self, ms: u32) -> Pointer {
        let mut p = self.at(ms).mouse;
        if !p.visible {
            return p;
        }
        let (mut x, mut y, mut total) = (0., 0., 0.);
        for d in -4i32..=4 {
            let v = self.at(ms.saturating_add_signed(d * 16)).mouse;
            if v.visible && (v.x - p.x).abs() + (v.y - p.y).abs() < 0.45 {
                let weight = (5 - d.abs()) as f32;
                x += v.x * weight;
                y += v.y * weight;
                total += weight;
            }
        }
        p.x = x / total;
        p.y = y / total;
        p
    }
    pub fn clicks(&self, from: u32, to: u32) -> impl Iterator<Item = &Frame> {
        self.frames[self.frames.partition_point(|f| f.ms < from)..]
            .iter()
            .take_while(move |f| f.ms <= to)
            .filter(|f| f.mouse.visible && f.mouse.press)
    }
}
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
impl Area {
    pub fn between(a: (f32, f32), b: (f32, f32)) -> Self {
        Self {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            w: (a.0 - b.0).abs(),
            h: (a.1 - b.1).abs(),
        }
    }
    #[cfg(test)]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x <= self.x + self.w && y <= self.y + self.h
    }
}
#[derive(Clone, Debug)]
pub struct Cover {
    pub area: Area,
    pub start: u32,
    pub end: u32,
    pub label: &'static str,
    pub enabled: bool,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub theme: usize,
    pub pad: u32,
    pub radius: u32,
    pub shadow: u32,
    pub zoom: u32,
    pub follow: bool,
    pub cursor: u32,
    pub ripple: bool,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            theme: 0,
            pad: 9,
            radius: 20,
            shadow: 58,
            zoom: 155,
            follow: false,
            cursor: 125,
            ripple: true,
        }
    }
}
#[derive(Clone)]
pub struct Edit {
    pub style: Style,
    pub covers: Vec<Cover>,
    pub start: u32,
    pub end: u32,
    pub speed: f32,
}
impl Edit {
    pub fn new(duration: u32) -> Self {
        Self {
            style: Style::default(),
            covers: vec![],
            start: 0,
            end: duration,
            speed: 1.,
        }
    }
    pub fn length(&self) -> u32 {
        ((self.end - self.start) as f32 / self.speed)
            .round()
            .max(1.) as u32
    }
}
pub fn fit(w: u32, h: u32, max_side: u32) -> (u32, u32) {
    let scale = (max_side as f64 / w.max(h) as f64).min(1.);
    let even = |v: u32| ((v as f64 * scale / 2.).round() as u32 * 2).max(2);
    (even(w), even(h))
}
