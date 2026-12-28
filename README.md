# termview

Cross-platform terminal image viewer and agent preview tool.

`termview` detects what the current terminal can display, renders images inline
using the best supported protocol, and degrades cleanly to structured JSON
metadata in CI, pipes, and agent environments. Graphics never leak into a pipe
unless an agent explicitly opts in via `AGENT_GRAPHICS`.

## Build

```sh
cargo build --release
```

## Commands

```sh
termview detect --json                      # explain capability detection
termview doctor                             # diagnostics and suggested fixes
termview metadata screenshot.png --json     # header-only metadata, no ANSI
termview is-image screenshot.png            # fast format check for wrappers
termview view screenshot.png                # render inline or emit metadata
termview preview --width 60 --height 20 a.png
termview render --to kitty screenshot.png > shot.apc
termview install-hooks --dry-run             # opt-in PowerShell/WSL hooks
termview uninstall-hooks                    # reversible rollback
```

Common overrides:

```sh
termview view --protocol halfblock screenshot.png
termview view --protocol kitty --force-graphics screenshot.png
termview view --ansi never screenshot.png    # accessible ASCII ramp
AGENT_GRAPHICS=kitty termview view screenshot.png
AGENT_GRAPHICS=kitty,metadata termview view --metadata-out meta.json screenshot.png
```

## Performance (release, Linux x86_64, 1280x720 PNG)

| Command | Average (10 runs) | Target |
|---|---:|---:|
| `detect --json` | ~2 ms | < 50 ms cold start |
| `metadata --json` | ~4 ms | < 10 ms |
| `render --to halfblock --width 80 --height 23` | ~81 ms | < 100 ms |
| `render --to kitty --width 80 --height 23` | ~89 ms | PNG pass-through < 50 ms for images already within the target box |

Binary size: ~2.1 MB stripped (target < 15 MB). Run `cargo bench` to reproduce.

## v0.1 scope

Detector, header-only JSON metadata, half-block, Kitty graphics (Kitty,
Ghostty, WezTerm, iTerm2, VS Code), opt-in PowerShell and WSL hooks, and agent
mode. Deferred to 0.2: Sixel, iTerm2 backend, tmux passthrough, cache,
Braille, 16-color fallback, and multi-shell hooks.

See [ROADMAP.md](ROADMAP.md) for development cycles and documentation:

- [Terminal matrix](docs/terminal-matrix.md)
- [Agent and CI protocol](docs/agent-protocol.md)
- [Shell hooks and rollback](docs/hooks.md)

## License

Dual-licensed under MIT or Apache-2.0, at your option.
