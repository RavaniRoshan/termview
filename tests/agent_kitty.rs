use std::path::PathBuf;
use std::process::Command;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::{ExtendedColorType, ImageEncoder, RgbaImage};
use serde_json::Value;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("termview_ag_{name}_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn make_png(path: &PathBuf, w: u32, h: u32) {
    let mut img = RgbaImage::new(w, h);
    let mut state: u32 = 0x9e37_79b9;
    for p in img.pixels_mut() {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *p = image::Rgba([(state >> 16) as u8, (state >> 8) as u8, state as u8, 255]);
    }
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(img.as_raw(), w, h, ExtendedColorType::Rgba8)
        .unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn base_cmd() -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_termview"));
    cmd.env_remove("TERM")
        .env_remove("TERM_PROGRAM")
        .env_remove("CI")
        .env_remove("TERMVIEW_PROTOCOL")
        .env_remove("TERMVIEW_DISABLE")
        .env_remove("NO_GRAPHICS");
    cmd
}

fn collect_apc_payload(stdout: &[u8]) -> Vec<u8> {
    let text = std::str::from_utf8(stdout).unwrap();
    assert!(text.starts_with("\x1b_Ga=T,f=100,q=2,"));
    let mut encoded = String::new();
    for chunk in text.split("\x1b\\").filter(|s| !s.is_empty()) {
        let (_, payload) = chunk.split_once(';').unwrap();
        assert!(payload.len() <= 4096);
        encoded.push_str(payload);
    }
    STANDARD.decode(encoded).unwrap()
}

#[test]
fn agent_graphics_kitty_emits_extractable_png_on_pipe() {
    let dir = temp_dir("kitty");
    let png = dir.join("a.png");
    make_png(&png, 120, 80);
    let out = base_cmd()
        .env("AGENT_GRAPHICS", "kitty")
        .args([
            "view",
            "--width",
            "40",
            "--height",
            "20",
            png.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let payload = collect_apc_payload(&out.stdout);
    let decoded = image::load_from_memory(&payload).unwrap();
    assert!(decoded.width() > 0 && decoded.height() > 0);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn agent_metadata_sidecar_and_payload_cap() {
    let dir = temp_dir("cap");
    let png = dir.join("a.png");
    let sidecar = dir.join("meta.json");
    make_png(&png, 400, 300);
    let out = base_cmd()
        .env("AGENT_GRAPHICS", "kitty,metadata")
        .args([
            "view",
            "--max-agent-bytes",
            "4096",
            "--metadata-out",
            sidecar.to_str().unwrap(),
            png.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stdout.len() <= 4096 + 256);
    let payload = collect_apc_payload(&out.stdout);
    assert!(payload.len() <= 4096);
    let json: Value = serde_json::from_slice(&std::fs::read(&sidecar).unwrap()).unwrap();
    assert_eq!(json["image"]["width"], 400);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn artifact_mode_bypasses_ci_and_honors_emit_png() {
    let dir = temp_dir("artifact");
    let png = dir.join("a.png");
    let emit = dir.join("resized.png");
    make_png(&png, 100, 80);
    let out = base_cmd()
        .env("CI", "true")
        .args([
            "render",
            "--to",
            "kitty",
            "--width",
            "10",
            "--height",
            "5",
            "--emit-png",
            emit.to_str().unwrap(),
            png.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let payload = collect_apc_payload(&out.stdout);
    let decoded = image::load_from_memory(&payload).unwrap();
    assert!(decoded.width() <= 80 && decoded.height() <= 80);
    let emitted = image::load_from_memory(&std::fs::read(&emit).unwrap()).unwrap();
    assert_eq!(emitted.width(), decoded.width());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn unsupported_artifact_protocol_exits_nine() {
    let dir = temp_dir("errors");
    let png = dir.join("a.png");
    make_png(&png, 10, 10);
    let out = base_cmd()
        .args(["render", "--to", "sixel", png.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(9));
    let out = base_cmd()
        .args(["render", "--to", "auto", png.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    std::fs::remove_dir_all(&dir).ok();
}
