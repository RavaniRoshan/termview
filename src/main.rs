// Cycle 0 defines the full CLI/error surface ahead of the slices that consume it.
#![allow(dead_code)]

mod cli;
mod detect;
mod error;
mod output;

use clap::Parser;
use cli::{Cli, Command};
use detect::{DetectOptions, detect_process};
use error::Error;
use output::json::Report;
use output::sanitize::sanitize_text;

fn main() {
    let cli = Cli::parse();
    let code = match run(cli) {
        Ok(()) => 0,
        Err(err) => {
            let text = sanitize_text(&err.to_string());
            eprintln!("termview: {text}");
            err.exit_code()
        }
    };
    std::process::exit(code);
}

fn run(cli: Cli) -> Result<(), Error> {
    let json_mode = cli.global.json;
    let result = dispatch(cli);
    if json_mode && let Err(err) = &result {
        let report = Report::from_error(err);
        println!("{}", serde_json::to_string(&report)?);
    }
    result
}

fn dispatch(cli: Cli) -> Result<(), Error> {
    cli.global.validate()?;
    let mut options = DetectOptions::from(&cli.global);
    // For image commands, --json is a shorthand for metadata-only output.
    // For detect/doctor it is only the report format.
    if cli.global.json
        && matches!(
            cli.command,
            Command::View { .. } | Command::Preview { .. } | Command::Metadata { .. }
        )
    {
        options.metadata = true;
    }
    match cli.command {
        Command::Detect => {
            let report = detect_process(&options)?;
            if cli.global.json {
                println!("{}", serde_json::to_string(&report.to_json_report())?);
            } else {
                print!("{}", report.render_human("termview detect"));
            }
            Ok(())
        }
        Command::Doctor => {
            let report = detect_process(&options)?;
            if cli.global.json {
                println!("{}", serde_json::to_string(&report.to_json_report())?);
            } else {
                print!("{}", report.render_human("termview doctor"));
                print_extra_doctor_checks(&report);
            }
            Ok(())
        }
        Command::Metadata { .. } | Command::IsImage { .. } => Err(Error::internal(
            "image metadata lands in cycle 2 (not built in this slice)",
        )),
        Command::View { .. } | Command::Preview { .. } => Err(Error::internal(
            "character rendering lands in cycle 3 (not built in this slice)",
        )),
        Command::Render { .. } => Err(Error::internal(
            "protocol artifact rendering lands in cycle 4 (not built in this slice)",
        )),
        Command::InstallHooks { .. } | Command::UninstallHooks { .. } => Err(Error::internal(
            "shell hooks land in cycle 5 (not built in this slice)",
        )),
    }
}

fn print_extra_doctor_checks(report: &detect::CapabilityReport) {
    let mut extras = Vec::new();
    if std::env::var_os("NO_COLOR").is_some() {
        extras.push("NO_COLOR is set: ANSI colors will be disabled in character fallback.");
    }
    if report.is_wsl {
        extras.push(
            "WSL detected: WT_SESSION is passed through by Windows Terminal when applicable.",
        );
    }
    if report.is_tty && !report.graphics_allowed {
        extras.push(
            "Graphics are suppressed; use 'termview metadata image.png --json' for machine-readable details.",
        );
    }
    if !extras.is_empty() {
        println!("Additional checks:");
        for item in extras {
            println!("  - {item}");
        }
    }
}
