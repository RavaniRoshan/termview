use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::cli::{Cli, parse_cell_pixels, parse_hex_color};
use crate::detect::{DetectOptions, detect_process};
use crate::error::Error;
use crate::image::{Format, Limits, load_rgba, parse_header};
use crate::output::json::{ImageInfo, RenderInfo, Report, SourceInfo, TerminalInfo, TimingInfo};
use crate::output::sanitize::sanitize_text;
use crate::platform::terminal_size;
use crate::render::color::ColorMode;
use crate::render::geometry::Geometry;
use crate::render::{RenderOptions, render_limited, select_backend};

pub fn metadata_command(paths: &[PathBuf], cli: &Cli) -> Result<i32, Error> {
    if paths.is_empty() {
        return Err(Error::usage("metadata requires at least one path"));
    }
    let mut options = DetectOptions::from(&cli.global);
    options.metadata = true;
    let detect_started = Instant::now();
    let capability = detect_process(&options)?;
    let detect_ms = detect_started.elapsed().as_millis() as u64;
    let terminal = capability.to_json_report().terminal;

    let limits = Limits::new(cli.global.max_bytes, cli.global.max_pixels);
    let mut reports = Vec::with_capacity(paths.len());
    let mut first_error: Option<Error> = None;

    for path in paths {
        let (report, error) =
            build_metadata_report(path, &limits, &terminal, detect_ms, cli.global.timing);
        if first_error.is_none() {
            first_error = error;
        }
        reports.push(report);
    }

    if paths.len() == 1 {
        println!("{}", serde_json::to_string(&reports[0])?);
    } else {
        let mut values = Vec::with_capacity(reports.len());
        for report in &reports {
            values.push(serde_json::to_value(report)?);
        }
        println!("{}", serde_json::to_string(&values)?);
    }

    Ok(first_error.map(|err| err.exit_code()).unwrap_or(0))
}

fn build_metadata_report(
    path: &Path,
    limits: &Limits,
    terminal: &TerminalInfo,
    detect_ms: u64,
    include_timing: bool,
) -> (Report, Option<Error>) {
    let parse_started = Instant::now();
    let (mut report, error) = match parse_header(path, limits) {
        Ok((header, bytes)) => {
            let mut report = Report::base(
                terminal.clone(),
                RenderInfo {
                    mode: "metadata_only".to_string(),
                    protocol: "none".to_string(),
                    width_cells: None,
                    height_cells: None,
                    bytes_written: 0,
                },
            );
            report.source = Some(SourceInfo {
                path: sanitize_text(&path.display().to_string()),
                format: header.format.as_str().to_string(),
                bytes,
            });
            report.image = Some(ImageInfo {
                width: header.width,
                height: header.height,
                animated: header.animated,
                frames: header.frames,
                has_alpha: header.has_alpha,
                orientation: header.orientation,
            });
            if let Some(ext_format) = Format::from_extension(path)
                && ext_format != header.format
            {
                report.warnings.push(format!(
                    "file extension suggests {}, but magic bytes are {}; using {}",
                    ext_format.as_str(),
                    header.format.as_str(),
                    header.format.as_str()
                ));
            }
            (report, None)
        }
        Err(err) => {
            let mut report = Report::from_error(&err);
            report.terminal = terminal.clone();
            report.error = Some(crate::output::json::ErrorInfo {
                code: err.code.to_string(),
                message: sanitize_text(&err.message),
                detail: err.detail.as_deref().map(sanitize_text),
            });
            report.source = Some(SourceInfo {
                path: sanitize_text(&path.display().to_string()),
                format: "unknown".to_string(),
                bytes: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
            });
            (report, Some(err))
        }
    };
    if include_timing {
        report.timing_ms = Some(TimingInfo {
            detect: detect_ms,
            decode: 0,
            encode: 0,
            total: detect_ms + parse_started.elapsed().as_millis() as u64,
        });
    }
    (report, error)
}

pub fn is_image_command(path: &Path, cli: &Cli) -> Result<(), Error> {
    let limits = Limits::new(cli.global.max_bytes, cli.global.max_pixels);
    parse_header(path, &limits).map(|_| ())
}

pub fn view_command(paths: &[PathBuf], cli: &Cli, preview: bool) -> Result<i32, Error> {
    if paths.is_empty() {
        return Err(Error::usage("view requires at least one path"));
    }
    let options = DetectOptions::from(&cli.global);
    let capability = detect_process(&options)?;

    if !capability.graphics_allowed {
        // On a TTY, keep metadata human-readable unless --json was requested.
        if cli.global.json || !std::io::stdout().is_terminal() {
            return metadata_command(paths, cli);
        }
        return human_summary(paths, cli);
    }

    if !cli.global.quiet {
        for warning in &capability.warnings {
            eprintln!("termview: warning: {}", sanitize_text(warning));
        }
    }

    let cell_pixels = match &cli.global.cell_pixels {
        Some(spec) => Some(parse_cell_pixels(spec)?),
        None => None,
    };
    let geometry = Geometry::new(
        terminal_size(),
        cell_pixels,
        cli.global.width,
        cli.global.height,
        cli.global.fit,
        preview,
    );
    let ansi_enabled = match cli.global.ansi {
        crate::cli::AnsiMode::Always => true,
        crate::cli::AnsiMode::Never => false,
        crate::cli::AnsiMode::Auto => {
            std::env::var_os("NO_COLOR").is_none() && std::io::stdout().is_terminal()
        }
    };
    let color_mode =
        ColorMode::from_options(ansi_enabled, cli.global.colors, capability.color_depth)?;
    let render_options = RenderOptions {
        geometry,
        color_mode,
        background: parse_hex_color(&cli.global.background)?,
        max_output_bytes: cli.global.max_output_bytes,
    };
    let backend = select_backend(capability.protocol)?;
    let limits = Limits::new(cli.global.max_bytes, cli.global.max_pixels);

    let mut sidecar_reports = Vec::new();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for (index, path) in paths.iter().enumerate() {
        if index > 0 {
            writeln!(out).map_err(Error::from_io)?;
        }
        let image = load_rgba(path, &limits)?;
        let report = render_limited(backend.as_ref(), &image, &render_options, &mut out)?;
        if cli.global.verbose {
            eprintln!(
                "termview: {}: {} -> {}x{} cells ({} bytes)",
                sanitize_text(&path.display().to_string()),
                report.protocol,
                report.width_cells.unwrap_or(0),
                report.height_cells.unwrap_or(0),
                report.bytes_written
            );
        }
        if cli.global.metadata_out.is_some() {
            let terminal = capability.to_json_report().terminal;
            let (meta, _) = build_metadata_report(path, &limits, &terminal, 0, false);
            sidecar_reports.push(meta);
        }
    }
    out.flush().map_err(Error::from_io)?;

    if let Some(metadata_out) = &cli.global.metadata_out {
        let payload = if sidecar_reports.len() == 1 {
            serde_json::to_string(&sidecar_reports[0])?
        } else {
            serde_json::to_string(&sidecar_reports)?
        };
        std::fs::write(metadata_out, payload)?;
    }
    Ok(0)
}

fn human_summary(paths: &[PathBuf], cli: &Cli) -> Result<i32, Error> {
    let limits = Limits::new(cli.global.max_bytes, cli.global.max_pixels);
    let mut first_error = None;
    for path in paths {
        match parse_header(path, &limits) {
            Ok((header, bytes)) => {
                println!(
                    "{}: {}x{} {} ({} bytes, graphics disabled)",
                    path.display(),
                    header.width,
                    header.height,
                    header.format.as_str(),
                    bytes
                );
            }
            Err(err) => {
                eprintln!("termview: {}", sanitize_text(&err.to_string()));
                if first_error.is_none() {
                    first_error = Some(err.exit_code());
                }
            }
        }
    }
    Ok(first_error.unwrap_or(0))
}
