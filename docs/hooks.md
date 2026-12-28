# Opt-in shell hooks

Hooks are never installed automatically. `termview install-hooks` records what
it changed in a state file and `termview uninstall-hooks` reverses it.

State file: `%APPDATA%\termview\hooks.json` on Windows,
`$XDG_CONFIG_HOME/termview/hooks.json` (or `~/.config/termview/hooks.json`) on
Unix. Both commands support `--dry-run`.

## PowerShell (`--shell powershell`)

Writes `%APPDATA%\termview\TermView.psm1` with a `global:start` function and
adds a marked block to `Documents\PowerShell\Microsoft.PowerShell_profile.ps1`
that removes the built-in `start` alias (aliases take precedence over functions
in PowerShell) and imports the module.

The hook intercepts only the simple, single-argument image form:

```powershell
start screenshot.png
```

For that form it temporarily sets `[Console]::OutputEncoding` to UTF-8 without
BOM, runs `termview view -- screenshot.png`, and restores the previous encoding.
All other invocations — URLs, directories, multiple arguments, `start -Wait`,
`start "title" file.png`, cmd-style switches — delegate to
`Microsoft.PowerShell.Management\Start-Process @Arguments` unchanged. Named
parameters of `Start-Process` are **not** intercepted by v0.1; use
`termview view` directly when you need them.

`start` is never replaced automatically; if you had customized `start`, install
with `--force` only after backing up your profile.

Rollback:

```powershell
termview uninstall-hooks --shell powershell
Set-Alias -Name start -Value Start-Process -Scope Global
```

## WSL (`--shell wsl` or auto-detected inside WSL)

Writes `~/.local/bin/xdg-open`, wrapping the resolved system `xdg-open` by
absolute path to avoid recursion. It renders inline only when all of these
hold: there is at least one argument, `termview is-image "$1"` succeeds, stdout
is a TTY, and `TERMVIEW_DISABLE` is unset. Everything else delegates to the
original `xdg-open`.

Ensure `~/.local/bin` appears before `/usr/bin` in `PATH`. The wrapper does not
intercept `explorer.exe image.png`; use `xdg-open` or `termview view`.

Rollback:

```sh
termview uninstall-hooks --shell wsl
```

If the state file is missing, `uninstall-hooks` prints manual instructions
rather than guessing which files to modify.

## Other shells

`bash`, `zsh`, `fish`, `cmd.exe` doskey macros, and file-manager previewer
snippets are deferred to 0.2. For `lf`, `ranger`, or `yazi`, use:

```sh
termview preview --width "${COLUMNS:-80}" --height "${LINES:-24}" "$1"
```
