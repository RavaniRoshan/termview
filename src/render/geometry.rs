use crate::cli::FitArg;
use crate::image::{FitMode, calculate_fit, resize_rgba, resize_rgba_with_filter};
use crate::platform::TerminalSize;

pub const DEFAULT_CELL_WIDTH: u32 = 8;
pub const DEFAULT_CELL_HEIGHT: u32 = 16;

#[derive(Debug, Clone, Copy)]
pub struct Geometry {
    pub cells_w: u32,
    pub cells_h: u32,
    pub cell_w: u32,
    pub cell_h: u32,
    pub fit: FitMode,
}

impl Geometry {
    pub fn new(
        size: TerminalSize,
        override_pixels: Option<(u32, u32)>,
        width: Option<u32>,
        height: Option<u32>,
        fit: FitArg,
        preview: bool,
    ) -> Self {
        let (cell_w, cell_h) = match override_pixels {
            Some(p) => p,
            None if size.xpixel > 0 && size.ypixel > 0 && size.cols > 0 && size.rows > 0 => {
                let w = (size.xpixel / size.cols).max(1);
                let h = (size.ypixel / size.rows).max(1);
                (w, h)
            }
            _ => (DEFAULT_CELL_WIDTH, DEFAULT_CELL_HEIGHT),
        };
        let reserve = if preview { 0 } else { 1 };
        let cells_w = width.unwrap_or(size.cols).max(1);
        let cells_h = height
            .unwrap_or(size.rows.saturating_sub(reserve).max(1))
            .max(1);
        let fit = match fit {
            FitArg::Contain => FitMode::Contain,
            FitArg::Cover => FitMode::Cover,
            FitArg::Exact => FitMode::Exact,
        };
        Self {
            cells_w,
            cells_h,
            cell_w,
            cell_h,
            fit,
        }
    }

    /// Sample an image into a pixel buffer whose vertical rows pair up into
    /// character cells (2 rows per cell), honoring reported cell aspect ratio.
    pub fn fit_halfblock(&self, img: &image::RgbaImage) -> image::RgbaImage {
        let unit = self.cell_w.min((self.cell_h / 2).max(1)).max(1);
        let px_w = ((self.cells_w * self.cell_w) / unit).max(1);
        let px_h_raw = ((self.cells_h * self.cell_h) / unit).max(2);
        let px_h = (px_h_raw / 2 * 2).max(2);
        let box_size = (px_w, px_h);
        let (fw, fh) = calculate_fit((img.width(), img.height()), box_size, self.fit);
        let fh = (fh / 2 * 2).max(2);
        let target = match self.fit {
            FitMode::Contain | FitMode::Cover => (fw.min(px_w), fh.min(px_h)),
            FitMode::Exact => box_size,
        };
        resize_rgba(img, target, self.fit)
    }

    /// Compute the target pixel box for protocol backends that accept pixels
    /// (Kitty, iTerm2, Sixel).
    pub fn fit_pixels(&self, img: &image::RgbaImage) -> image::RgbaImage {
        let box_size = (
            (self.cells_w * self.cell_w).max(1),
            (self.cells_h * self.cell_h).max(1),
        );
        resize_rgba_with_filter(img, box_size, self.fit, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_cell_size_is_8x16() {
        let g = Geometry::new(
            TerminalSize::fallback(),
            None,
            None,
            None,
            FitArg::Contain,
            false,
        );
        assert_eq!((g.cell_w, g.cell_h), (8, 16));
        assert_eq!((g.cells_w, g.cells_h), (80, 23));
    }

    #[test]
    fn preview_uses_all_rows() {
        let g = Geometry::new(
            TerminalSize::fallback(),
            None,
            None,
            None,
            FitArg::Contain,
            true,
        );
        assert_eq!(g.cells_h, 24);
    }

    #[test]
    fn reported_pixel_geometry_is_used() {
        let size = TerminalSize {
            cols: 100,
            rows: 40,
            xpixel: 1000,
            ypixel: 800,
        };
        let g = Geometry::new(size, None, None, None, FitArg::Contain, false);
        assert_eq!((g.cell_w, g.cell_h), (10, 20));
    }

    #[test]
    fn halfblock_output_has_even_height() {
        let g = Geometry::new(
            TerminalSize::fallback(),
            None,
            None,
            None,
            FitArg::Contain,
            false,
        );
        let img = image::RgbaImage::from_pixel(100, 75, image::Rgba([1, 2, 3, 255]));
        let out = g.fit_halfblock(&img);
        assert_eq!(out.height() % 2, 0);
        assert!(out.width() <= g.cells_w);
    }
}
