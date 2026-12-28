use std::path::Path;

use image::ImageReader;

use crate::error::Error;
use crate::image::header::parse_header;
use crate::image::limits::Limits;

#[derive(Debug, Clone)]
pub struct RenderImage {
    pub rgba: image::RgbaImage,
    /// Original PNG bytes, used for lossless pass-through when no resize is needed.
    pub original_png: Option<Vec<u8>>,
    pub orientation: u16,
}

/// Decode the first frame to RGBA8 after validating header dimensions and
/// applying EXIF orientation.
pub fn load_rgba(path: &Path, limits: &Limits) -> Result<RenderImage, Error> {
    let (header, _) = parse_header(path, limits)?;
    let max_dim = limits.max_pixels.min(u32::MAX as u64) as u32;
    let mut reader = ImageReader::open(path)?;
    let mut decoder_limits = image::Limits::default();
    decoder_limits.max_image_width = Some(max_dim);
    decoder_limits.max_image_height = Some(max_dim);
    decoder_limits.max_alloc = Some(limits.max_alloc_bytes());
    reader.limits(decoder_limits);
    let mut decoded = reader.decode()?;

    if let Some(orientation) = header.orientation.filter(|&v| v > 1)
        && let Some(exif) = image::metadata::Orientation::from_exif(orientation as u8)
    {
        decoded.apply_orientation(exif);
    }

    let rgba = decoded.to_rgba8();
    limits.check_dimensions(rgba.width(), rgba.height())?;
    let original_png =
        if header.format == crate::image::Format::Png && header.orientation.unwrap_or(1) == 1 {
            std::fs::read(path).ok()
        } else {
            None
        };
    Ok(RenderImage {
        rgba,
        original_png,
        orientation: header.orientation.unwrap_or(1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ExtendedColorType, ImageEncoder, RgbaImage};

    #[test]
    fn decodes_png_to_rgba() {
        let img = RgbaImage::from_pixel(4, 3, image::Rgba([10, 20, 30, 255]));
        let mut bytes = Vec::new();
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(img.as_raw(), 4, 3, ExtendedColorType::Rgba8)
            .unwrap();
        let path = std::env::temp_dir().join("termview_decode_test.png");
        std::fs::write(&path, &bytes).unwrap();
        let out = load_rgba(&path, &Limits::new(1024 * 1024, 1000)).unwrap();
        std::fs::remove_file(&path).ok();
        assert_eq!((out.rgba.width(), out.rgba.height()), (4, 3));
        assert_eq!(out.rgba.get_pixel(0, 0).0, [10, 20, 30, 255]);
    }
}
