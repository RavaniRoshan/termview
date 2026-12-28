use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::error::Error;
use crate::image::limits::Limits;

/// Bound header inspection so a huge file cannot exhaust memory when metadata
/// is requested. Frame counting may return `None` when a scan is truncated.
const HEADER_SCAN_LIMIT: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Png,
    Jpeg,
    Gif,
    Webp,
    Bmp,
    Tiff,
}

impl Format {
    pub fn from_magic(bytes: &[u8]) -> Option<Self> {
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            Some(Self::Jpeg)
        } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            Some(Self::Gif)
        } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            Some(Self::Webp)
        } else if bytes.starts_with(b"BM") {
            Some(Self::Bmp)
        } else if bytes.starts_with(b"II*\x00") || bytes.starts_with(b"MM\x00*") {
            Some(Self::Tiff)
        } else {
            None
        }
    }

    pub fn from_extension(path: &Path) -> Option<Self> {
        match path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref()
        {
            Some("png") => Some(Self::Png),
            Some("jpg" | "jpeg") => Some(Self::Jpeg),
            Some("gif") => Some(Self::Gif),
            Some("webp") => Some(Self::Webp),
            Some("bmp") => Some(Self::Bmp),
            Some("tif" | "tiff") => Some(Self::Tiff),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpeg",
            Self::Gif => "gif",
            Self::Webp => "webp",
            Self::Bmp => "bmp",
            Self::Tiff => "tiff",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub format: Format,
    pub width: u32,
    pub height: u32,
    pub animated: Option<bool>,
    pub frames: Option<u32>,
    pub has_alpha: Option<bool>,
    pub orientation: Option<u16>,
}

pub fn parse_header(path: &Path, limits: &Limits) -> Result<(Header, u64), Error> {
    let meta =
        std::fs::metadata(path).map_err(|e| Error::io(format!("{}: {e}", path.display())))?;
    let file_len = meta.len();
    limits.check_file_size(file_len)?;
    if file_len == 0 {
        return Err(Error::decode("empty file"));
    }

    let scan = file_len.min(HEADER_SCAN_LIMIT) as usize;
    let mut buf = vec![0u8; scan];
    let mut file = File::open(path).map_err(|e| Error::io(format!("{}: {e}", path.display())))?;
    let read = file
        .read(&mut buf)
        .map_err(|e| Error::io(format!("{}: {e}", path.display())))?;
    buf.truncate(read);

    let format = Format::from_magic(&buf)
        .ok_or_else(|| Error::unsupported_format("unrecognized image magic bytes"))?;
    let complete = file_len <= HEADER_SCAN_LIMIT;
    let mut header = match format {
        Format::Png => parse_png(&buf)?,
        Format::Jpeg => parse_jpeg(&buf)?,
        Format::Gif => parse_gif(&buf, complete)?,
        Format::Webp => parse_webp(&buf, complete)?,
        Format::Bmp => parse_bmp(&buf)?,
        Format::Tiff => parse_tiff(&buf)?,
    };
    header.format = format;
    limits.check_dimensions(header.width, header.height)?;
    Ok((header, file_len))
}

struct Parsed {
    width: u32,
    height: u32,
    animated: Option<bool>,
    frames: Option<u32>,
    has_alpha: Option<bool>,
    orientation: Option<u16>,
}

impl Parsed {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            animated: Some(false),
            frames: Some(1),
            has_alpha: Some(false),
            orientation: Some(1),
        }
    }

    fn into_header(self, format: Format) -> Header {
        Header {
            format,
            width: self.width,
            height: self.height,
            animated: self.animated,
            frames: self.frames,
            has_alpha: self.has_alpha,
            orientation: self.orientation,
        }
    }
}

fn parse_png(data: &[u8]) -> Result<Header, Error> {
    let mut pos = 8usize;
    let mut result: Option<Parsed> = None;
    let mut has_trns = false;
    let mut exif_orientation = None;

    while pos + 8 <= data.len() {
        let len = u32::from_be_bytes(data[pos..pos + 4].try_into().unwrap()) as usize;
        let kind = &data[pos + 4..pos + 8];
        let data_start = pos + 8;
        let data_end = data_start.saturating_add(len);
        if data_end > data.len() {
            break;
        }
        match kind {
            b"IHDR" => {
                if len < 13 {
                    return Err(Error::decode("PNG IHDR chunk is too short"));
                }
                let width =
                    u32::from_be_bytes(data[data_start..data_start + 4].try_into().unwrap());
                let height =
                    u32::from_be_bytes(data[data_start + 4..data_start + 8].try_into().unwrap());
                let color_type = data[data_start + 9];
                let alpha = matches!(color_type, 4 | 6) || color_type == 3;
                let mut parsed = Parsed::new(width, height);
                parsed.has_alpha = Some(alpha);
                result = Some(parsed);
            }
            b"tRNS" => has_trns = true,
            b"acTL" => {
                if len >= 8 {
                    let frames = u32::from_be_bytes(
                        data[data_start + 4..data_start + 8].try_into().unwrap(),
                    );
                    if let Some(parsed) = &mut result {
                        parsed.frames = Some(frames);
                        parsed.animated = Some(frames > 1);
                    }
                }
            }
            b"eXIf" => {
                exif_orientation = parse_tiff_orientation(&data[data_start..data_end]);
            }
            b"IDAT" | b"IEND" => break,
            _ => {}
        }
        pos = data_end.saturating_add(4); // CRC
    }

    let mut parsed = result.ok_or_else(|| Error::decode("PNG missing IHDR chunk"))?;
    if has_trns {
        parsed.has_alpha = Some(true);
    }
    if let Some(orientation) = exif_orientation {
        parsed.orientation = Some(orientation);
    }
    Ok(parsed.into_header(Format::Png))
}

fn parse_jpeg(data: &[u8]) -> Result<Header, Error> {
    if data.len() < 4 || data[0] != 0xff || data[1] != 0xd8 {
        return Err(Error::decode("invalid JPEG SOI marker"));
    }
    let mut pos = 2usize;
    let mut dims: Option<(u32, u32)> = None;
    let mut orientation = None;

    while pos + 1 < data.len() {
        if data[pos] != 0xff {
            pos += 1;
            continue;
        }
        while pos < data.len() && data[pos] == 0xff {
            pos += 1;
        }
        if pos >= data.len() {
            break;
        }
        let marker = data[pos];
        pos += 1;
        if marker == 0xd9 || marker == 0xda {
            break; // end of image / start of scan
        }
        if marker == 0x01 || (0xd0..=0xd7).contains(&marker) {
            continue; // standalone markers
        }
        if pos + 2 > data.len() {
            break;
        }
        let seg_len = u16::from_be_bytes([data[pos], data[pos + 1]]) as usize;
        if seg_len < 2 || pos + seg_len > data.len() {
            break;
        }
        let payload = &data[pos + 2..pos + seg_len];
        let is_sof = matches!(
            marker,
            0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf
        );
        if is_sof && payload.len() >= 5 {
            let height = u16::from_be_bytes([payload[1], payload[2]]) as u32;
            let width = u16::from_be_bytes([payload[3], payload[4]]) as u32;
            dims = Some((width, height));
            break;
        }
        if marker == 0xe1 && payload.len() > 6 && payload.starts_with(b"Exif\0\0") {
            orientation = parse_tiff_orientation(&payload[6..]);
        }
        pos += seg_len;
    }

    let (width, height) = dims.ok_or_else(|| Error::decode("JPEG SOF marker not found"))?;
    let mut parsed = Parsed::new(width, height);
    parsed.has_alpha = Some(false);
    parsed.orientation = orientation;
    Ok(parsed.into_header(Format::Jpeg))
}

fn skip_sub_blocks(data: &[u8], mut pos: usize) -> Option<usize> {
    loop {
        if pos >= data.len() {
            return None;
        }
        let len = data[pos] as usize;
        pos += 1;
        if len == 0 {
            return Some(pos);
        }
        pos = pos.checked_add(len)?;
        if pos > data.len() {
            return None;
        }
    }
}

fn parse_gif(data: &[u8], complete: bool) -> Result<Header, Error> {
    if data.len() < 13 {
        return Err(Error::decode("GIF header is too short"));
    }
    let width = u16::from_le_bytes([data[6], data[7]]) as u32;
    let height = u16::from_le_bytes([data[8], data[9]]) as u32;
    let packed = data[10];
    let mut pos = 13usize;
    if packed & 0x80 != 0 {
        let table = 3 * (1usize << ((packed & 0x07) + 1));
        pos = pos.saturating_add(table);
    }
    let mut frames = 0u32;
    let mut has_alpha = false;
    let mut walked = false;

    while pos < data.len() {
        match data[pos] {
            0x21 => {
                // Extension introducer
                if pos + 2 > data.len() {
                    break;
                }
                let label = data[pos + 1];
                pos += 2;
                if label == 0xf9
                    && pos + 5 <= data.len()
                    && data[pos] == 4
                    && (data[pos + 1] & 0x01) != 0
                {
                    has_alpha = true;
                }
                match skip_sub_blocks(data, pos) {
                    Some(next) => pos = next,
                    None => break,
                }
            }
            0x2c => {
                // Image descriptor
                if pos + 10 > data.len() {
                    break;
                }
                frames += 1;
                let local_packed = data[pos + 9];
                pos += 10;
                if local_packed & 0x80 != 0 {
                    let table = 3 * (1usize << ((local_packed & 0x07) + 1));
                    pos = pos.saturating_add(table);
                }
                if pos >= data.len() {
                    break;
                }
                pos += 1; // LZW minimum code size
                match skip_sub_blocks(data, pos) {
                    Some(next) => pos = next,
                    None => break,
                }
            }
            0x3b => {
                walked = true;
                break;
            }
            _ => break,
        }
    }

    let mut parsed = Parsed::new(width, height);
    parsed.has_alpha = Some(has_alpha);
    if complete && walked {
        parsed.frames = Some(frames.max(1));
        parsed.animated = Some(frames > 1);
    } else {
        parsed.frames = None;
        parsed.animated = None;
    }
    Ok(parsed.into_header(Format::Gif))
}

fn parse_webp(data: &[u8], complete: bool) -> Result<Header, Error> {
    if data.len() < 16 {
        return Err(Error::decode("WebP header is too short"));
    }
    let mut pos = 12usize;
    let mut parsed: Option<Parsed> = None;
    let mut animation_flag = false;
    let mut alpha_flag = false;
    let mut frame_count = None;
    let mut truncated = false;

    while pos + 8 <= data.len() {
        let fourcc = &data[pos..pos + 4];
        let size = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let start = pos + 8;
        let end = match start.checked_add(size) {
            Some(v) if v <= data.len() => v,
            _ => {
                truncated = true;
                break;
            }
        };
        let chunk = &data[start..end];
        match fourcc {
            b"VP8 " => {
                if chunk.len() >= 10 {
                    let mut p = Parsed::new(
                        u16::from_le_bytes([chunk[6], chunk[7]]) as u32 & 0x3fff,
                        u16::from_le_bytes([chunk[8], chunk[9]]) as u32 & 0x3fff,
                    );
                    p.has_alpha = Some(false);
                    parsed = Some(p);
                }
            }
            b"VP8L" => {
                if chunk.len() >= 5 {
                    let bits = u32::from_le_bytes([chunk[1], chunk[2], chunk[3], chunk[4]]);
                    let mut p = Parsed::new((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1);
                    p.has_alpha = Some(((bits >> 28) & 1) != 0);
                    parsed = Some(p);
                }
            }
            b"VP8X" => {
                if chunk.len() >= 10 {
                    let flags = chunk[0];
                    alpha_flag = (flags & 0x10) != 0;
                    animation_flag = (flags & 0x02) != 0;
                    let width = 1
                        + (chunk[4] as u32)
                        + ((chunk[5] as u32) << 8)
                        + ((chunk[6] as u32) << 16);
                    let height = 1
                        + (chunk[7] as u32)
                        + ((chunk[8] as u32) << 8)
                        + ((chunk[9] as u32) << 16);
                    let mut p = Parsed::new(width, height);
                    p.has_alpha = Some(alpha_flag);
                    parsed = Some(p);
                }
            }
            b"ANMF" => {
                frame_count = frame_count.map(|n| n + 1).or(Some(1));
            }
            b"EXIF" => {
                if let Some(p) = &mut parsed
                    && let Some(o) = parse_tiff_orientation(chunk)
                {
                    p.orientation = Some(o);
                }
            }
            _ => {}
        }
        pos = end + (size & 1); // chunks are padded to even byte offsets
    }

    let mut parsed = parsed.ok_or_else(|| Error::decode("WebP VP8/VP8L/VP8X chunk not found"))?;
    if animation_flag || frame_count.is_some() {
        let count = frame_count.unwrap_or(1);
        if complete && !truncated {
            parsed.frames = Some(count.max(1));
            parsed.animated = Some(animation_flag || count > 1);
        } else {
            parsed.frames = frame_count;
            parsed.animated = Some(animation_flag);
        }
    } else {
        parsed.has_alpha = Some(alpha_flag || parsed.has_alpha.unwrap_or(false));
    }
    Ok(parsed.into_header(Format::Webp))
}

fn parse_bmp(data: &[u8]) -> Result<Header, Error> {
    if data.len() < 26 {
        return Err(Error::decode("BMP header is too short"));
    }
    let (width, height, bpp, compression) = if data.len() >= 54 {
        let dib_size = u32::from_le_bytes(data[14..18].try_into().unwrap());
        if dib_size == 12 {
            (
                u16::from_le_bytes([data[18], data[19]]) as u32,
                u16::from_le_bytes([data[20], data[21]]) as u32,
                u16::from_le_bytes([data[24], data[25]]),
                0u32,
            )
        } else {
            let w = i32::from_le_bytes(data[18..22].try_into().unwrap()).unsigned_abs();
            let h = i32::from_le_bytes(data[22..26].try_into().unwrap()).unsigned_abs();
            let bpp = u16::from_le_bytes([data[28], data[29]]);
            let compression = u32::from_le_bytes(data[30..34].try_into().unwrap());
            (w, h, bpp, compression)
        }
    } else {
        (
            u16::from_le_bytes([data[18], data[19]]) as u32,
            u16::from_le_bytes([data[20], data[21]]) as u32,
            u16::from_le_bytes([data[24], data[25]]),
            0u32,
        )
    };
    let alpha = bpp == 32 || (bpp == 16 && compression == 3);
    let mut parsed = Parsed::new(width, height);
    parsed.has_alpha = Some(alpha);
    Ok(parsed.into_header(Format::Bmp))
}

fn parse_tiff(data: &[u8]) -> Result<Header, Error> {
    if data.len() < 8 {
        return Err(Error::decode("TIFF header is too short"));
    }
    let le = match &data[0..2] {
        b"II" => true,
        b"MM" => false,
        _ => return Err(Error::decode("invalid TIFF byte order")),
    };
    let get_u16 = |b: &[u8]| -> Option<u16> {
        let arr: [u8; 2] = b.try_into().ok()?;
        Some(if le {
            u16::from_le_bytes(arr)
        } else {
            u16::from_be_bytes(arr)
        })
    };
    let get_u32 = |b: &[u8]| -> Option<u32> {
        let arr: [u8; 4] = b.try_into().ok()?;
        Some(if le {
            u32::from_le_bytes(arr)
        } else {
            u32::from_be_bytes(arr)
        })
    };
    if get_u16(&data[2..4]) != Some(42) {
        return Err(Error::decode("invalid TIFF magic"));
    }
    let ifd = get_u32(&data[4..8]).unwrap_or(8) as usize;
    if ifd + 2 > data.len() {
        return Err(Error::decode("TIFF IFD out of bounds"));
    }
    let entries = get_u16(&data[ifd..ifd + 2]).unwrap_or(0) as usize;
    let mut width = None;
    let mut height = None;
    let mut orientation = None;
    let mut extra_alpha = false;

    for i in 0..entries {
        let start = ifd + 2 + i * 12;
        if start + 12 > data.len() {
            break;
        }
        let entry = &data[start..start + 12];
        let tag = get_u16(&entry[0..2]).unwrap_or(0);
        let field_type = get_u16(&entry[2..4]).unwrap_or(0);
        let value = match field_type {
            3 => get_u16(&entry[8..10]).map(u32::from),
            4 => get_u32(&entry[8..12]),
            _ => None,
        };
        match tag {
            256 => width = value,
            257 => height = value,
            274 => orientation = value.map(|v| v as u16),
            338 if value.is_some_and(|v| matches!(v, 1 | 2)) => {
                extra_alpha = true;
            }
            _ => {}
        }
    }

    let width = width.ok_or_else(|| Error::decode("TIFF missing ImageWidth tag"))?;
    let height = height.ok_or_else(|| Error::decode("TIFF missing ImageLength tag"))?;
    let mut parsed = Parsed::new(width, height);
    parsed.orientation = orientation.filter(|&v| (1..=8).contains(&v));
    parsed.has_alpha = if extra_alpha { Some(true) } else { None };
    Ok(parsed.into_header(Format::Tiff))
}

fn parse_tiff_orientation(tiff: &[u8]) -> Option<u16> {
    if tiff.len() < 8 {
        return None;
    }
    let le = match &tiff[0..2] {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_at = |b: &[u8]| -> Option<u16> {
        let arr: [u8; 2] = b.try_into().ok()?;
        Some(if le {
            u16::from_le_bytes(arr)
        } else {
            u16::from_be_bytes(arr)
        })
    };
    let u32_at = |b: &[u8]| -> Option<u32> {
        let arr: [u8; 4] = b.try_into().ok()?;
        Some(if le {
            u32::from_le_bytes(arr)
        } else {
            u32::from_be_bytes(arr)
        })
    };
    if u16_at(&tiff[2..4]) != Some(42) {
        return None;
    }
    let ifd = u32_at(&tiff[4..8])? as usize;
    let entries = u16_at(tiff.get(ifd..ifd + 2)?)? as usize;
    for i in 0..entries {
        let start = ifd + 2 + i * 12;
        let entry = tiff.get(start..start + 12)?;
        if u16_at(&entry[0..2])? == 274 {
            return u16_at(&entry[8..10]).filter(|&v| (1..=8).contains(&v));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::codecs::png::PngEncoder;
    use image::{ExtendedColorType, ImageEncoder, RgbaImage};

    fn png_bytes(w: u32, h: u32) -> Vec<u8> {
        let mut out = Vec::new();
        let img = RgbaImage::new(w, h);
        let enc = PngEncoder::new(&mut out);
        enc.write_image(img.as_raw(), w, h, ExtendedColorType::Rgba8)
            .unwrap();
        out
    }

    #[test]
    fn sniffs_png_from_magic() {
        let bytes = png_bytes(17, 9);
        let tmp = std::env::temp_dir().join("termview_test_header.png");
        std::fs::write(&tmp, &bytes).unwrap();
        let limits = Limits::new(1024 * 1024, 100_000);
        let (header, len) = parse_header(&tmp, &limits).unwrap();
        std::fs::remove_file(&tmp).ok();
        assert_eq!(len, bytes.len() as u64);
        assert_eq!(header.format, Format::Png);
        assert_eq!((header.width, header.height), (17, 9));
        assert_eq!(header.has_alpha, Some(true));
        assert_eq!(header.animated, Some(false));
    }

    #[test]
    fn rejects_unknown_magic() {
        assert_eq!(Format::from_magic(b"not an image"), None);
        assert_eq!(Format::from_magic(b"\x89PNG\r\n\x1a\n"), Some(Format::Png));
    }

    #[test]
    fn rejects_dimensions_over_pixel_limit() {
        let bytes = png_bytes(100, 100);
        let tmp = std::env::temp_dir().join("termview_test_limit.png");
        std::fs::write(&tmp, &bytes).unwrap();
        let err = parse_header(&tmp, &Limits::new(1024 * 1024, 1000)).unwrap_err();
        std::fs::remove_file(&tmp).ok();
        assert_eq!(err.exit_code(), 7);
    }

    #[test]
    fn parses_gif_frames_and_transparency() {
        // 1x1 GIF89a with global color table (2 colors), one GCE with transparency,
        // two image descriptors, and trailer.
        let data: &[u8] = &[
            b'G', b'I', b'F', b'8', b'9', b'a', 1, 0, 1, 0, 0x80, 0, 0, 0, 0, 0, 0xff, 0xff, 0xff,
            0x21, 0xf9, 0x04, 0x01, 0x00, 0x00, 0x00, 0x00, 0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0x02,
            0x02, 0x44, 0x01, 0, 0x21, 0xf9, 0x04, 0x01, 0x00, 0x00, 0x00, 0x00, 0x2c, 0, 0, 0, 0,
            1, 0, 1, 0, 0, 0x02, 0x02, 0x44, 0x01, 0, 0x3b,
        ];
        let tmp = std::env::temp_dir().join("termview_test_anim.gif");
        std::fs::write(&tmp, data).unwrap();
        let (header, _) = parse_header(&tmp, &Limits::new(1024, 1000)).unwrap();
        std::fs::remove_file(&tmp).ok();
        assert_eq!(header.format, Format::Gif);
        assert_eq!((header.width, header.height), (1, 1));
        assert_eq!(header.animated, Some(true));
        assert_eq!(header.frames, Some(2));
        assert_eq!(header.has_alpha, Some(true));
    }

    #[test]
    fn parses_webp_vp8l_dimensions_and_alpha() {
        // Minimal VP8L header inside RIFF/WEBP with width=2, height=3, alpha=1.
        let bits: u32 = (2 - 1) | ((3 - 1) << 14) | (1 << 28);
        let mut data = Vec::new();
        data.extend_from_slice(b"RIFF");
        data.extend_from_slice(&(16u32).to_le_bytes());
        data.extend_from_slice(b"WEBP");
        data.extend_from_slice(b"VP8L");
        data.extend_from_slice(&8u32.to_le_bytes());
        data.push(0x2f);
        data.extend_from_slice(&bits.to_le_bytes());
        data.resize(28, 0);
        let tmp = std::env::temp_dir().join("termview_test.webp");
        std::fs::write(&tmp, &data).unwrap();
        let (header, _) = parse_header(&tmp, &Limits::new(1024, 1000)).unwrap();
        std::fs::remove_file(&tmp).ok();
        assert_eq!(header.format, Format::Webp);
        assert_eq!((header.width, header.height), (2, 3));
        assert_eq!(header.has_alpha, Some(true));
    }

    #[test]
    fn parses_bmp_dimensions() {
        let mut data = vec![0u8; 54];
        data[0..2].copy_from_slice(b"BM");
        data[14..18].copy_from_slice(&40u32.to_le_bytes());
        data[18..22].copy_from_slice(&12u32.to_le_bytes());
        data[22..26].copy_from_slice(&7u32.to_le_bytes());
        data[28..30].copy_from_slice(&32u16.to_le_bytes());
        let tmp = std::env::temp_dir().join("termview_test.bmp");
        std::fs::write(&tmp, &data).unwrap();
        let (header, _) = parse_header(&tmp, &Limits::new(1024, 1000)).unwrap();
        std::fs::remove_file(&tmp).ok();
        assert_eq!(header.format, Format::Bmp);
        assert_eq!((header.width, header.height), (12, 7));
        assert_eq!(header.has_alpha, Some(true));
    }

    #[test]
    fn parses_tiff_with_orientation() {
        // Little-endian TIFF with 2 IFD entries: width=5, height=6, orientation=6.
        let mut data = vec![0u8; 8 + 2 + 3 * 12 + 4];
        data[0..2].copy_from_slice(b"II");
        data[2..4].copy_from_slice(&42u16.to_le_bytes());
        data[4..8].copy_from_slice(&8u32.to_le_bytes());
        data[8..10].copy_from_slice(&3u16.to_le_bytes());
        let entries: [(u16, u16, u32, u32); 3] = [(256, 4, 1, 5), (257, 4, 1, 6), (274, 3, 1, 6)];
        for (i, (tag, ty, count, value)) in entries.iter().enumerate() {
            let off = 10 + i * 12;
            data[off..off + 2].copy_from_slice(&tag.to_le_bytes());
            data[off + 2..off + 4].copy_from_slice(&ty.to_le_bytes());
            data[off + 4..off + 8].copy_from_slice(&count.to_le_bytes());
            data[off + 8..off + 12].copy_from_slice(&value.to_le_bytes());
        }
        let tmp = std::env::temp_dir().join("termview_test.tiff");
        std::fs::write(&tmp, &data).unwrap();
        let (header, _) = parse_header(&tmp, &Limits::new(1024, 1000)).unwrap();
        std::fs::remove_file(&tmp).ok();
        assert_eq!(header.format, Format::Tiff);
        assert_eq!((header.width, header.height), (5, 6));
        assert_eq!(header.orientation, Some(6));
    }

    #[test]
    fn parses_jpeg_sof_dimensions() {
        // Minimal JPEG with SOI + SOF0 + EOI.
        let data: &[u8] = &[
            0xff, 0xd8, 0xff, 0xc0, 0x00, 0x0b, 0x08, 0x00, 0x20, 0x00, 0x30, 0x03, 1, 0x11, 0, 2,
            0x11, 0, 3, 0x11, 0, 0xff, 0xd9,
        ];
        let tmp = std::env::temp_dir().join("termview_test.jpg");
        std::fs::write(&tmp, data).unwrap();
        let (header, _) = parse_header(&tmp, &Limits::new(1024, 100_000)).unwrap();
        std::fs::remove_file(&tmp).ok();
        assert_eq!(header.format, Format::Jpeg);
        assert_eq!((header.width, header.height), (48, 32));
    }

    #[test]
    fn exif_orientation_from_tiff_header() {
        let mut data = vec![0u8; 8 + 2 + 12];
        data[0..2].copy_from_slice(b"MM");
        data[2..4].copy_from_slice(&42u16.to_be_bytes());
        data[4..8].copy_from_slice(&8u32.to_be_bytes());
        data[8..10].copy_from_slice(&1u16.to_be_bytes());
        data[10..12].copy_from_slice(&274u16.to_be_bytes());
        data[12..14].copy_from_slice(&3u16.to_be_bytes());
        data[14..18].copy_from_slice(&1u32.to_be_bytes());
        data[18..20].copy_from_slice(&8u16.to_be_bytes());
        assert_eq!(parse_tiff_orientation(&data), Some(8));
    }

    #[test]
    fn png_trns_marks_alpha() {
        let mut bytes = png_bytes(2, 2);
        // Insert a tRNS chunk before IDAT with length 2, type "tRNS", data 0,0, CRC 0.
        let idat = bytes.windows(4).position(|w| w == b"IDAT").unwrap() - 4;
        let trns: &[u8] = &[0, 0, 0, 2, b't', b'R', b'N', b'S', 0, 0, 0, 0, 0, 0];
        bytes.splice(idat..idat, trns.iter().copied());
        let tmp = std::env::temp_dir().join("termview_test_trns.png");
        std::fs::write(&tmp, &bytes).unwrap();
        let (header, _) = parse_header(&tmp, &Limits::new(1024, 100)).unwrap();
        std::fs::remove_file(&tmp).ok();
        assert_eq!(header.has_alpha, Some(true));
    }
}
