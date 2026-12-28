use crate::error::Error;

#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_bytes: usize,
    pub max_pixels: u64,
}

impl Limits {
    pub fn new(max_bytes: usize, max_pixels: u64) -> Self {
        Self {
            max_bytes,
            max_pixels,
        }
    }

    pub fn check_file_size(&self, bytes: u64) -> Result<(), Error> {
        if bytes > self.max_bytes as u64 {
            return Err(Error::limit(format!(
                "input file is {bytes} bytes, exceeding --max-bytes ({})",
                self.max_bytes
            )));
        }
        Ok(())
    }

    pub fn check_dimensions(&self, width: u32, height: u32) -> Result<(), Error> {
        let pixels = u64::from(width) * u64::from(height);
        if pixels > self.max_pixels {
            return Err(Error::limit(format!(
                "image is {width}x{height} ({pixels} pixels), exceeding --max-pixels ({})",
                self.max_pixels
            )));
        }
        Ok(())
    }

    pub fn max_alloc_bytes(&self) -> u64 {
        self.max_pixels
            .saturating_mul(4)
            .saturating_add(1024 * 1024)
    }
}
