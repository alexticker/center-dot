use resvg::{tiny_skia, usvg};
use std::{fs, path::PathBuf};

const SVG: &str = include_str!("assets/center-dot.svg");

// Supersample each target size from the vector source and encode as PNG inside the ICO
// container (natively supported by Windows Vista+ Explorer, Taskbar, and LoadImageW).
// Returns `(png_bytes, center_alpha)` so we can assert dot visibility at build time.
fn frame(tree: &usvg::Tree, n: usize, ink: u8) -> (Vec<u8>, u8) {
    const SS: usize = 4;
    let size = (n * SS) as u32;
    let mut canvas = tiny_skia::Pixmap::new(size, size).unwrap();
    let scale = size as f32 / tree.size().width();
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut canvas.as_mut(),
    );
    let mut rgba = Vec::with_capacity(n * n * 4);
    let mut center_alpha = 0u8;
    for y in 0..n {
        for x in 0..n {
            let mut sum = 0usize;
            for dy in 0..SS {
                let row = (y * SS + dy) * n * SS;
                for dx in 0..SS {
                    sum += canvas.pixels()[row + x * SS + dx].alpha() as usize;
                }
            }
            let alpha = ((sum + SS * SS / 2) / (SS * SS)) as u8;
            if x == n / 2 && y == n / 2 {
                center_alpha = alpha;
            }
            rgba.extend([ink, ink, ink, alpha]);
        }
    }

    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, n as u32, n as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::High);
        let mut writer = enc.write_header().expect("PNG header");
        writer.write_image_data(&rgba).expect("PNG data");
    }
    (out, center_alpha)
}

fn ico(light: bool, visible: bool, app: bool) -> Vec<u8> {
    let options = usvg::Options {
        style_sheet: (!visible).then(|| "#dot { display: none; }".into()),
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(SVG, &options).expect("Invalid app icon");
    let mut sizes = vec![16usize, 20, 24, 28, 32, 36, 40, 48, 54, 64];
    if visible {
        sizes.extend([72, 96]);
    }
    if app {
        sizes.extend([128, 256]);
    }
    sizes.sort_unstable();
    sizes.dedup();
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = Vec::new();
    for &n in &sizes {
        let (pixels, center_alpha) = frame(&tree, n, if light { 24 } else { 250 });
        assert_eq!(center_alpha > 0, visible);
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
    let mut res = winresource::WindowsResource::new();
    for (index, light, visible) in [
        ("1", true, true),
        ("2", false, true),
        ("3", true, false),
        ("4", false, false),
    ] {
        let file = dir.join(format!("center-dot-{index}.ico"));
        fs::write(&file, ico(light, visible, index == "1")).unwrap();
        res.set_icon_with_id(file.to_str().unwrap(), index);
    }
    res.set_manifest_file("assets/center-dot.manifest")
        .set("ProductName", "CenterDot")
        .set("FileDescription", "CenterDot")
        .compile()
        .expect("Windows resources");
}
