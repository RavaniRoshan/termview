use std::sync::OnceLock;

use crate::cli::ColorDepth;
use crate::detect::capabilities::ColorDepthChoice;
use crate::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    Truecolor,
    C256,
    None,
}

impl ColorMode {
    pub fn from_options(
        ansi_enabled: bool,
        requested: ColorDepth,
        detected: ColorDepthChoice,
    ) -> Result<Self, Error> {
        if requested == ColorDepth::C16 {
            return Err(Error::protocol_unavailable(
                "--colors 16 is deferred to 0.2; use --colors 256 or --colors truecolor",
            ));
        }
        if !ansi_enabled {
            return Ok(Self::None);
        }
        match requested {
            ColorDepth::C16 => unreachable!("checked above"),
            ColorDepth::C256 => Ok(Self::C256),
            ColorDepth::Truecolor => Ok(Self::Truecolor),
            ColorDepth::Auto => Ok(match detected {
                ColorDepthChoice::Truecolor => Self::Truecolor,
                ColorDepthChoice::C256 => Self::C256,
            }),
        }
    }
}

pub fn composite_alpha(pixel: [u8; 4], background: [u8; 3]) -> [u8; 3] {
    let a = u32::from(pixel[3]);
    if a == 255 {
        return [pixel[0], pixel[1], pixel[2]];
    }
    let inv = 255 - a;
    let blend =
        |fg: u8, bg: u8| -> u8 { ((u32::from(fg) * a + u32::from(bg) * inv + 127) / 255) as u8 };
    [
        blend(pixel[0], background[0]),
        blend(pixel[1], background[1]),
        blend(pixel[2], background[2]),
    ]
}

fn xterm_palette() -> &'static [[u8; 3]; 256] {
    static PALETTE: OnceLock<[[u8; 3]; 256]> = OnceLock::new();
    PALETTE.get_or_init(|| {
        let mut p = [[0u8; 3]; 256];
        let base: [[u8; 3]; 16] = [
            [0, 0, 0],
            [128, 0, 0],
            [0, 128, 0],
            [128, 128, 0],
            [0, 0, 128],
            [128, 0, 128],
            [0, 128, 128],
            [192, 192, 192],
            [128, 128, 128],
            [255, 0, 0],
            [0, 255, 0],
            [255, 255, 0],
            [0, 0, 255],
            [255, 0, 255],
            [0, 255, 255],
            [255, 255, 255],
        ];
        p[..16].copy_from_slice(&base);
        let levels = [0u8, 95, 135, 175, 215, 255];
        let mut idx = 16;
        for r in levels {
            for g in levels {
                for b in levels {
                    p[idx] = [r, g, b];
                    idx += 1;
                }
            }
        }
        for i in 0..24 {
            let v = (8 + i * 10) as u8;
            p[232 + i] = [v, v, v];
        }
        p
    })
}

pub fn rgb_to_256(rgb: [u8; 3]) -> u8 {
    let palette = xterm_palette();
    let mut best = 0u8;
    let mut best_dist = u32::MAX;
    for (i, candidate) in palette.iter().enumerate() {
        let dr = i32::from(rgb[0]) - i32::from(candidate[0]);
        let dg = i32::from(rgb[1]) - i32::from(candidate[1]);
        let db = i32::from(rgb[2]) - i32::from(candidate[2]);
        let dist = (dr * dr) as u32 + (dg * dg) as u32 + (db * db) as u32;
        if dist < best_dist {
            best_dist = dist;
            best = i as u8;
        }
    }
    best
}

const RAMP: &[u8] = b" .:-=+*#%@";

pub fn luminance_char(rgb: [u8; 3]) -> char {
    let lum = (77 * u32::from(rgb[0]) + 150 * u32::from(rgb[1]) + 29 * u32::from(rgb[2])) / 256;
    let idx = ((lum as usize) * (RAMP.len() - 1) / 255).min(RAMP.len() - 1);
    RAMP[idx] as char
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alpha_composite_blends_and_shortcuts_opaque() {
        assert_eq!(composite_alpha([255, 0, 0, 255], [0, 0, 0]), [255, 0, 0]);
        assert_eq!(composite_alpha([255, 0, 0, 0], [0, 0, 255]), [0, 0, 255]);
    }

    #[test]
    fn palette_maps_exact_cube_colors() {
        assert_eq!(rgb_to_256([0, 0, 0]), 0);
        assert_eq!(rgb_to_256([255, 255, 255]), 15);
        assert_eq!(rgb_to_256([95, 0, 0]), 52);
        assert_eq!(rgb_to_256([8, 8, 8]), 232);
    }

    #[test]
    fn luminance_ramp_is_monotonic() {
        assert_eq!(luminance_char([0, 0, 0]), ' ');
        assert_eq!(luminance_char([255, 255, 255]), '@');
    }
}
