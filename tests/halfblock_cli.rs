use std::path::PathBuf;
use std::process::Command;

use image::{ExtendedColorType, ImageEncoder, RgbaImage};
use serde_json::Value;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("termview_hb_{name}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_png(path: &PathBuf, w: u32, h: u32) {
    let img = RgbaImage::from_pixel(w, h, image::Rgba([200, 100, 50, 255]));
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(img.as_raw(), w, h, ExtendedColorType::Rgba8)
        .unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn base_cmd() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_termview"));
    cmd.env_remove("CI")
        .env_remove("AGENT_GRAPHICS")
        .env_remove("TERMVIEW_PROTOCOL")
        .env_remove("TERMVIEW_DISABLE")
        .env_remove("NO_GRAPHICS")
        .env_remove("NO_COLOR");
    cmd
}

#[test]
fn forced_halfblock_emits_ansi_blocks() {
    let dir = temp_dir("ansi");
    let png = dir.join("a.png");
    make_png(&png, 100, 50);
    let out = base_cmd()
        .args([
            "view",
            "--protocol",
            "halfblock",
            "--force-graphics",
            "--ansi",
            "always",
            "--colors",
            "truecolor",
            "--width",
            "10",
            "--height",
            "5",
            png.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains('▀'));
    assert!(text.contains("\x1b[38;2;200;100;50m"));
    assert!(text.contains("\x1b[0m\n"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn no_color_mode_emits_no_ansi() {
    let dir = temp_dir("nocolor");
    let png = dir.join("a.png");
    make_png(&png, 100, 50);
    let out = base_cmd()
        .args([
            "view",
            "--protocol",
            "halfblock",
            "--force-graphics",
            "--ansi",
            "never",
            "--width",
            "10",
            "--height",
            "5",
            png.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(!out.stdout.contains(&0x1b));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn non_tty_view_degrades_to_metadata_json() {
    let dir = temp_dir("degrade");
    let png = dir.join("a.png");
    make_png(&png, 100, 50);
    let out = base_cmd()
        .args(["view", png.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(!out.stdout.contains(&0x1b));
    let json: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(json["render"]["mode"], "metadata_only");
    assert_eq!(json["image"]["width"], 100);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn metadata_out_sidecar_is_valid_json() {
    let dir = temp_dir("sidecar");
    let png = dir.join("a.png");
    let sidecar = dir.join("meta.json");
    make_png(&png, 100, 50);
    let out = base_cmd()
        .args([
            "view",
            "--protocol",
            "halfblock",
            "--force-graphics",
            "--ansi",
            "always",
            "--metadata-out",
            sidecar.to_str().unwrap(),
            "--width",
            "8",
            "--height",
            "4",
            png.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let json: Value = serde_json::from_slice(&std::fs::read(&sidecar).unwrap()).unwrap();
    assert_eq!(json["image"]["width"], 100);
    assert_eq!(json["ok"], true);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn deferred_color_depth_and_bad_background_fail_deterministically() {
    let dir = temp_dir("errors");
    let png = dir.join("a.png");
    make_png(&png, 10, 10);
    let out = base_cmd()
        .args([
            "view",
            "--protocol",
            "halfblock",
            "--force-graphics",
            "--colors",
            "16",
            png.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(9));

    let out = base_cmd()
        .args(["view", "--background", "ZZZZZZ", png.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    std::fs::remove_dir_all(&dir).ok();
}
