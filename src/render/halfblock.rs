use std::io::Write;

use crate::error::Error;
use crate::image::RenderImage;
use crate::render::{RenderBackend, RenderOptions, RenderReport, color};

pub struct HalfblockBackend;

impl RenderBackend for HalfblockBackend {
    fn name(&self) -> &'static str {
        "halfblock"
    }

    fn render(
        &self,
        image: &RenderImage,
        options: &RenderOptions,
        out: &mut dyn Write,
    ) -> Result<RenderReport, Error> {
        let sampled = options.geometry.fit_halfblock(&image.rgba);
        let width = sampled.width();
        let height = (sampled.height() / 2 * 2).max(2);
        let mode = options.color_mode;

        let mut last_colors: Option<(String, String)> = None;
        for y in (0..height).step_by(2) {
            for x in 0..width {
                let top = color::composite_alpha(sampled.get_pixel(x, y).0, options.background);
                let bottom =
                    color::composite_alpha(sampled.get_pixel(x, y + 1).0, options.background);
                match mode {
                    color::ColorMode::None => {
                        let avg = [
                            ((u16::from(top[0]) + u16::from(bottom[0])) / 2) as u8,
                            ((u16::from(top[1]) + u16::from(bottom[1])) / 2) as u8,
                            ((u16::from(top[2]) + u16::from(bottom[2])) / 2) as u8,
                        ];
                        write!(out, "{}", color::luminance_char(avg)).map_err(Error::from_io)?;
                    }
                    _ => {
                        let fg = encode_color(top, mode, true);
                        let bg = encode_color(bottom, mode, false);
                        let pair = (fg.clone(), bg.clone());
                        if last_colors.as_ref() != Some(&pair) {
                            write!(out, "\x1b[{fg}m\x1b[{bg}m").map_err(Error::from_io)?;
                            last_colors = Some(pair);
                        }
                        write!(out, "▀").map_err(Error::from_io)?;
                    }
                }
            }
            if mode != color::ColorMode::None {
                write!(out, "\x1b[0m").map_err(Error::from_io)?;
                last_colors = None;
            }
            writeln!(out).map_err(Error::from_io)?;
        }

        Ok(RenderReport {
            protocol: self.name(),
            bytes_written: 0,
            width_cells: Some(width),
            height_cells: Some(height / 2),
            warnings: Vec::new(),
            png_data: None,
        })
    }
}

fn encode_color(rgb: [u8; 3], mode: color::ColorMode, foreground: bool) -> String {
    match mode {
        color::ColorMode::Truecolor => {
            format!(
                "{};2;{};{};{}",
                if foreground { 38 } else { 48 },
                rgb[0],
                rgb[1],
                rgb[2]
            )
        }
        color::ColorMode::C256 => {
            format!(
                "{};5;{}",
                if foreground { 38 } else { 48 },
                color::rgb_to_256(rgb)
            )
        }
        color::ColorMode::None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::FitArg;
    use crate::image::{Format, Header};
    use crate::platform::TerminalSize;
    use crate::render::geometry::Geometry;
    use crate::render::render_limited;

    fn options(color_mode: color::ColorMode) -> RenderOptions {
        RenderOptions {
            geometry: Geometry::new(
                TerminalSize {
                    cols: 20,
                    rows: 10,
                    xpixel: 0,
                    ypixel: 0,
                },
                None,
                None,
                None,
                FitArg::Contain,
                false,
            ),
            color_mode,
            background: [0, 0, 0],
            max_output_bytes: 1024 * 1024,
            agent_limited: false,
            agent_max_bytes: 2 * 1024 * 1024,
        }
    }

    fn image() -> RenderImage {
        RenderImage {
            rgba: image::RgbaImage::from_pixel(40, 20, image::Rgba([255, 0, 0, 255])),
            header: Header {
                format: Format::Png,
                width: 40,
                height: 20,
                animated: Some(false),
                frames: Some(1),
                has_alpha: Some(true),
                orientation: Some(1),
            },
        }
    }

    #[test]
    fn truecolor_output_uses_half_block_and_resets() {
        let mut out = Vec::new();
        let report = render_limited(
            &HalfblockBackend,
            &image(),
            &options(color::ColorMode::Truecolor),
            &mut out,
        )
        .unwrap();
        let text = String::from_utf8(out).unwrap();
        assert_eq!(report.protocol, "halfblock");
        assert_eq!(report.height_cells, Some(5));
        assert!(text.contains("▀"));
        assert!(text.contains("\x1b[38;2;255;0;0m"));
        assert!(text.contains("\x1b[48;2;255;0;0m"));
        assert!(text.ends_with("\x1b[0m\n"));
        assert!(!text.contains("38;2;255;0;0m\x1b[38;2;255;0;0m")); // coalesced
    }

    #[test]
    fn no_color_output_is_ascii_ramp_without_ansi() {
        let mut out = Vec::new();
        let report = render_limited(
            &HalfblockBackend,
            &image(),
            &options(color::ColorMode::None),
            &mut out,
        )
        .unwrap();
        assert_eq!(report.protocol, "halfblock");
        assert!(!out.contains(&0x1b));
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains(':')); // pure red maps to a mid-ramp glyph
    }

    #[test]
    fn output_cap_is_enforced_with_limit_exit_code() {
        let mut opts = options(color::ColorMode::Truecolor);
        opts.max_output_bytes = 32;
        let err = render_limited(&HalfblockBackend, &image(), &opts, Vec::new()).unwrap_err();
        assert_eq!(err.exit_code(), 7);
    }
}
