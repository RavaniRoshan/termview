# Development cycles

Each cycle is a self-contained slice: builds clean, passes the test suite,
and is committed and pushed before the next one starts.

| Cycle | Slice | Exit criteria |
|---|---|---|
| 0 | Scaffolding, CLI surface, error/exit-code contract, CI | `cargo test` green; `--help`, `--version`, invalid usage exit 2 |
| 1 | Capability detector, suppression-first precedence, JSON schema, `detect`/`doctor` | Table-driven detection matrix + precedence tests, valid `detect --json` |
| 2 | Image pipeline: magic sniffing, header metadata, decode limits, resize, EXIF, `metadata`/`is-image` | Header-only metadata for all MVP formats, headless JSON with no ANSI, limit tests |
| 3 | Half-block renderer, geometry/color/fit, `view` command, stdout/stderr discipline | Recognizable image in Windows Terminal / VS Code / common Unix terminals, golden tests |
| 4 | Kitty renderer, chunking, agent contract (`AGENT_GRAPHICS`, `--agent`, `--metadata-out`), `render --to kitty` | Chunk golden tests, agent payload caps, headless agent mode tests |
| 5 | PowerShell/WSL hooks, docs, benchmarks, release verification | Opt-in reversible hooks, full suite + docs + release-profile size check |

## v0.1 scope

Detector, JSON metadata, half-block, Kitty graphics (Kitty, Ghostty, WezTerm,
iTerm2, VS Code), opt-in PowerShell and WSL hooks, agent mode. Deferred to
0.2: iTerm2 backend, Sixel, tmux passthrough, cache, Braille, 16-color
fallback, multi-shell hooks, and package-manager manifests.
