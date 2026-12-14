//! Compile exactly the text exposed by the disclosure and Copy button.
//! Each listing is a separate library target with only the two public
//! dependencies, so another sample's imports cannot hide a broken example.
use super::SAMPLES;
use std::{env, fmt::Write, fs, path::Path, process::Command};

#[test]
fn copied_examples_compile_as_standalone_libraries() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let workspace = crates.parent().unwrap();
    let dir = env::temp_dir().join(format!("mica-gallery-examples-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut manifest = String::from(
        r#"
[workspace]
[package]
name = "mica-gallery-examples"
version = "0.0.0"
edition = "2024"
publish = false

[lints.rust]
dead_code = "allow"
[dependencies]
"#,
    );
    for name in ["mica-core", "mica-fluent"] {
        let path = crates.join(name);
        writeln!(
            manifest,
            "{name} = {{ path = {:?} }}",
            path.to_str().unwrap()
        )
        .unwrap();
    }
    fs::copy(workspace.join("Cargo.lock"), dir.join("Cargo.lock")).unwrap();
    for sample in SAMPLES {
        let name = sample.title.to_ascii_lowercase();
        fs::write(dir.join(format!("{name}.rs")), sample.code).unwrap();
        writeln!(
            manifest,
            r#"
[[example]]
name = "{name}"
path = "{name}.rs"
crate-type = ["lib"]"#
        )
        .unwrap();
    }
    fs::write(dir.join("Cargo.toml"), manifest).unwrap();
    let result = Command::new(env!("CARGO"))
        .current_dir(&dir)
        .args([
            "check",
            "--offline",
            "--examples",
            "--keep-going",
            "--quiet",
            "--target-dir",
        ])
        .arg(workspace.join("target"))
        .output();
    fs::remove_dir_all(&dir).unwrap();
    let result = result.unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    println!("Checked {} standalone Gallery examples", SAMPLES.len());
}
