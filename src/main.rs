mod cli;
mod commands;
mod detect;
mod error;
mod hooks;
mod image;
mod output;
mod platform;
mod render;

use clap::Parser;
use cli::{Cli, Command};
use detect::{DetectOptions, detect_process};
use error::Error;
use output::json::Report;
use output::sanitize::sanitize_text;

fn main() {
    let cli = Cli::parse();
    let code = match dispatch(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("termview: {}", sanitize_text(&err.to_string()));
            err.exit_code()
        }
    };
    std::process::exit(code);
}

fn dispatch(cli: Cli) -> Result<i32, Error> {
    let json_mode = cli.global.json;
    match dispatch_inner(cli, json_mode) {
        Ok(code) => Ok(code),
        Err(err) => {
            if json_mode {
                println!("{}", serde_json::to_string(&Report::from_error(&err))?);
            }
            Err(err)
        }
    }
}

fn dispatch_inner(cli: Cli, json_mode: bool) -> Result<i32, Error> {
    cli.global.validate()?;
    let mut options = DetectOptions::from(&cli.global);
    // For image commands, --json is a shorthand for metadata-only output.
    // For detect/doctor it is only the report format.
    if json_mode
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
            if json_mode {
                println!("{}", serde_json::to_string(&report.to_json_report())?);
            } else {
                print!("{}", report.render_human("termview detect"));
            }
            Ok(0)
        }
        Command::Doctor => {
            let report = detect_process(&options)?;
            if json_mode {
                println!("{}", serde_json::to_string(&report.to_json_report())?);
            } else {
                print!("{}", report.render_human("termview doctor"));
                print_extra_doctor_checks(&report);
            }
            Ok(0)
        }
        Command::Metadata { ref paths } => commands::metadata_command(paths, &cli),
        Command::IsImage { ref path } => {
            commands::is_image_command(path, &cli)?;
            Ok(0)
        }
        Command::View { ref paths } => commands::view_command(paths, &cli, false),
        Command::Preview { ref path } => {
            commands::view_command(std::slice::from_ref(path), &cli, true)
        }
        Command::Render { to, ref path } => commands::render_command(to, path, &cli),
        Command::InstallHooks {
            shell,
            dry_run,
            force,
        } => {
            let paths = hooks::HookPaths::resolve();
            let message = hooks::install(shell, dry_run, force, &paths)?;
            println!("{message}");
            Ok(0)
        }
        Command::UninstallHooks { shell, dry_run } => {
            let paths = hooks::HookPaths::resolve();
            let message = hooks::uninstall(shell, dry_run, &paths)?;
            println!("{message}");
            Ok(0)
        }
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
