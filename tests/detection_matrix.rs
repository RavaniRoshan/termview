use std::process::Command;

use serde_json::Value;

fn run_detect(env: &[(&str, &str)], extra: &[&str]) -> (std::process::Output, Value) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_termview"));
    cmd.arg("detect").arg("--json");
    cmd.args(extra);
    cmd.env_remove("CI")
        .env_remove("TERM")
        .env_remove("TERM_PROGRAM")
        .env_remove("WT_SESSION")
        .env_remove("KITTY_WINDOW_ID")
        .env_remove("KITTY_PID")
        .env_remove("COLORTERM")
        .env_remove("TMUX")
        .env_remove("AGENT_GRAPHICS")
        .env_remove("TERMVIEW_PROTOCOL")
        .env_remove("TERMVIEW_DISABLE")
        .env_remove("NO_GRAPHICS")
        .env_remove("NO_COLOR");
    for (key, value) in env {
        cmd.env(key, value);
    }
    let output = cmd.output().unwrap();
    let json: Value = serde_json::from_slice(&output.stdout).expect("stdout must be valid JSON");
    (output, json)
}

#[test]
fn detect_json_is_canonical_and_ansi_free() {
    let (out, json) = run_detect(&[("TERM_PROGRAM", "WezTerm")], &[]);
    assert!(out.status.success());
    assert!(!out.stdout.contains(&0x1b));
    assert_eq!(json["schema_version"], "1.0");
    assert_eq!(json["ok"], true);
    assert_eq!(json["terminal"]["name"], "WezTerm");
    assert_eq!(json["terminal"]["reason"], "non_tty_without_agent_graphics");
    assert!(json["terminal"]["protocol"].is_null());
    assert_eq!(json["render"]["protocol"], "none");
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
        assert!(json.get(key).is_some(), "missing required field {key}");
    }
}

#[test]
fn pipes_default_to_metadata_and_agent_graphics_overrides() {
    let (out, json) = run_detect(&[], &[]);
    assert!(out.status.success());
    assert_eq!(json["terminal"]["reason"], "non_tty_without_agent_graphics");
    assert_eq!(json["render"]["protocol"], "none");

    let (out, json) = run_detect(&[("AGENT_GRAPHICS", "kitty")], &[]);
    assert!(out.status.success());
    assert_eq!(json["terminal"]["reason"], "agent_graphics");
    assert_eq!(json["render"]["protocol"], "kitty");
}

#[test]
fn disable_and_ci_suppression_are_visible_and_explained() {
    let (out, json) = run_detect(&[("TERMVIEW_DISABLE", "1"), ("TERM_PROGRAM", "kitty")], &[]);
    assert!(out.status.success());
    assert_eq!(json["terminal"]["reason"], "env_disable");
    assert_eq!(json["render"]["protocol"], "none");

    // Piped stdout hits the non-TTY gate before the CI gate; an agent graphics
    // signal is the non-TTY escape hatch even when CI=true.
    let (out, json) = run_detect(&[("CI", "true"), ("TERM_PROGRAM", "kitty")], &[]);
    assert!(out.status.success());
    assert_eq!(json["terminal"]["reason"], "non_tty_without_agent_graphics");

    let (out, json) = run_detect(&[("CI", "true"), ("AGENT_GRAPHICS", "kitty")], &[]);
    assert!(out.status.success());
    assert_eq!(json["terminal"]["reason"], "agent_graphics");
}

#[test]
fn unsupported_protocol_is_an_explainable_json_error() {
    let (out, json) = run_detect(&[], &["--protocol", "sixel"]);
    assert_eq!(out.status.code(), Some(9));
    assert_eq!(json["ok"], false);
    assert_eq!(json["error"]["code"], "protocol_unavailable");
    assert!(!out.stdout.contains(&0x1b));
}
