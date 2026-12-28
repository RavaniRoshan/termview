use image::RgbaImage;
use image::imageops::FilterType;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FitMode {
    Contain,
    Cover,
    Exact,
}

/// Compute the resized pixel dimensions for a given fit mode within a pixel box.
/// Contain and cover preserve aspect ratio and never upscale.
pub fn calculate_fit(src: (u32, u32), box_size: (u32, u32), fit: FitMode) -> (u32, u32) {
    let (sw, sh) = src;
    let (bw, bh) = box_size;
    if sw == 0 || sh == 0 || bw == 0 || bh == 0 {
        return (1, 1);
    }
    match fit {
        FitMode::Exact => (bw.max(1), bh.max(1)),
        FitMode::Contain => {
            let scale = ((bw as f64) / (sw as f64))
                .min((bh as f64) / (sh as f64))
                .min(1.0);
            let w = ((sw as f64 * scale).round() as u32).clamp(1, bw);
            let h = ((sh as f64 * scale).round() as u32).clamp(1, bh);
            (w, h)
        }
        FitMode::Cover => {
            let scale = ((bw as f64) / (sw as f64))
                .max((bh as f64) / (sh as f64))
                .min(1.0);
            let w = ((sw as f64 * scale).round() as u32).max(1).min(sw);
            let h = ((sh as f64 * scale).round() as u32).max(1).min(sh);
            (w, h)
        }
    }
}

pub fn resize_rgba(img: &RgbaImage, box_size: (u32, u32), fit: FitMode) -> RgbaImage {
    resize_rgba_with_filter(img, box_size, fit, false)
}

/// `fast` selects Triangle filtering, which is preferable when the terminal
/// performs a second scaling pass (Kitty/iTerm2/Sixel) or when latency matters.
pub fn resize_rgba_with_filter(
    img: &RgbaImage,
    box_size: (u32, u32),
    fit: FitMode,
    fast: bool,
) -> RgbaImage {
    let fitted = calculate_fit((img.width(), img.height()), box_size, fit);
    let downscaling = fitted.0 < img.width() || fitted.1 < img.height();
    let filter = if downscaling && !fast {
        FilterType::Lanczos3
    } else {
        FilterType::Triangle
    };
    let resized = image::imageops::resize(img, fitted.0, fitted.1, filter);
    if fit == FitMode::Cover && (fitted.0 > box_size.0 || fitted.1 > box_size.1) {
        let left = (fitted.0.saturating_sub(box_size.0)) / 2;
        let top = (fitted.1.saturating_sub(box_size.1)) / 2;
        image::imageops::crop_imm(
            &resized,
            left,
            top,
            box_size.0.min(fitted.0),
            box_size.1.min(fitted.1),
        )
        .to_image()
    } else {
        resized
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contain_preserves_aspect_and_never_upscales() {
        assert_eq!(
            calculate_fit((200, 100), (80, 80), FitMode::Contain),
            (80, 40)
        );
        assert_eq!(
            calculate_fit((10, 10), (80, 80), FitMode::Contain),
            (10, 10)
        );
    }

    #[test]
    fn cover_fills_box_and_crops() {
        let img = RgbaImage::from_pixel(200, 100, image::Rgba([255, 0, 0, 255]));
        let out = resize_rgba(&img, (80, 80), FitMode::Cover);
        assert_eq!((out.width(), out.height()), (80, 80));
    }

    #[test]
    fn exact_stretches_to_box() {
        assert_eq!(calculate_fit((10, 20), (80, 30), FitMode::Exact), (80, 30));
    }
}
