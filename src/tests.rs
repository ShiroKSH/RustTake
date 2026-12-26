mod capture;
use crate::{
    entities::{render::Studio, *},
    features::{export::*, privacy, sample},
};
use anyhow::Result;
use std::path::PathBuf;
fn artifacts() -> PathBuf {
    let dir = std::env::var_os("RUSTTAKE_TEST_OUTPUT")
        .map_or_else(|| PathBuf::from("target/fixtures"), PathBuf::from);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
#[test]
fn original_resolution_mp4() -> Result<()> {
    let clip = sample::sample()?;
    let options = Options::default();
    let out = save(
        &artifacts().join("RustTake-demo.mp4"),
        &clip,
        &Edit::new(clip.duration),
        options,
        |_, _| Ok(()),
    )?;
    assert_eq!((out.width, out.height, out.fps), (clip.w, clip.h, 24));
    assert!(out.bytes > 1_000 && out.bytes <= u64::from(options.mb) * 1_000_000);
    Ok(())
}
#[test]
fn export_both_formats() -> Result<()> {
    let clip = sample::sample()?;
    let dir = artifacts();
    let edit = Edit::new(clip.duration);
    let mut scene = Studio::new(1280, 720, &edit.style);
    scene
        .render(&clip, &edit, 0)?
        .save_png(dir.join("frame.png"))?;
    scene
        .render(&clip, &edit, 2480)?
        .save_png(dir.join("zoom.png"))?;
    for format in [Format::Mp4, Format::Gif] {
        let opt = Options {
            format,
            side: 1280,
            fps: if format == Format::Gif { 15 } else { 24 },
            mb: 1,
        };
        let path = dir.join(format!("sample.{}", format.extension()));
        let mut passes = 1;
        let info = save(&path, &clip, &edit, opt, |p, _| {
            passes = p;
            Ok(())
        })?;
        println!(
            "{format:?} {}x{} at {} fps. {} bytes in {passes} passes",
            info.width, info.height, info.fps, info.bytes
        );
        assert!(info.bytes > 1000 && info.bytes <= 1_000_000);
        assert_eq!(std::fs::metadata(path)?.len(), info.bytes);
    }
    Ok(())
}
#[test]
fn ocr_reads_examples() -> Result<()> {
    let sample = sample::raster(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="600"><rect width="1000" height="600" fill="white"/><g fill="black" font-family="Segoe UI" font-size="35">
    <text x="60" y="80">Personal preferences</text><text x="60" y="180">hello@example.org</text><text x="60" y="320">Password: example only</text><text x="60" y="490">Token: demo value</text></g></svg>"#,
        1000,
        600,
    )?;
    let clip = Clip::new(
        vec![Frame {
            ms: 0,
            photo: encode(&sample)?,
            mouse: Pointer::default(),
        }],
        1000,
        600,
        2000,
        "Sample",
    )?;
    let mut edit = Edit::new(clip.duration);
    edit.style.pad = 0;
    edit.covers = privacy::scan(&clip, true, |_| Ok(()))?;
    println!("Found {:?}", edit.covers);
    let output = Studio::new(1000, 600, &edit.style).render(&clip, &edit, 1999)?;
    output.save_png(artifacts().join("hidden.png"))?;
    for y in [170, 310, 480] {
        assert!(
            edit.covers
                .iter()
                .any(|m| m.area.contains(0.13, y as f32 / 600.))
        );
        assert_eq!(&output.data()[(y * 1000 + 130) * 4..][..3], &[25, 27, 32]);
    }
    Ok(())
}

#[test]
fn cancel_does_not_replace_a_prior_file() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let clip = sample::sample()?;
    let edit = Edit::new(clip.duration);
    for format in [Format::Gif, Format::Mp4] {
        let path = dir.path().join(format!("existing.{}", format.extension()));
        std::fs::write(&path, b"prior contents")?;
        let err = save(
            &path,
            &clip,
            &edit,
            Options {
                format,
                side: 640,
                ..Default::default()
            },
            |_, pct| {
                anyhow::ensure!(pct < 10, "cancelled");
                Ok(())
            },
        )
        .err()
        .unwrap();
        assert_eq!(err.to_string(), "cancelled");
        assert_eq!(std::fs::read(path)?, b"prior contents");
    }
    assert_eq!(dir.path().read_dir()?.count(), 2);
    Ok(())
}
#[test]
fn trimmed_moving_masks_and_timebase() -> Result<()> {
    let clip = sample::sample()?;
    let mut edit = Edit::new(clip.duration);
    edit.start = 1600;
    edit.end = 5600;
    edit.speed = 2.;
    assert_eq!(edit.length(), 2000);
    let anchor = render::view(&clip, &edit, 2400, 640, 360);
    let (a, b) = anchor.to_source(320., 180.);
    assert!(anchor.crop.w < 0.7 && a > 0.6 && b < 0.36);
    edit.covers.push(Cover {
        area: Area {
            x: a - 0.1,
            y: b - 0.1,
            w: 0.2,
            h: 0.2,
        },
        start: 0,
        end: clip.duration,
        label: "Test",
        enabled: true,
    });
    let mut studio = Studio::new(640, 360, &edit.style);
    for ms in [1640, 2180, 2400, 3000, 3800, 4680, 5360] {
        let cam = render::view(&clip, &edit, ms, 640, 360);
        let x = (cam.x + cam.w * (a - cam.crop.x) / cam.crop.w) as usize;
        let y = (cam.y + cam.h * (b - cam.crop.y) / cam.crop.h) as usize;
        let pix = studio.render(&clip, &edit, ms)?;
        let off = (y * 640 + x) * 4;
        assert_eq!(&pix.data()[off..off + 3], &[25, 27, 32]);
        let back = cam.to_source(x as f32, y as f32);
        assert!((back.0 - a).abs() < 0.01 && (back.1 - b).abs() < 0.01);
    }
    for format in [Format::Mp4, Format::Gif] {
        let path = artifacts().join(format!("trim.{}", format.extension()));
        let mut last = (0, 0);
        save(
            &path,
            &clip,
            &edit,
            Options {
                format,
                side: 640,
                fps: 20,
                mb: 10,
            },
            |p, t| {
                assert!((p, t) >= last);
                last = (p, t);
                Ok(())
            },
        )?;
    }
    edit.style.follow = true;
    let cam = render::view(&clip, &edit, 5250, 640, 360);
    assert!(cam.crop.w < 0.7);
    Ok(())
}
