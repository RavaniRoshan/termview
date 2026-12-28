use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_termview"))
}

#[test]
fn version_and_help_succeed() {
    assert!(bin().arg("--version").output().unwrap().status.success());
    assert!(bin().arg("--help").output().unwrap().status.success());
}

#[test]
fn invalid_usage_exits_two() {
    let out = bin().arg("--not-a-flag").output().unwrap();
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn conflicting_flags_exit_two() {
    let out = bin()
        .args(["view", "a.png", "--no-graphics", "--force-graphics"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("cannot be combined"));
}

#[test]
fn stdout_stays_empty_on_error() {
    let out = bin().arg("--not-a-flag").output().unwrap();
    assert!(out.stdout.is_empty());
}
