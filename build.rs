#[path = "src/icon.rs"]
mod icon;
fn main() {
    for file in ["src/icon.rs", "assets/center-dot.manifest", "build.rs"] {
        println!("cargo:rerun-if-changed={file}");
    }
    let sizes = [16, 20, 24, 28, 32, 40, 48, 64, 96, 128, 256];
    let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut data = vec![];
    for n in sizes {
        let frame = icon::frame(n, true, true);
        ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        ico.extend((frame.len() as u32).to_le_bytes());
        ico.extend(((6 + 16 * sizes.len() + data.len()) as u32).to_le_bytes());
        data.extend(frame);
    }
    ico.extend(data);
    let path =
        std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("center-dot.ico");
    std::fs::write(&path, ico).unwrap();
    winresource::WindowsResource::new()
        .set_manifest_file("assets/center-dot.manifest")
        .set_icon(path.to_str().unwrap())
        .set("ProductName", "CenterDot")
        .set("FileDescription", "CenterDot")
        .compile()
        .expect("Windows resources");
}
