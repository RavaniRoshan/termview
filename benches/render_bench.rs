use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;

use image::{ExtendedColorType, ImageEncoder, RgbaImage};

fn fixture() -> PathBuf {
    let w = 1280u32;
    let h = 720u32;
    let mut img = RgbaImage::new(w, h);
    let mut state: u32 = 0x1234_5678;
    for p in img.pixels_mut() {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        *p = image::Rgba([(state >> 16) as u8, (state >> 8) as u8, state as u8, 255]);
    }
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes)
        .write_image(img.as_raw(), w, h, ExtendedColorType::Rgba8)
        .unwrap();
    let path = std::env::temp_dir().join(format!("termview_bench_{}.png", std::process::id()));
    std::fs::write(&path, bytes).unwrap();
    path
}

fn measure(label: &str, args: &[&str], runs: u32) {
    let mut total = 0u128;
    for _ in 0..runs {
        let started = Instant::now();
        let out = Command::new(env!("CARGO_BIN_EXE_termview"))
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "{label} failed");
        total += started.elapsed().as_micros();
    }
    println!(
        "{label}: {} us average over {runs} runs",
        total / u128::from(runs)
    );
}

fn main() {
    let path = fixture();
    let p = path.to_str().unwrap();
    measure("detect --json", &["detect", "--json"], 10);
    measure("metadata --json", &["metadata", p, "--json"], 10);
    measure(
        "halfblock 80x23",
        &[
            "render",
            "--to",
            "halfblock",
            "--width",
            "80",
            "--height",
            "23",
            p,
        ],
        10,
    );
    measure(
        "kitty 80x23",
        &[
            "render", "--to", "kitty", "--width", "80", "--height", "23", p,
        ],
        10,
    );
    std::fs::remove_file(&path).ok();
}
