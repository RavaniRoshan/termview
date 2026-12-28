use std::path::{Path, PathBuf};
use std::process::Command;

use image::{ExtendedColorType, ImageEncoder, RgbaImage};
use serde_json::Value;

fn temp_dir() -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("termview_it_{}_{id}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_png(path: &Path, w: u32, h: u32) {
    let img = RgbaImage::from_pixel(w, h, image::Rgba([12, 34, 56, 255]));
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(img.as_raw(), w, h, ExtendedColorType::Rgba8)
        .unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn run(args: &[&str]) -> std::process::Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_termview"));
    cmd.arg("metadata").args(args);
    cmd.env_remove("CI")
        .env_remove("AGENT_GRAPHICS")
        .env_remove("TERMVIEW_PROTOCOL")
        .env_remove("TERMVIEW_DISABLE")
        .env_remove("NO_GRAPHICS");
    cmd.output().unwrap()
}

#[test]
fn metadata_is_valid_json_with_no_ansi_and_no_pixel_decode() {
    let dir = temp_dir();
    let path = dir.join("sample.png");
    make_png(&path, 640, 480);
    let out = run(&[path.to_str().unwrap(), "--json", "--timing"]);
    assert!(out.status.success());
    assert!(!out.stdout.contains(&0x1b));
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["ok"], true);
    assert_eq!(json["schema_version"], "1.0");
    assert_eq!(json["source"]["format"], "png");
    assert_eq!(json["image"]["width"], 640);
    assert_eq!(json["image"]["height"], 480);
    assert_eq!(json["image"]["has_alpha"], true);
    assert_eq!(json["image"]["animated"], false);
    assert_eq!(json["render"]["mode"], "metadata_only");
    assert_eq!(json["render"]["protocol"], "none");
    assert!(json["timing_ms"].is_object());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn is_image_and_error_exit_codes() {
    let dir = temp_dir();
    let png = dir.join("ok.png");
    make_png(&png, 8, 8);
    let bad = dir.join("bad.png");
    std::fs::write(&bad, b"this is not an image").unwrap();

    let is_image = Command::new(env!("CARGO_BIN_EXE_termview"))
        .args(["is-image", png.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(is_image.status.success());
    assert!(is_image.stdout.is_empty());

    let unsupported = Command::new(env!("CARGO_BIN_EXE_termview"))
        .args(["is-image", bad.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(unsupported.status.code(), Some(3));

    let missing = run(&[dir.join("missing.png").to_str().unwrap()]);
    assert_eq!(missing.status.code(), Some(6));
    let json: Value = serde_json::from_slice(&missing.stdout).unwrap();
    assert_eq!(json["ok"], false);
    assert_eq!(json["error"]["code"], "io_error");

    let huge = run(&[png.to_str().unwrap(), "--max-pixels", "16"]);
    assert_eq!(huge.status.code(), Some(7));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn multiple_paths_emit_array_and_extension_mismatch_warns() {
    let dir = temp_dir();
    let a = dir.join("a.png");
    let b = dir.join("misnamed.jpg");
    make_png(&a, 10, 10);
    make_png(&b, 20, 20);
    let out = run(&[a.to_str().unwrap(), b.to_str().unwrap()]);
    assert!(out.status.success());
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    let items = json.as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["image"]["width"], 10);
    assert_eq!(items[1]["source"]["format"], "png");
    assert!(
        items[1]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap().contains("extension"))
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn bad_path_in_batch_preserves_exit_code_without_breaking_batch() {
    let dir = temp_dir();
    let a = dir.join("a.png");
    make_png(&a, 10, 10);
    let out = run(&[
        a.to_str().unwrap(),
        dir.join("missing.png").to_str().unwrap(),
    ]);
    assert_eq!(out.status.code(), Some(6));
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    let items = json.as_array().unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["ok"], true);
    assert_eq!(items[1]["ok"], false);
    std::fs::remove_dir_all(&dir).ok();
}
