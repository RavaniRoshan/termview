use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

pub const DEFAULT_MAX_BYTES: usize = 64 * 1024 * 1024;
pub const DEFAULT_MAX_PIXELS: u64 = 80_000_000;
pub const DEFAULT_MAX_OUTPUT_BYTES: usize = 8 * 1024 * 1024;
pub const DEFAULT_MAX_AGENT_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Parser)]
#[command(
    name = "termview",
    version,
    about = "Terminal image viewer and agent preview tool",
    long_about = "Detect terminal graphics capabilities and render images inline, or emit structured JSON metadata."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,

    #[command(flatten)]
    pub global: GlobalArgs,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Render one or more images inline, or emit metadata.
    View { paths: Vec<PathBuf> },
    /// Render a single image sized for a TUI preview pane.
    Preview { path: PathBuf },
    /// Emit image metadata as JSON; never render graphics.
    Metadata { paths: Vec<PathBuf> },
    /// Explain terminal capability detection.
    Detect,
    /// Run diagnostics and print suggested fixes.
    Doctor,
    /// Emit raw protocol bytes to stdout for pipelines and artifacts.
    Render {
        #[arg(long)]
        to: ProtocolArg,
        path: PathBuf,
    },
    /// Exit 0 if the path looks like a supported image.
    IsImage { path: PathBuf },
    /// Install opt-in shell hooks.
    InstallHooks {
        #[arg(long)]
        shell: Option<HookShell>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        force: bool,
    },
    /// Remove shell hooks installed by termview.
    UninstallHooks {
        #[arg(long)]
        shell: Option<HookShell>,
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "lowercase")]
pub enum ProtocolArg {
    #[default]
    Auto,
    Kitty,
    Iterm2,
    Sixel,
    Halfblock,
    Braille,
    None,
}

impl ProtocolArg {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Kitty => "kitty",
            Self::Iterm2 => "iterm2",
            Self::Sixel => "sixel",
            Self::Halfblock => "halfblock",
            Self::Braille => "braille",
            Self::None => "none",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "lowercase")]
pub enum FitArg {
    Contain,
    Cover,
    Exact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "lowercase")]
pub enum ColorDepth {
    Auto,
    #[value(name = "16")]
    C16,
    #[value(name = "256")]
    C256,
    Truecolor,
}

impl ColorDepth {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::C16 => "16",
            Self::C256 => "256",
            Self::Truecolor => "truecolor",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "lowercase")]
pub enum AnsiMode {
    Auto,
    Always,
    Never,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "lowercase")]
pub enum AgentMode {
    #[default]
    Auto,
    Metadata,
    Kitty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
#[value(rename_all = "lowercase")]
pub enum HookShell {
    PowerShell,
    Wsl,
    Bash,
    Zsh,
    Fish,
}

#[derive(Debug, Clone, Parser)]
pub struct GlobalArgs {
    /// Graphics protocol override.
    #[arg(long, global = true, value_enum, default_value_t = ProtocolArg::Auto)]
    pub protocol: ProtocolArg,
    /// Target width in terminal cells.
    #[arg(long, global = true)]
    pub width: Option<u32>,
    /// Target height in terminal cells.
    #[arg(long, global = true)]
    pub height: Option<u32>,
    /// Aspect-ratio behavior.
    #[arg(long, global = true, value_enum, default_value_t = FitArg::Contain)]
    pub fit: FitArg,
    /// Palette depth for character-based renderers.
    #[arg(long, global = true, value_enum, default_value_t = ColorDepth::Auto)]
    pub colors: ColorDepth,
    /// ANSI color output control (honors NO_COLOR).
    #[arg(long, global = true, value_enum, default_value_t = AnsiMode::Auto)]
    pub ansi: AnsiMode,
    /// Override terminal cell size as WxH pixels.
    #[arg(long, global = true)]
    pub cell_pixels: Option<String>,
    /// Background color (RRGGBB) for alpha compositing in character fallback.
    #[arg(long, global = true, default_value = "000000")]
    pub background: String,
    /// Emit JSON metadata; implies metadata mode.
    #[arg(long, global = true)]
    pub json: bool,
    /// Force metadata-only output.
    #[arg(long, global = true)]
    pub metadata: bool,
    /// Agent output contract.
    #[arg(long, global = true, value_enum, default_value_t = AgentMode::Auto)]
    pub agent: AgentMode,
    /// Permit graphics in CI or non-TTY environments.
    #[arg(long, global = true)]
    pub force_graphics: bool,
    /// Force metadata output.
    #[arg(long, global = true)]
    pub no_graphics: bool,
    /// Opt-in ANSI capability probe (deferred to a later cycle).
    #[arg(long, global = true)]
    pub probe: bool,
    /// Maximum input file size in bytes.
    #[arg(long, global = true, default_value_t = DEFAULT_MAX_BYTES)]
    pub max_bytes: usize,
    /// Maximum decoded pixel count.
    #[arg(long, global = true, default_value_t = DEFAULT_MAX_PIXELS)]
    pub max_pixels: u64,
    /// Maximum encoded output size in bytes.
    #[arg(long, global = true, default_value_t = DEFAULT_MAX_OUTPUT_BYTES)]
    pub max_output_bytes: usize,
    /// Maximum agent graphics payload size in bytes.
    #[arg(long, global = true, default_value_t = DEFAULT_MAX_AGENT_BYTES)]
    pub max_agent_bytes: usize,
    /// Disable render cache (no-op; caching is deferred).
    #[arg(long, global = true)]
    pub no_cache: bool,
    /// Suppress warnings.
    #[arg(long, global = true)]
    pub quiet: bool,
    /// Verbose diagnostics on stderr.
    #[arg(long, global = true)]
    pub verbose: bool,
    /// Include timing measurements in JSON reports.
    #[arg(long, global = true)]
    pub timing: bool,
    /// Write JSON metadata to a sidecar file while emitting graphics.
    #[arg(long, global = true)]
    pub metadata_out: Option<PathBuf>,
    /// Write the resized PNG artifact to a file.
    #[arg(long, global = true)]
    pub emit_png: Option<PathBuf>,
}

impl GlobalArgs {
    /// Validate mutually exclusive flags with a deterministic precedence error.
    pub fn validate(&self) -> Result<(), crate::error::Error> {
        if self.no_graphics && self.force_graphics {
            return Err(crate::error::Error::usage(
                "--no-graphics and --force-graphics cannot be combined",
            ));
        }
        if self.no_graphics && self.protocol != ProtocolArg::Auto {
            return Err(crate::error::Error::usage(
                "--no-graphics cannot be combined with --protocol",
            ));
        }
        if self.json && self.metadata_out.is_some() {
            return Err(crate::error::Error::usage(
                "--metadata-out cannot be combined with --json",
            ));
        }
        if self.probe {
            return Err(crate::error::Error::usage(
                "--probe is not available in v0.1; detection uses environment signals only",
            ));
        }
        if let Some(spec) = &self.cell_pixels {
            parse_cell_pixels(spec)?;
        }
        parse_hex_color(&self.background)?;
        Ok(())
    }
}

pub fn parse_hex_color(spec: &str) -> Result<[u8; 3], crate::error::Error> {
    let hex = spec.strip_prefix('#').unwrap_or(spec);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(crate::error::Error::usage(
            "--background expects a 6-digit hex color, e.g. 1e1e2e",
        ));
    }
    Ok([
        u8::from_str_radix(&hex[0..2], 16).unwrap(),
        u8::from_str_radix(&hex[2..4], 16).unwrap(),
        u8::from_str_radix(&hex[4..6], 16).unwrap(),
    ])
}

pub fn parse_cell_pixels(spec: &str) -> Result<(u32, u32), crate::error::Error> {
    let (w, h) = spec.split_once(['x', 'X']).ok_or_else(|| {
        crate::error::Error::usage("--cell-pixels expects WIDTHxHEIGHT, e.g. 8x16")
    })?;
    let width: u32 = w
        .parse()
        .map_err(|_| crate::error::Error::usage("invalid --cell-pixels width"))?;
    let height: u32 = h
        .parse()
        .map_err(|_| crate::error::Error::usage("invalid --cell-pixels height"))?;
    if width == 0 || height == 0 {
        return Err(crate::error::Error::usage(
            "--cell-pixels width and height must be positive",
        ));
    }
    Ok((width, height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_global_flags_after_subcommand() {
        let cli = Cli::try_parse_from(["termview", "view", "a.png", "--protocol", "kitty"])
            .expect("valid args");
        assert_eq!(cli.global.protocol, ProtocolArg::Kitty);
        assert!(matches!(cli.command, Command::View { .. }));
    }

    #[test]
    fn rejects_conflicting_graphics_flags() {
        let cli = Cli::try_parse_from([
            "termview",
            "view",
            "--no-graphics",
            "--force-graphics",
            "a.png",
        ])
        .unwrap();
        assert!(cli.global.validate().is_err());
    }

    #[test]
    fn parses_cell_pixels() {
        assert_eq!(parse_cell_pixels("8x16").unwrap(), (8, 16));
        assert_eq!(parse_cell_pixels("10X20").unwrap(), (10, 20));
        assert!(parse_cell_pixels("0x10").is_err());
        assert!(parse_cell_pixels("bad").is_err());
    }
}
