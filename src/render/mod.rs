pub mod color;
pub mod geometry;
pub mod halfblock;
pub mod kitty;

use std::io::Write;

use crate::detect::Protocol;
use crate::error::Error;
use crate::image::RenderImage;
use crate::output::limited::LimitedWriter;
use color::ColorMode;
use geometry::Geometry;
use halfblock::HalfblockBackend;
use kitty::KittyBackend;

#[derive(Debug, Clone)]
pub struct RenderOptions {
    pub geometry: Geometry,
    pub color_mode: ColorMode,
    pub background: [u8; 3],
    pub max_output_bytes: usize,
    pub agent_limited: bool,
    pub agent_max_bytes: usize,
}

#[derive(Debug, Clone)]
pub struct RenderReport {
    pub protocol: &'static str,
    pub bytes_written: usize,
    pub width_cells: Option<u32>,
    pub height_cells: Option<u32>,
    pub warnings: Vec<String>,
    pub png_data: Option<Vec<u8>>,
}

pub trait RenderBackend {
    fn name(&self) -> &'static str;

    fn render(
        &self,
        image: &RenderImage,
        options: &RenderOptions,
        out: &mut dyn Write,
    ) -> Result<RenderReport, Error>;
}

pub fn select_backend(protocol: Protocol) -> Result<Box<dyn RenderBackend>, Error> {
    match protocol {
        Protocol::Halfblock => Ok(Box::new(HalfblockBackend)),
        Protocol::Kitty => Ok(Box::new(KittyBackend)),
        Protocol::None => Err(Error::protocol_unavailable("no graphics protocol selected")),
    }
}

/// Render into a sink with a hard output byte cap.
pub fn render_limited<W: Write>(
    backend: &dyn RenderBackend,
    image: &RenderImage,
    options: &RenderOptions,
    sink: W,
) -> Result<RenderReport, Error> {
    let mut limited = LimitedWriter::new(sink, options.max_output_bytes);
    let mut report = backend.render(image, options, &mut limited)?;
    limited.flush().map_err(Error::from_io)?;
    report.bytes_written = limited.written();
    Ok(report)
}
