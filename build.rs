use std::{fs, path::PathBuf};
fn main() {
    println!("cargo:rerun-if-changed=assets/mark.svg");
    let path = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("RustTake.ico");
    let svg =
        resvg::usvg::Tree::from_str(include_str!("assets/mark.svg"), &Default::default()).unwrap();
    let mut bytes = vec![0, 0, 1, 0, 5, 0];
    let mut images = vec![];
    for side in [16, 32, 48, 128, 256u32] {
        let scale = side as f32 / 128.;
        let mut pixels = resvg::tiny_skia::Pixmap::new(side, side).unwrap();
        resvg::render(
            &svg,
            resvg::tiny_skia::Transform::from_scale(scale, scale),
            &mut pixels.as_mut(),
        );
        let img = pixels.encode_png().unwrap();
        bytes.extend([side as u8, side as u8, 0, 0, 1, 0, 32, 0]);
        bytes.extend((img.len() as u32).to_le_bytes());
        bytes.extend((86 + images.len() as u32).to_le_bytes());
        images.extend(img);
    }
    bytes.extend(images);
    fs::write(&path, bytes).unwrap();
    winresource::WindowsResource::new()
        .set("ProductName", "RustTake")
        .set("FileDescription", "RustTake")
        .set("CompanyName", "ShiroKSH")
        .set("OriginalFilename", "RustTake.exe")
        .set_icon(path.to_str().unwrap())
        .compile()
        .unwrap();
}
