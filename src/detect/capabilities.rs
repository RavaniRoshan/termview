use crate::cli::{AgentMode, GlobalArgs, ProtocolArg};
use crate::detect::env::{Env, ProcessEnv};
use crate::detect::matrix::{identify_terminal, is_ci_truthy, is_truthy, parse_agent_graphics};
use crate::error::Error;
use crate::output::json::{Confidence, Reason, RenderInfo, Report, TerminalInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    Kitty,
    Halfblock,
    None,
}

impl Protocol {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Kitty => "kitty",
            Self::Halfblock => "halfblock",
            Self::None => "none",
        }
    }

    fn from_setting(value: &str) -> Result<Self, Error> {
        match value {
            "kitty" => Ok(Self::Kitty),
            "halfblock" | "half-block" => Ok(Self::Halfblock),
            "none" => Ok(Self::None),
            other => Err(Error::protocol_unavailable(format!(
                "protocol '{other}' is not implemented in v0.1; available protocols: kitty, halfblock, none"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorDepthChoice {
    Truecolor,
    C256,
}

impl ColorDepthChoice {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Truecolor => "truecolor",
            Self::C256 => "256",
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct DetectOptions {
    pub protocol: ProtocolArg,
    pub metadata: bool,
    pub no_graphics: bool,
    pub force_graphics: bool,
    pub agent: AgentMode,
}

impl From<&GlobalArgs> for DetectOptions {
    fn from(args: &GlobalArgs) -> Self {
        Self {
            protocol: args.protocol,
            metadata: args.metadata,
            no_graphics: args.no_graphics,
            force_graphics: args.force_graphics,
            agent: args.agent,
        }
    }
}

#[derive(Debug, Clone)]
pub struct CapabilityReport {
    pub terminal_name: String,
    pub confidence: Confidence,
    pub protocol: Protocol,
    pub graphics_allowed: bool,
    pub reason: Reason,
    pub signals: Vec<String>,
    pub warnings: Vec<String>,
    pub overrides: Vec<String>,
    pub color_depth: ColorDepthChoice,
    pub is_tty: bool,
    pub is_ci: bool,
    pub is_wsl: bool,
}

impl CapabilityReport {
    pub fn to_json_report(&self) -> Report {
        let mut report = Report::base(
            TerminalInfo {
                is_tty: self.is_tty,
                is_ci: self.is_ci,
                is_wsl: self.is_wsl,
                name: self.terminal_name.clone(),
                protocol: if self.graphics_allowed {
                    Some(self.protocol.as_str().to_string())
                } else {
                    None
                },
                confidence: self.confidence,
                reason: self.reason,
                signals: self.signals.clone(),
            },
            RenderInfo {
                mode: if self.graphics_allowed {
                    "graphics".to_string()
                } else {
                    "metadata_only".to_string()
                },
                protocol: self.protocol.as_str().to_string(),
                width_cells: None,
                height_cells: None,
                bytes_written: 0,
            },
        );
        report.warnings = self.warnings.clone();
        report.overrides = self.overrides.clone();
        report
    }

    pub fn render_human(&self, heading: &str) -> String {
        let mut out = String::new();
        out.push_str(heading);
        out.push_str("\n----------------\n");
        out.push_str(&format!(
            "TTY:              stdout={}\n",
            yes_no(self.is_tty)
        ));
        out.push_str(&format!("CI:               {}\n", yes_no(self.is_ci)));
        out.push_str(&format!("WSL:              {}\n", yes_no(self.is_wsl)));
        out.push_str(&format!(
            "Color depth:      {}\n",
            self.color_depth.as_str()
        ));
        out.push_str(&format!(
            "Detected:         {} ({} confidence)\n",
            self.terminal_name,
            self.confidence.as_str()
        ));
        out.push_str(&format!(
            "Signals:          {}\n",
            if self.signals.is_empty() {
                "(none)".to_string()
            } else {
                self.signals.join(", ")
            }
        ));
        out.push_str(&format!(
            "Recommended:      {}\n",
            if self.graphics_allowed {
                self.protocol.as_str()
            } else {
                "none (metadata only)"
            }
        ));
        out.push_str(&format!(
            "Reason:           {}\n",
            reason_label(self.reason)
        ));
        if !self.warnings.is_empty() {
            out.push_str("Warnings:\n");
            for warning in &self.warnings {
                out.push_str(&format!("  - {warning}\n"));
            }
        }
        out.push_str("Overrides:\n");
        for item in &self.overrides {
            out.push_str(&format!("  {item}\n"));
        }
        out
    }
}

fn yes_no(v: bool) -> &'static str {
    if v { "yes" } else { "no" }
}

fn reason_label(reason: Reason) -> &'static str {
    match reason {
        Reason::ExplicitDisable => "explicit_disable",
        Reason::EnvDisable => "env_disable",
        Reason::ExplicitMetadata => "explicit_metadata",
        Reason::ExplicitProtocol => "explicit_protocol",
        Reason::EnvProtocol => "env_protocol",
        Reason::AgentGraphics => "agent_graphics",
        Reason::NonTtyWithoutAgentGraphics => "non_tty_without_agent_graphics",
        Reason::CiWithoutForceGraphics => "ci_without_force_graphics",
        Reason::TmuxConservative => "tmux_conservative",
        Reason::TerminalSignal => "terminal_signal",
        Reason::GenericFallback => "generic_fallback",
    }
}

fn detect_color_depth(env: &dyn Env) -> ColorDepthChoice {
    let colorterm = env
        .get("COLORTERM")
        .unwrap_or_default()
        .to_ascii_lowercase();
    if colorterm.contains("truecolor") || colorterm.contains("24bit") {
        ColorDepthChoice::Truecolor
    } else {
        ColorDepthChoice::C256
    }
}

fn make_overrides() -> Vec<String> {
    vec![
        "termview view --protocol kitty image.png".to_string(),
        "termview view --protocol halfblock image.png".to_string(),
        "TERMVIEW_PROTOCOL=kitty termview view image.png".to_string(),
    ]
}

/// Single suppression-first precedence implementation used by all commands.
pub fn detect(env: &dyn Env, opts: &DetectOptions) -> Result<CapabilityReport, Error> {
    let is_tty = env.stdout_is_tty();
    let is_ci = is_ci_truthy(env.get("CI").as_deref());
    let is_wsl = env.is_wsl();
    // Validate explicit protocol requests before suppression gates so an
    // unsupported flag is always reported even in a non-TTY/CI environment.
    if opts.protocol != ProtocolArg::Auto {
        Protocol::from_setting(opts.protocol.as_str())?;
    }
    if let Some(env_protocol) = env.get("TERMVIEW_PROTOCOL") {
        Protocol::from_setting(&env_protocol.to_ascii_lowercase())?;
    }

    let agent_graphics = parse_agent_graphics(env.get("AGENT_GRAPHICS").as_deref());
    let agent_kitty = opts.agent == AgentMode::Kitty || agent_graphics.iter().any(|v| v == "kitty");
    let agent_metadata = opts.agent == AgentMode::Metadata
        || (agent_graphics.iter().any(|v| v == "metadata") && !agent_kitty);

    let mut signals = Vec::new();
    for key in [
        "TERM",
        "TERM_PROGRAM",
        "WT_SESSION",
        "KITTY_WINDOW_ID",
        "KITTY_PID",
        "COLORTERM",
        "CI",
        "TMUX",
        "AGENT_GRAPHICS",
        "TERMVIEW_PROTOCOL",
        "TERMVIEW_DISABLE",
        "NO_GRAPHICS",
    ] {
        if env.get(key).is_some() {
            signals.push(key.to_string());
        }
    }

    let terminal = identify_terminal(env);
    let warnings = terminal.warnings.clone();
    let mut report_signals = signals.clone();
    for signal in &terminal.signals {
        if !report_signals.contains(signal) {
            report_signals.push(signal.clone());
        }
    }

    let mut result = CapabilityReport {
        terminal_name: terminal.name.clone(),
        confidence: terminal.confidence,
        protocol: Protocol::None,
        graphics_allowed: false,
        reason: Reason::GenericFallback,
        signals: report_signals,
        warnings,
        overrides: make_overrides(),
        color_depth: detect_color_depth(env),
        is_tty,
        is_ci,
        is_wsl,
    };

    // 1. Disable switches always win.
    if opts.no_graphics || is_truthy(env.get("TERMVIEW_DISABLE").as_deref()) {
        result.reason = if opts.no_graphics {
            Reason::ExplicitDisable
        } else {
            Reason::EnvDisable
        };
        return Ok(result);
    }
    if is_truthy(env.get("NO_GRAPHICS").as_deref()) {
        result.reason = Reason::EnvDisable;
        return Ok(result);
    }

    // 2. Explicit metadata request.
    if opts.metadata || agent_metadata {
        result.reason = Reason::ExplicitMetadata;
        return Ok(result);
    }

    // 3. Suppression gates: non-TTY and CI.
    let agent_escape_hatch = !is_tty && agent_kitty;
    if !is_tty && !agent_escape_hatch && !opts.force_graphics {
        result.reason = Reason::NonTtyWithoutAgentGraphics;
        return Ok(result);
    }
    if is_ci && !opts.force_graphics && !agent_escape_hatch {
        result.reason = Reason::CiWithoutForceGraphics;
        result
            .warnings
            .push("CI suppresses graphics; use --force-graphics only when intentionally generating an artifact.".to_string());
        return Ok(result);
    }

    // 4. Protocol selection (explicit > env > agent > detected > fallback).
    if opts.protocol != ProtocolArg::Auto {
        let chosen = Protocol::from_setting(opts.protocol.as_str())?;
        result.protocol = chosen;
        result.graphics_allowed = chosen != Protocol::None;
        result.confidence = Confidence::High;
        result.reason = Reason::ExplicitProtocol;
        if result.graphics_allowed {
            return Ok(result);
        }
        return Ok(result);
    }

    if let Some(env_protocol) = env.get("TERMVIEW_PROTOCOL") {
        let chosen = Protocol::from_setting(&env_protocol.to_ascii_lowercase())?;
        result.protocol = chosen;
        result.graphics_allowed = chosen != Protocol::None;
        result.confidence = Confidence::High;
        result.reason = Reason::EnvProtocol;
        return Ok(result);
    }

    if agent_escape_hatch {
        result.protocol = Protocol::Kitty;
        result.graphics_allowed = true;
        result.confidence = Confidence::High;
        result.reason = Reason::AgentGraphics;
        result.warnings.push(
            "AGENT_GRAPHICS=kitty: emitting Kitty graphics to a non-TTY stream for agent extraction."
                .to_string(),
        );
        return Ok(result);
    }

    let recommended = match terminal.recommended {
        Some(name) => Protocol::from_setting(name)?,
        None => Protocol::Halfblock,
    };
    result.protocol = recommended;
    result.graphics_allowed = recommended != Protocol::None;
    result.reason = match recommended {
        Protocol::None => Reason::TerminalSignal,
        _ if env.get("TMUX").is_some() => Reason::TmuxConservative,
        _ if terminal.confidence == Confidence::Low => Reason::GenericFallback,
        _ => Reason::TerminalSignal,
    };
    Ok(result)
}

pub fn detect_process(opts: &DetectOptions) -> Result<CapabilityReport, Error> {
    detect(&ProcessEnv, opts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::env::MapEnv;

    fn opts() -> DetectOptions {
        DetectOptions::default()
    }

    #[test]
    fn non_tty_defaults_to_metadata() {
        let report = detect(&MapEnv::new(&[], false), &opts()).unwrap();
        assert!(!report.graphics_allowed);
        assert_eq!(report.protocol, Protocol::None);
        assert_eq!(report.reason, Reason::NonTtyWithoutAgentGraphics);
    }

    #[test]
    fn disable_beats_explicit_protocol() {
        let env = MapEnv::new(&[("TERMVIEW_DISABLE", "1")], true);
        let mut options = opts();
        options.protocol = ProtocolArg::Kitty;
        let report = detect(&env, &options).unwrap();
        assert!(!report.graphics_allowed);
        assert_eq!(report.reason, Reason::EnvDisable);
    }

    #[test]
    fn agent_graphics_wins_over_ci_and_non_tty() {
        let env = MapEnv::new(&[("CI", "true"), ("AGENT_GRAPHICS", "kitty")], false);
        let report = detect(&env, &opts()).unwrap();
        assert!(report.graphics_allowed);
        assert_eq!(report.protocol, Protocol::Kitty);
        assert_eq!(report.reason, Reason::AgentGraphics);
    }

    #[test]
    fn agent_metadata_is_metadata() {
        let env = MapEnv::new(&[("AGENT_GRAPHICS", "metadata")], false);
        let report = detect(&env, &opts()).unwrap();
        assert!(!report.graphics_allowed);
        assert_eq!(report.reason, Reason::ExplicitMetadata);
    }

    #[test]
    fn ci_without_force_is_metadata_even_on_tty() {
        let env = MapEnv::new(&[("CI", "1"), ("TERM_PROGRAM", "WezTerm")], true);
        let report = detect(&env, &opts()).unwrap();
        assert!(!report.graphics_allowed);
        assert_eq!(report.reason, Reason::CiWithoutForceGraphics);
    }

    #[test]
    fn explicit_protocol_does_not_bypass_ci() {
        let env = MapEnv::new(&[("CI", "1")], true);
        let mut options = opts();
        options.protocol = ProtocolArg::Kitty;
        let report = detect(&env, &options).unwrap();
        assert!(!report.graphics_allowed);
        assert_eq!(report.reason, Reason::CiWithoutForceGraphics);
    }

    #[test]
    fn force_graphics_with_explicit_protocol_allows_ci() {
        let env = MapEnv::new(&[("CI", "1")], false);
        let mut options = opts();
        options.protocol = ProtocolArg::Kitty;
        options.force_graphics = true;
        let report = detect(&env, &options).unwrap();
        assert!(report.graphics_allowed);
        assert_eq!(report.protocol, Protocol::Kitty);
        assert_eq!(report.reason, Reason::ExplicitProtocol);
    }

    #[test]
    fn unsupported_protocol_fails_with_exit_nine() {
        let env = MapEnv::new(&[], true);
        let mut options = opts();
        options.protocol = ProtocolArg::Sixel;
        let err = detect(&env, &options).unwrap_err();
        assert_eq!(err.exit_code(), 9);
    }

    #[test]
    fn detection_precedence_covers_the_matrix() {
        type Case<'a> = (&'a [(&'a str, &'a str)], &'a str, Protocol);
        let cases: &[Case<'_>] = &[
            (&[("TERM_PROGRAM", "kitty")], "Kitty", Protocol::Kitty),
            (&[("KITTY_WINDOW_ID", "42")], "Kitty", Protocol::Kitty),
            (&[("TERM", "xterm-kitty")], "Kitty", Protocol::Kitty),
            (&[("TERM_PROGRAM", "ghostty")], "Ghostty", Protocol::Kitty),
            (&[("TERM_PROGRAM", "WezTerm")], "WezTerm", Protocol::Kitty),
            (&[("TERM_PROGRAM", "iTerm.app")], "iTerm2", Protocol::Kitty),
            (
                &[("TERM_PROGRAM", "vscode")],
                "Visual Studio Code",
                Protocol::Kitty,
            ),
            (
                &[("WT_SESSION", "abc")],
                "Windows Terminal",
                Protocol::Halfblock,
            ),
            (&[("TERM", "dumb")], "dumb terminal", Protocol::None),
            (&[], "Unknown terminal", Protocol::Halfblock),
        ];
        for (pairs, name, protocol) in cases {
            let report = detect(&MapEnv::new(pairs, true), &opts()).unwrap();
            assert_eq!(report.terminal_name, *name, "pairs={pairs:?}");
            assert_eq!(report.protocol, *protocol, "pairs={pairs:?}");
            assert_eq!(report.graphics_allowed, *protocol != Protocol::None);
        }
    }

    #[test]
    fn tmux_defaults_to_safe_fallback_even_when_kitty_marker_leaks() {
        let env = MapEnv::new(
            &[("TMUX", "/tmp/tmux-1000"), ("KITTY_WINDOW_ID", "9")],
            true,
        );
        let report = detect(&env, &opts()).unwrap();
        assert_eq!(report.terminal_name, "tmux");
        assert_eq!(report.protocol, Protocol::Halfblock);
        assert_eq!(report.reason, Reason::TmuxConservative);
    }

    #[test]
    fn term_program_beats_inherited_kitty_marker() {
        let env = MapEnv::new(
            &[("TERM_PROGRAM", "vscode"), ("KITTY_WINDOW_ID", "9")],
            true,
        );
        let report = detect(&env, &opts()).unwrap();
        assert_eq!(report.terminal_name, "Visual Studio Code");
        assert_eq!(report.protocol, Protocol::Kitty);
        assert!(report.warnings.iter().any(|w| w.contains("enableImages")));
    }

    #[test]
    fn env_protocol_override_is_high_confidence() {
        let env = MapEnv::new(&[("TERMVIEW_PROTOCOL", "halfblock")], true);
        let report = detect(&env, &opts()).unwrap();
        assert_eq!(report.protocol, Protocol::Halfblock);
        assert_eq!(report.reason, Reason::EnvProtocol);
        assert_eq!(report.confidence, Confidence::High);
    }
}
