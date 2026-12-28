use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::cli::HookShell;
use crate::detect::env::{Env, ProcessEnv};
use crate::error::Error;

const BEGIN: &str = "# termview hook: begin";
const END: &str = "# termview hook: end";

#[derive(Debug, Clone)]
pub struct HookPaths {
    pub config_dir: PathBuf,
    pub home_dir: PathBuf,
}

impl HookPaths {
    pub fn resolve() -> Self {
        let config_dir = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from(".config"))
            .join("termview");
        let home_dir = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            config_dir,
            home_dir,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HookState {
    pub version: u32,
    pub files: Vec<PathBuf>,
    pub restored_aliases: Vec<String>,
}

impl HookState {
    fn path(config_dir: &Path) -> PathBuf {
        config_dir.join("hooks.json")
    }

    fn load(config_dir: &Path) -> Self {
        std::fs::read_to_string(Self::path(config_dir))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn save(&self, config_dir: &Path) -> Result<(), Error> {
        std::fs::create_dir_all(config_dir)?;
        let path = Self::path(config_dir);
        write_regular_file(&path, serde_json::to_string_pretty(self)?.as_bytes())
    }
}

const IMAGE_EXTS: &[&str] = &[
    ".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp", ".tif", ".tiff",
];

fn wsl_wrapper(real_xdg_open: &str) -> String {
    format!(
        "#!/bin/sh\n{BEGIN}\nset -eu\nREAL_XDG_OPEN=\"{real_xdg_open}\"\n\
         if [ \"$#\" -ge 1 ] && command -v termview >/dev/null 2>&1 \\\n   \
         && termview is-image \"$1\" >/dev/null 2>&1 \\\n   \
         && [ -t 1 ] && [ -z \"${{TERMVIEW_DISABLE:-}}\" ]; then\n\
         \x20   exec termview view \"$1\"\nfi\n\
         exec \"$REAL_XDG_OPEN\" \"$@\"\n{END}\n"
    )
}

fn powershell_module() -> String {
    let exts = IMAGE_EXTS
        .iter()
        .map(|e| format!("'{e}'"))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{BEGIN}\nfunction global:start {{\n    [CmdletBinding()]\n    param(\n        \
         [Parameter(Position = 0, ValueFromRemainingArguments = $true)]\n        \
         [object[]]$Arguments\n    )\n\n    if ($Arguments.Count -eq 1 -and $Arguments[0] -is [string]) {{\n\
         \x20       $first = $Arguments[0]\n        \
         if (Test-Path -LiteralPath $first -PathType Leaf) {{\n            \
         $ext = [IO.Path]::GetExtension($first).ToLowerInvariant()\n            \
         if ($ext -in {exts}) {{\n                \
         $old = [Console]::OutputEncoding\n                \
         try {{\n                    \
         [Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)\n                    \
         & termview view -- $first\n                \
         }} finally {{\n                    \
         [Console]::OutputEncoding = $old\n                \
         }}\n                \
         return\n            }}\n        }}\n    }}\n\n    \
         Microsoft.PowerShell.Management\\Start-Process @Arguments\n}}\n{END}\n"
    )
}

fn profile_snippet(module_path: &Path) -> String {
    format!(
        "{BEGIN}\nRemove-Item -Path Alias:start -ErrorAction SilentlyContinue\n\
         Import-Module '{}' -Force\n{END}\n",
        module_path.display()
    )
}

fn resolve_real_xdg_open() -> Result<String, Error> {
    let path = std::fs::canonicalize("/usr/bin/xdg-open")
        .or_else(|_| std::fs::canonicalize("/bin/xdg-open"))
        .map_err(|_| {
            Error::io("could not find the system xdg-open; install it or pass --shell powershell")
        })?;
    Ok(path.display().to_string())
}

fn ps_profile_path(paths: &HookPaths) -> PathBuf {
    paths
        .home_dir
        .join("Documents")
        .join("PowerShell")
        .join("Microsoft.PowerShell_profile.ps1")
}

fn wsl_wrapper_path(paths: &HookPaths) -> PathBuf {
    paths.home_dir.join(".local").join("bin").join("xdg-open")
}

pub fn install(
    shell: Option<HookShell>,
    dry_run: bool,
    force: bool,
    paths: &HookPaths,
) -> Result<String, Error> {
    let mut state = HookState::load(&paths.config_dir);
    let mut actions = Vec::new();

    let targets = match shell {
        Some(HookShell::PowerShell) => vec![HookShell::PowerShell],
        Some(HookShell::Wsl) => vec![HookShell::Wsl],
        Some(other) => {
            return Err(Error::protocol_unavailable(format!(
                "shell hook for '{}' is deferred to 0.2; available: powershell, wsl",
                other.as_str_name()
            )));
        }
        None => {
            let env = ProcessEnv;
            let is_windows = cfg!(windows);
            let is_wsl = env.is_wsl();
            let mut detected = Vec::new();
            if is_windows {
                detected.push(HookShell::PowerShell);
            }
            if is_wsl {
                detected.push(HookShell::Wsl);
            }
            if detected.is_empty() {
                return Err(Error::usage(
                    "no applicable shell detected; pass --shell powershell or --shell wsl explicitly",
                ));
            }
            detected
        }
    };

    for target in targets {
        match target {
            HookShell::PowerShell => {
                let module = paths.config_dir.join("TermView.psm1");
                let profile = ps_profile_path(paths);
                let snippet = profile_snippet(&module);
                let module_text = powershell_module();
                if dry_run {
                    actions.push(format!("would write module: {}", module.display()));
                    actions.push(format!(
                        "would append marked block to: {}",
                        profile.display()
                    ));
                    continue;
                }
                if let Ok(existing) = std::fs::read_to_string(&profile)
                    && existing.contains(BEGIN)
                    && !force
                {
                    return Err(Error::usage(format!(
                        "{} already contains a termview hook block; use --force to replace or uninstall-hooks first",
                        profile.display()
                    )));
                }
                write_regular_file(&module, module_text.as_bytes())?;
                append_marked_block(&profile, &snippet, force)?;
                state.files.push(module);
                actions.push(format!("installed PowerShell hook ({})", profile.display()));
                state.files.push(profile);
            }
            HookShell::Wsl => {
                let wrapper = wsl_wrapper_path(paths);
                let real = resolve_real_xdg_open()?;
                let text = wsl_wrapper(&real);
                if dry_run {
                    actions.push(format!("would write wrapper: {}", wrapper.display()));
                    continue;
                }
                if let Ok(existing) = std::fs::read_to_string(&wrapper)
                    && !existing.contains(BEGIN)
                    && !force
                {
                    return Err(Error::usage(format!(
                        "{} already exists and is not a termview hook; refusing to overwrite (use --force)",
                        wrapper.display()
                    )));
                }
                write_regular_file(&wrapper, text.as_bytes())?;
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755))?;
                }
                state.files.push(wrapper.clone());
                actions.push(format!(
                    "installed WSL xdg-open wrapper ({})",
                    wrapper.display()
                ));
                let bin_dir = wrapper.parent().unwrap_or(Path::new("."));
                actions.push(format!(
                    "ensure {} precedes /usr/bin in PATH for your shell",
                    bin_dir.display()
                ));
            }
            HookShell::Bash | HookShell::Zsh | HookShell::Fish => unreachable!(),
        }
    }

    if !dry_run {
        state.version = 1;
        state.files.sort();
        state.files.dedup();
        state.save(&paths.config_dir)?;
    }
    Ok(actions.join("\n"))
}

pub fn uninstall(
    shell: Option<HookShell>,
    dry_run: bool,
    paths: &HookPaths,
) -> Result<String, Error> {
    let state = HookState::load(&paths.config_dir);
    let mut actions = Vec::new();
    if state.files.is_empty() {
        return Ok(
            "no termview hook state file was found; see docs/hooks.md for manual rollback"
                .to_string(),
        );
    }

    let relevant: Vec<PathBuf> = match shell {
        None => state.files.clone(),
        Some(HookShell::PowerShell) => state
            .files
            .iter()
            .filter(|p| p.extension().is_some_and(|e| e == "ps1" || e == "psm1"))
            .cloned()
            .collect(),
        Some(HookShell::Wsl) => state
            .files
            .iter()
            .filter(|p| p.file_name().is_some_and(|n| n == "xdg-open"))
            .cloned()
            .collect(),
        _ => Vec::new(),
    };

    for path in &relevant {
        if dry_run {
            actions.push(format!(
                "would remove marked block/file: {}",
                path.display()
            ));
            continue;
        }
        if path.extension().is_some_and(|e| e == "ps1") {
            match std::fs::read_to_string(path) {
                Ok(text) if text.contains(BEGIN) => {
                    let cleaned = remove_marked_block(&text);
                    write_regular_file(path, cleaned.as_bytes())?;
                    actions.push(format!("removed hook block from {}", path.display()));
                }
                Ok(_) => actions.push(format!("no hook block found in {}", path.display())),
                Err(_) => {}
            }
            actions.push("restore the start alias with: Set-Alias -Name start -Value Start-Process -Scope Global".to_string());
        } else if path.is_file() {
            match std::fs::read_to_string(path) {
                Ok(text) if text.contains(BEGIN) => {
                    std::fs::remove_file(path)?;
                    actions.push(format!("removed {}", path.display()));
                }
                _ => actions.push(format!("not a termview hook: {}", path.display())),
            }
        }
    }

    if !dry_run {
        let mut remaining = HookState::load(&paths.config_dir);
        remaining.files.retain(|p| !relevant.contains(p));
        remaining.save(&paths.config_dir)?;
    }
    Ok(actions.join("\n"))
}

fn append_marked_block(path: &Path, snippet: &str, force: bool) -> Result<(), Error> {
    let existing = std::fs::read_to_string(path).unwrap_or_default();
    let cleaned = if existing.contains(BEGIN) && force {
        remove_marked_block(&existing)
    } else {
        existing
    };
    let mut updated = cleaned;
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    updated.push_str(snippet);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    write_regular_file(path, updated.as_bytes())
}

fn remove_marked_block(text: &str) -> String {
    let mut out = String::new();
    let mut skipping = false;
    for line in text.lines() {
        if line.trim() == BEGIN {
            skipping = true;
            continue;
        }
        if skipping && line.trim() == END {
            skipping = false;
            continue;
        }
        if !skipping {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn write_regular_file(path: &Path, bytes: &[u8]) -> Result<(), Error> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if let Ok(meta) = std::fs::symlink_metadata(path)
        && meta.file_type().is_symlink()
    {
        return Err(Error::new(
            crate::error::ErrorKind::Internal,
            "symlink_output",
            "refusing to write through a symlink",
        ));
    }
    std::fs::write(path, bytes)?;
    Ok(())
}

impl HookShell {
    fn as_str_name(self) -> &'static str {
        match self {
            Self::PowerShell => "powershell",
            Self::Wsl => "wsl",
            Self::Bash => "bash",
            Self::Zsh => "zsh",
            Self::Fish => "fish",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_paths(name: &str) -> (PathBuf, HookPaths) {
        let root =
            std::env::temp_dir().join(format!("termview_hooks_{name}_{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let paths = HookPaths {
            config_dir: root.join("config"),
            home_dir: root.join("home"),
        };
        (root, paths)
    }

    #[test]
    fn powershell_hook_install_and_rollback_are_reversible() {
        let (root, paths) = temp_paths("ps");
        let profile = ps_profile_path(&paths);
        std::fs::create_dir_all(profile.parent().unwrap()).unwrap();
        std::fs::write(&profile, "# existing profile\n").unwrap();

        let result = install(Some(HookShell::PowerShell), false, false, &paths).unwrap();
        assert!(result.contains("installed PowerShell hook"));
        assert!(
            std::fs::read_to_string(&profile)
                .unwrap()
                .contains("Import-Module")
        );
        let module = std::fs::read_to_string(paths.config_dir.join("TermView.psm1")).unwrap();
        assert!(module.contains("function global:start"));
        assert!(module.contains("Start-Process @Arguments"));

        let uninstall_result = uninstall(Some(HookShell::PowerShell), false, &paths).unwrap();
        assert!(uninstall_result.contains("removed hook block"));
        assert_eq!(
            std::fs::read_to_string(&profile).unwrap().trim(),
            "# existing profile"
        );
        assert!(!paths.config_dir.join("TermView.psm1").exists());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn dry_run_does_not_modify_files() {
        let (root, paths) = temp_paths("dry");
        let result = install(Some(HookShell::PowerShell), true, false, &paths).unwrap();
        assert!(result.contains("would write module"));
        assert!(!paths.config_dir.join("TermView.psm1").exists());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn marked_blocks_are_idempotent_to_remove() {
        let text = "before\n# termview hook: begin\nfoo\n# termview hook: end\nafter\n";
        assert_eq!(remove_marked_block(text), "before\nafter\n");
    }
}
