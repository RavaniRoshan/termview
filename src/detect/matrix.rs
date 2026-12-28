use crate::detect::env::Env;
use crate::output::json::Confidence;

pub fn is_truthy(value: Option<&str>) -> bool {
    matches!(
        value.map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("1" | "true" | "yes" | "on")
    )
}

pub fn is_ci_truthy(value: Option<&str>) -> bool {
    is_truthy(value)
}

/// Parse the third-party `AGENT_GRAPHICS` convention (comma-separated tokens).
pub fn parse_agent_graphics(value: Option<&str>) -> Vec<String> {
    value
        .unwrap_or("")
        .split(',')
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

pub struct TerminalMatch {
    pub name: String,
    pub confidence: Confidence,
    pub signals: Vec<String>,
    pub recommended: Option<&'static str>,
    pub warnings: Vec<String>,
}

/// Identify the terminal from environment signals.
///
/// Precedence favors the immediate terminal (`TERM_PROGRAM`, `TERM`) over
/// inherited markers (`KITTY_WINDOW_ID`, `WT_SESSION`), which can leak when one
/// terminal is launched from another. Multiplexers are checked first because
/// they override `TERM` and pass through outer-terminal markers unreliably.
pub fn identify_terminal(env: &dyn Env) -> TerminalMatch {
    if env.get("TMUX").is_some() {
        return TerminalMatch {
            name: "tmux".to_string(),
            confidence: Confidence::Medium,
            signals: vec!["TMUX".to_string()],
            recommended: Some("halfblock"),
            warnings: vec![
                "Inside tmux: passthrough is deferred to 0.2, so the safe half-block fallback is used."
                    .to_string(),
            ],
        };
    }

    let term_program = env
        .get("TERM_PROGRAM")
        .unwrap_or_default()
        .to_ascii_lowercase();
    let term = env.get("TERM").unwrap_or_default().to_ascii_lowercase();
    let is_wsl = env.is_wsl();
    let wt_session = env.get("WT_SESSION").is_some();

    match term_program.as_str() {
        "vscode" => {
            let mut signals = vec!["TERM_PROGRAM=vscode".to_string()];
            let mut warnings = vec![
                "VS Code image support requires terminal.integrated.enableImages (default false); enable it to see Kitty graphics."
                    .to_string(),
            ];
            if wt_session || is_wsl {
                signals.push(if wt_session { "WT_SESSION" } else { "WSL" }.to_string());
                warnings.push(
                    "On Windows/WSL, VS Code image protocols also require ConPTY >= v2 and GPU acceleration."
                        .to_string(),
                );
            }
            return TerminalMatch {
                name: "Visual Studio Code".to_string(),
                confidence: Confidence::Medium,
                signals,
                recommended: Some("kitty"),
                warnings,
            };
        }
        "wezterm" => {
            return TerminalMatch {
                name: "WezTerm".to_string(),
                confidence: Confidence::High,
                signals: vec!["TERM_PROGRAM=WezTerm".to_string()],
                recommended: Some("kitty"),
                warnings: Vec::new(),
            };
        }
        "ghostty" => {
            return TerminalMatch {
                name: "Ghostty".to_string(),
                confidence: Confidence::High,
                signals: vec!["TERM_PROGRAM=ghostty".to_string()],
                recommended: Some("kitty"),
                warnings: Vec::new(),
            };
        }
        "iterm.app" => {
            return TerminalMatch {
                name: "iTerm2".to_string(),
                confidence: Confidence::High,
                signals: vec!["TERM_PROGRAM=iTerm.app".to_string()],
                recommended: Some("kitty"),
                warnings: Vec::new(),
            };
        }
        "kitty" => {
            return TerminalMatch {
                name: "Kitty".to_string(),
                confidence: Confidence::High,
                signals: vec!["TERM_PROGRAM=kitty".to_string()],
                recommended: Some("kitty"),
                warnings: Vec::new(),
            };
        }
        _ => {}
    }

    if term == "xterm-kitty" {
        return TerminalMatch {
            name: "Kitty".to_string(),
            confidence: Confidence::High,
            signals: vec!["TERM=xterm-kitty".to_string()],
            recommended: Some("kitty"),
            warnings: Vec::new(),
        };
    }
    if term == "xterm-ghostty" {
        return TerminalMatch {
            name: "Ghostty".to_string(),
            confidence: Confidence::High,
            signals: vec!["TERM=xterm-ghostty".to_string()],
            recommended: Some("kitty"),
            warnings: Vec::new(),
        };
    }
    if env.get("KITTY_WINDOW_ID").is_some() || env.get("KITTY_PID").is_some() {
        let signal = if env.get("KITTY_WINDOW_ID").is_some() {
            "KITTY_WINDOW_ID"
        } else {
            "KITTY_PID"
        };
        return TerminalMatch {
            name: "Kitty".to_string(),
            confidence: Confidence::High,
            signals: vec![signal.to_string()],
            recommended: Some("kitty"),
            warnings: Vec::new(),
        };
    }

    if term == "dumb" {
        return TerminalMatch {
            name: "dumb terminal".to_string(),
            confidence: Confidence::High,
            signals: vec!["TERM=dumb".to_string()],
            recommended: Some("none"),
            warnings: Vec::new(),
        };
    }

    if wt_session {
        return TerminalMatch {
            name: "Windows Terminal".to_string(),
            confidence: Confidence::Medium,
            signals: vec!["WT_SESSION".to_string()],
            recommended: Some("halfblock"),
            warnings: vec![
                "Windows Terminal version cannot be determined from the environment; half-block is the safe default. Sixel opt-in is planned for 0.2."
                    .to_string(),
            ],
        };
    }

    TerminalMatch {
        name: if is_wsl {
            "WSL (unknown terminal)".to_string()
        } else {
            "Unknown terminal".to_string()
        },
        confidence: Confidence::Low,
        signals: Vec::new(),
        recommended: Some("halfblock"),
        warnings: vec![
            "Terminal capabilities are unknown; using the universal half-block fallback. Use --protocol kitty or --protocol halfblock to override."
                .to_string(),
        ],
    }
}
