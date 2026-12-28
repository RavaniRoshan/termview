# termview

Cross-platform terminal image viewer and agent preview tool.

`termview` detects what the current terminal can display, renders images inline
using the best supported protocol, and degrades cleanly to structured JSON
metadata in CI, pipes, and agent environments. Graphics never leak into a pipe
unless an agent explicitly opts in via `AGENT_GRAPHICS`.

## Quick start

```sh
cargo build --release
termview detect --json
termview metadata screenshot.png --json
termview view screenshot.png
```

See [ROADMAP.md](ROADMAP.md) for development cycles and v0.1 scope, and `docs/`
for terminal, agent, and hook documentation.

## License

Dual-licensed under MIT or Apache-2.0, at your option.
