use std::io::IsTerminal;

use serde::{Deserialize, Serialize};

use crate::detect::env::Env;
use crate::error::Error;

pub const SCHEMA_VERSION: &str = "1.0";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Report {
    pub schema_version: String,
    pub tool: ToolInfo,
    pub ok: bool,
    pub error: Option<ErrorInfo>,
    pub source: Option<SourceInfo>,
    pub image: Option<ImageInfo>,
    pub terminal: TerminalInfo,
    pub render: RenderInfo,
    pub warnings: Vec<String>,
    pub overrides: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timing_ms: Option<TimingInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ToolInfo {
    pub name: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ErrorInfo {
    pub code: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SourceInfo {
    pub path: String,
    pub format: String,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImageInfo {
    pub width: u32,
    pub height: u32,
    /// Null when header parsing cannot determine this without decoding pixels.
    pub animated: Option<bool>,
    /// Null when frame counting is unavailable or skipped.
    pub frames: Option<u32>,
    /// Null when alpha cannot be determined from the header alone.
    pub has_alpha: Option<bool>,
    /// EXIF orientation (1 = normal); null when unknown.
    pub orientation: Option<u16>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TerminalInfo {
    pub is_tty: bool,
    pub is_ci: bool,
    pub is_wsl: bool,
    pub name: String,
    /// Recommended graphics protocol (null in metadata-only mode).
    pub protocol: Option<String>,
    pub confidence: Confidence,
    pub reason: Reason,
    pub signals: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct RenderInfo {
    pub mode: String,
    pub protocol: String,
    pub width_cells: Option<u32>,
    pub height_cells: Option<u32>,
    pub bytes_written: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TimingInfo {
    pub detect: u64,
    pub decode: u64,
    pub encode: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    High,
    Medium,
    Low,
    None,
}

impl Confidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
            Self::None => "none",
        }
    }
}

/// Closed set of detection reasons; additive changes require a schema version bump.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    ExplicitDisable,
    EnvDisable,
    ExplicitMetadata,
    ExplicitProtocol,
    EnvProtocol,
    AgentGraphics,
    NonTtyWithoutAgentGraphics,
    CiWithoutForceGraphics,
    TmuxConservative,
    TerminalSignal,
    GenericFallback,
}

impl Report {
    pub fn base(terminal: TerminalInfo, render: RenderInfo) -> Self {
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            tool: ToolInfo {
                name: "termview".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
            },
            ok: true,
            error: None,
            source: None,
            image: None,
            terminal,
            render,
            warnings: Vec::new(),
            overrides: Vec::new(),
            timing_ms: None,
        }
    }

    pub fn from_error(err: &Error) -> Self {
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            tool: ToolInfo {
                name: "termview".to_string(),
                version: env!("CARGO_PKG_VERSION").to_string(),
            },
            ok: false,
            error: Some(ErrorInfo {
                code: err.code.to_string(),
                message: err.message.clone(),
                detail: err.detail.clone(),
            }),
            source: None,
            image: None,
            terminal: TerminalInfo {
                is_tty: std::io::stdout().is_terminal(),
                is_ci: crate::detect::matrix::is_ci_truthy(
                    crate::detect::env::ProcessEnv.get("CI").as_deref(),
                ),
                is_wsl: crate::detect::env::ProcessEnv.is_wsl(),
                name: "unknown".to_string(),
                protocol: None,
                confidence: Confidence::None,
                reason: Reason::GenericFallback,
                signals: Vec::new(),
            },
            render: RenderInfo {
                mode: "none".to_string(),
                protocol: "none".to_string(),
                width_cells: None,
                height_cells: None,
                bytes_written: 0,
            },
            warnings: Vec::new(),
            overrides: Vec::new(),
            timing_ms: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_serializes_with_all_required_fields() {
        let report = Report::from_error(&Error::decode("broken image"));
        let value = serde_json::to_value(&report).unwrap();
        for key in [
            "schema_version",
            "tool",
            "ok",
            "error",
            "source",
            "image",
            "terminal",
            "render",
            "warnings",
            "overrides",
        ] {
            assert!(value.get(key).is_some(), "missing required field {key}");
        }
        assert_eq!(value["ok"], false);
        assert_eq!(value["error"]["code"], "decode_error");
        let text = serde_json::to_string(&report).unwrap();
        assert!(!text.contains('\x1b'));
    }
}
