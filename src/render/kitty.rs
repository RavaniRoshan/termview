use std::io::Write;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::{ExtendedColorType, ImageEncoder, RgbaImage};

use crate::error::Error;
use crate::image::{RenderImage, resize_rgba_with_filter};
use crate::render::{RenderBackend, RenderOptions, RenderReport, geometry};

const KITTY_CHUNK_B64: usize = 4096; // must be a multiple of 4 for non-final chunks

pub struct KittyBackend;

impl RenderBackend for KittyBackend {
    fn name(&self) -> &'static str {
        "kitty"
    }

    fn render(
        &self,
        image: &RenderImage,
        options: &RenderOptions,
        out: &mut dyn Write,
    ) -> Result<RenderReport, Error> {
        let budget = if options.agent_limited {
            options.max_output_bytes.min(options.agent_max_bytes)
        } else {
            options.max_output_bytes
        };
        let box_size = (
            (options.geometry.cells_w * options.geometry.cell_w).max(1),
            (options.geometry.cells_h * options.geometry.cell_h).max(1),
        );
        let (png, cols, rows, downscaled, dims) = if image.orientation == 1
            && options.geometry.fit != crate::image::FitMode::Exact
            && image.rgba.width() <= box_size.0
            && image.rgba.height() <= box_size.1
            && let Some(original) = &image.original_png
            && apc_cost(original.len()) <= budget
        {
            let (cols, rows) = cell_placement(&image.rgba, &options.geometry);
            (
                original.clone(),
                cols,
                rows,
                false,
                (image.rgba.width(), image.rgba.height()),
            )
        } else {
            let (png, resized, downscaled) =
                encode_png_within_budget(&image.rgba, options, budget)?;
            let (cols, rows) = cell_placement(&resized, &options.geometry);
            (
                png,
                cols,
                rows,
                downscaled,
                (resized.width(), resized.height()),
            )
        };

        let b64 = STANDARD.encode(&png);
        let chunks: Vec<&[u8]> = b64.as_bytes().chunks(KITTY_CHUNK_B64).collect();
        for (index, chunk) in chunks.iter().enumerate() {
            let more = index + 1 < chunks.len();
            let chunk_text =
                std::str::from_utf8(chunk).map_err(|e| Error::internal(e.to_string()))?;
            if index == 0 {
                write!(
                    out,
                    "\x1b_Ga=T,f=100,q=2,c={cols},r={rows},m={};{chunk_text}\x1b\\",
                    u8::from(more)
                )
                .map_err(Error::from_io)?;
            } else {
                write!(out, "\x1b_Gm={};{chunk_text}\x1b\\", u8::from(more))
                    .map_err(Error::from_io)?;
            }
        }

        let mut warnings = Vec::new();
        if downscaled {
            warnings.push(format!(
                "image downscaled to {}x{} px to stay within the agent payload cap ({} bytes)",
                dims.0, dims.1, budget
            ));
        }
        Ok(RenderReport {
            protocol: self.name(),
            bytes_written: 0,
            width_cells: Some(cols),
            height_cells: Some(rows),
            warnings,
            png_data: Some(png),
        })
    }
}

fn cell_placement(resized: &RgbaImage, geometry: &geometry::Geometry) -> (u32, u32) {
    let cols = resized.width().div_ceil(geometry.cell_w).max(1);
    let rows = resized.height().div_ceil(geometry.cell_h).max(1);
    (cols, rows)
}

/// Approximate encoded APC byte cost of a PNG payload.
fn apc_cost(png_len: usize) -> usize {
    let b64 = png_len.div_ceil(3) * 4;
    let chunks = png_len.div_ceil(3072).max(1);
    b64 + chunks * 40 + 32
}

fn encode_png(img: &RgbaImage) -> Result<Vec<u8>, Error> {
    let mut out = Vec::with_capacity(img.len() / 4);
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            ExtendedColorType::Rgba8,
        )
        .map_err(|e| Error::render(format!("PNG encoding failed: {e}")))?;
    Ok(out)
}

fn encode_png_within_budget(
    source: &RgbaImage,
    options: &RenderOptions,
    budget: usize,
) -> Result<(Vec<u8>, RgbaImage, bool), Error> {
    let mut target = options.geometry.fit_pixels(source);
    let mut downscaled = false;
    loop {
        let png = encode_png(&target)?;
        if apc_cost(png.len()) <= budget || (target.width() == 1 && target.height() == 1) {
            if apc_cost(png.len()) > budget {
                return Err(Error::limit(
                    "cannot fit even a 1x1 image within the output byte cap",
                ));
            }
            return Ok((png, target, downscaled));
        }
        downscaled = true;
        let nw = ((target.width() as f64) * 0.8).floor() as u32;
        let nh = ((target.height() as f64) * 0.8).floor() as u32;
        target = resize_rgba_with_filter(
            source,
            (nw.max(1), nh.max(1)),
            crate::image::FitMode::Contain,
            true,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{ColorDepth, FitArg};
    use crate::detect::capabilities::ColorDepthChoice;
    use crate::platform::TerminalSize;
    use crate::render::color::ColorMode;
    use crate::render::render_limited;

    fn options(
        max_output_bytes: usize,
        agent_max_bytes: usize,
        agent_limited: bool,
    ) -> RenderOptions {
        RenderOptions {
            geometry: geometry::Geometry::new(
                TerminalSize {
                    cols: 40,
                    rows: 20,
                    xpixel: 0,
                    ypixel: 0,
                },
                None,
                None,
                None,
                FitArg::Contain,
                false,
            ),
            color_mode: ColorMode::from_options(
                true,
                ColorDepth::Auto,
                ColorDepthChoice::Truecolor,
            )
            .unwrap(),
            background: [0, 0, 0],
            max_output_bytes,
            agent_max_bytes,
            agent_limited,
        }
    }

    fn render_image(w: u32, h: u32) -> RenderImage {
        RenderImage {
            rgba: RgbaImage::from_pixel(w, h, image::Rgba([10, 20, 30, 255])),
            original_png: None,
            orientation: 1,
        }
    }

    #[test]
    fn chunks_are_at_most_4096_base64_bytes_and_coalesce() {
        let opts = options(8 * 1024 * 1024, 2 * 1024 * 1024, false);
        let mut out = Vec::new();
        let report =
            render_limited(&KittyBackend, &render_image(200, 100), &opts, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(report.protocol, "kitty");
        assert!(report.png_data.is_some());
        assert!(text.starts_with("\x1b_Ga=T,f=100,q=2,c="));
        let chunks: Vec<&str> = text.split("\x1b\\").filter(|s| !s.is_empty()).collect();
        assert_eq!(chunks.len(), 1, "small image should be one chunk");
        for chunk in &chunks {
            let payload = chunk.split_once(';').unwrap().1;
            assert!(payload.len() <= 4096);
            assert!(STANDARD.decode(payload).is_ok());
        }
        assert!(text.contains("m=0;"));
    }

    #[test]
    fn large_image_splits_into_valid_chunks() {
        // Pseudo-random pixels prevent a tiny highly-compressible PNG.
        let mut rgba = RgbaImage::new(300, 200);
        let mut state: u32 = 0x1234_5678;
        for p in rgba.pixels_mut() {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *p = image::Rgba([(state >> 16) as u8, (state >> 8) as u8, state as u8, 255]);
        }
        let img = RenderImage {
            rgba,
            original_png: None,
            orientation: 1,
        };
        let opts = options(8 * 1024 * 1024, 2 * 1024 * 1024, false);
        let mut out = Vec::new();
        render_limited(&KittyBackend, &img, &opts, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        let chunks: Vec<&str> = text.split("\x1b\\").filter(|s| !s.is_empty()).collect();
        assert!(chunks.len() > 1);
        for (i, chunk) in chunks.iter().enumerate() {
            let (control, payload) = chunk.split_once(';').unwrap();
            assert!(payload.len() <= 4096);
            if i + 1 < chunks.len() {
                assert_eq!(payload.len() % 4, 0);
                assert!(control.contains("m=1"));
            } else {
                assert!(control.contains("m=0"));
            }
        }
        assert!(chunks[1..].iter().all(|c| !c.contains("a=T")));
    }

    #[test]
    fn agent_cap_downscales_and_warns() {
        let opts = options(2 * 1024, 512, true);
        let mut out = Vec::new();
        let report =
            render_limited(&KittyBackend, &render_image(400, 300), &opts, &mut out).unwrap();
        assert!(report.warnings.iter().any(|w| w.contains("downscaled")));
        assert!(out.len() <= 2 * 1024 + 64);
    }
}
