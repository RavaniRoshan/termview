# Terminal capability matrix (v0.1)

Detection is environment-variable-based only. `termview` never sends ANSI
queries unless an interactive opt-in probe is added in a later release.

| Terminal | v0.1 protocol | Signal | Notes |
|---|---|---|---|
| Kitty | Kitty | `KITTY_WINDOW_ID`, `KITTY_PID`, `TERM=xterm-kitty`, `TERM_PROGRAM=kitty` | No Sixel support. |
| Ghostty | Kitty | `TERM_PROGRAM=ghostty`, `TERM=xterm-ghostty` | Kitty graphics only; no iTerm2 or Sixel. |
| WezTerm | Kitty | `TERM_PROGRAM=WezTerm` | Also supports iTerm2 and Sixel. |
| iTerm2 | Kitty | `TERM_PROGRAM=iTerm.app` | Also supports native OSC 1337. |
| Visual Studio Code | Kitty | `TERM_PROGRAM=vscode` | Requires `terminal.integrated.enableImages` (default false), GPU acceleration; on Windows also ConPTY >= v2. Sixel and iTerm2 are Linux/macOS-only in VS Code. |
| Windows Terminal >= 1.22.10352.0 | Half-block | `WT_SESSION` | Sixel opt-in planned for 0.2; version cannot be derived from the environment. |
| Windows Console (`conhost.exe`) | Half-block | (no `WT_SESSION`) | Shipping Windows conhost does not support Sixel; only Windows Terminal's bundled OpenConsole does. |
| foot / mlterm / Contour / xterm | Half-block | `TERM` | Sixel planned for 0.2. |
| tmux | Half-block | `TMUX` | Passthrough and native Sixel support planned for 0.2; tmux overwrites `TERM` and can retain stale outer-terminal markers. |
| Unknown / `TERM=dumb` | Half-block / metadata | `TERM=dumb` | Universal fallback or metadata-only. |
| CI / piped stdout | Metadata | `CI`, non-TTY | Unless `AGENT_GRAPHICS` opts into Kitty graphics. |

## Precedence

Suppressions are evaluated before protocol selection:

1. `--no-graphics`, `TERMVIEW_DISABLE=1`, `NO_GRAPHICS=1` → metadata.
2. `--metadata`, `--json` (on image commands), `--agent=metadata`, or
   `AGENT_GRAPHICS=metadata` → metadata.
3. Non-TTY without `AGENT_GRAPHICS=kitty` or `--force-graphics` → metadata.
4. `CI` without `--force-graphics` (and without the non-TTY agent escape hatch) → metadata.
5. `--protocol` → `TERMVIEW_PROTOCOL` → `AGENT_GRAPHICS` → detected terminal → half-block.

Environment markers from a parent terminal can leak into a child. Detection
therefore prefers `TERM_PROGRAM` and `TERM` over inherited IDs such as
`KITTY_WINDOW_ID`, and checks `TMUX` first.

## Sources

- Windows Terminal stable 1.22 (Sixel): https://github.com/microsoft/terminal/releases/tag/v1.22.10352.0
- VS Code `terminal.integrated.enableImages`: https://code.visualstudio.com/docs/terminal/advanced
- Kitty graphics protocol: https://sw.kovidgoyal.net/kitty/graphics-protocol/
- Ghostty images guide: https://github.com/ghostty-org/ghostty/blob/main/dist/doxygen/pages/guides/images.md
- Are We Sixel Yet: https://www.arewesixelyet.com/
- tmux passthrough FAQ: https://github.com/tmux/tmux/wiki/FAQ
