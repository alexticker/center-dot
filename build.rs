use resvg::{tiny_skia, usvg};
use std::{fs, path::PathBuf};

const SVG: &str = include_str!("assets/center-dot.svg");

// Supersample each target size from the vector source, including the 36/54/72 px
// caption, taskbar and large icon sizes used at 225% desktop scale.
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
    let mut mask = vec![0; stride * n];
    for y in 0..n {
        for x in 0..n {
            let mut sum = 0;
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

fn ico(light: bool, visible: bool, app: bool) -> Vec<u8> {
    let options = usvg::Options {
        style_sheet: (!visible).then(|| "#dot { display: none; }".into()),
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(SVG, &options).expect("Invalid app icon");
    let mut sizes = vec![16, 20, 24, 28, 32, 36, 40, 44, 48, 52, 56, 60, 64];
    if visible {
        sizes.extend([30, 42, 54, 66, 72, 78, 80, 84, 88, 90, 96]);
    }
    if app {
        sizes.extend([128, 256]);
    }
    sizes.sort_unstable();
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = Vec::new();
    for &n in &sizes {
        let pixels = frame(&tree, n, if light { 24 } else { 250 });
        let center = 40 + 4 * (n * n / 2 + n / 2) + 3;
        assert_eq!(pixels[center] > 0, visible);
        ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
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
    res.append_rc_content(
        r#"
101 DIALOGEX 0, 0, 214, 78
STYLE 0x80C808C8
CAPTION "CenterDot"
FONT 9, "Segoe UI"
BEGIN
    LTEXT "Preset name", 1000, 10, 9, 194, 11
    EDITTEXT 1001, 10, 22, 194, 16, 0x00810080
    DEFPUSHBUTTON "Save", 1, 88, 51, 56, 17
    PUSHBUTTON "Cancel", 2, 148, 51, 56, 17
END
"#,
    )
    .set_manifest_file("assets/center-dot.manifest")
    .set("ProductName", "CenterDot")
    .set("FileDescription", "CenterDot")
    .compile()
    .expect("Windows resources");
}
