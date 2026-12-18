use resvg::{tiny_skia, usvg};
use std::{fs, path::PathBuf};

const SVG: &str = include_str!("assets/center-dot.svg");

// Original 4× supersampled crisp monochrome icon frames (16–256px) for Windows Explorer & taskbar.
fn frame(tree: &usvg::Tree, n: usize, ink: u8) -> Vec<u8> {
    const SS: usize = 4;
    let size = (n * SS) as u32;
    let mut canvas = tiny_skia::Pixmap::new(size, size).unwrap();
    let scale = size as f32 / tree.size().width();
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut canvas.as_mut(),
    );
    let mut out = Vec::new();
    let stride = n.div_ceil(32) * 4;
    for field in [40, n as u32, 2 * n as u32, 32 << 16 | 1, 0, 0, 0, 0, 0, 0] {
        out.extend(field.to_le_bytes());
    }
    let mut mask = vec![0u8; stride * n];
    for y in 0..n {
        for x in 0..n {
            let mut sum = 0usize;
            for dy in 0..SS {
                let row = ((n - 1 - y) * SS + dy) * n * SS;
                for dx in 0..SS {
                    sum += canvas.pixels()[row + x * SS + dx].alpha() as usize;
                }
            }
            let alpha = ((sum + SS * SS / 2) / (SS * SS)) as u8;
            if alpha == 0 {
                mask[y * stride + x / 8] |= 128 >> (x % 8);
            }
            out.extend([ink, ink, ink, alpha]);
        }
    }
    out.extend(mask);
    out
}

fn build_app_ico() -> Vec<u8> {
    let tree = usvg::Tree::from_str(SVG, &usvg::Options::default()).expect("Invalid app icon");
    let sizes = [
        16usize, 20, 24, 28, 30, 32, 36, 40, 42, 44, 48, 52, 54, 56, 60, 64, 72, 96, 128, 256,
    ];
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = Vec::new();
    for &n in &sizes {
        let pixels = frame(&tree, n, 24);
        let dim = if n >= 256 { 0u8 } else { n as u8 };
        ico.extend([dim, dim, 0, 0, 1, 0, 32, 0]);
        ico.extend((pixels.len() as u32).to_le_bytes());
        ico.extend(((6 + 16 * sizes.len() + data.len()) as u32).to_le_bytes());
        data.extend(pixels);
    }
    ico.extend(data);
    ico
}

fn main() {
    for path in [
        "build.rs",
        "assets/center-dot.svg",
        "assets/center-dot.manifest",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    let dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let file = dir.join("center-dot.ico");
    fs::write(&file, build_app_ico()).unwrap();

    let mut res = winresource::WindowsResource::new();
    res.set_icon_with_id(file.to_str().unwrap(), "1");
    res.set_manifest_file("assets/center-dot.manifest")
        .set("ProductName", "CenterDot")
        .set("FileDescription", "CenterDot")
        .compile()
        .expect("Windows resources");
}
