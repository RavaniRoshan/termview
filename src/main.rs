// Cycle 0 defines the full CLI/error surface ahead of the slices that consume it.
#![allow(dead_code)]

mod cli;
mod error;
mod output;

use clap::Parser;
use cli::{Cli, Command};
use error::{EXIT_INTERNAL, Error};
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
    cli.global.validate()?;
    let _ = cli.global.no_cache;
    match cli.command {
        Command::Detect | Command::Doctor => Err(Error::internal(
            "capability detection lands in cycle 1 (not built in this slice)",
        )),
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

// Keep exit code constant referenced for tests and future diagnostics.
const _: i32 = EXIT_INTERNAL;
