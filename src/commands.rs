use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::cli::Cli;
use crate::detect::{DetectOptions, detect_process};
use crate::error::Error;
use crate::image::{Format, Limits, parse_header};
use crate::output::json::{ImageInfo, RenderInfo, Report, SourceInfo, TerminalInfo, TimingInfo};
use crate::output::sanitize::sanitize_text;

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
