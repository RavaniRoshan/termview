# Agent and CI contract

`termview` treats stdout as an API: either pure JSON metadata or a pure graphics
stream, never both and never mixed with diagnostics. Warnings and verbose logs
go to stderr.

## JSON schema (version 1.0)

Every report object contains all of these top-level fields (nullable where
unknown):

- `schema_version` (`"1.0"`)
- `tool` (`{ name, version }`)
- `ok` (`bool`)
- `error` (`null` or `{ code, message, detail? }`)
- `source` (`null` or `{ path, format, bytes }`)
- `image` (`null` or `{ width, height, animated, frames, has_alpha, orientation }`)
- `terminal` (`{ is_tty, is_ci, is_wsl, name, protocol, confidence, reason, signals }`)
- `render` (`{ mode, protocol, width_cells, height_cells, bytes_written }`)
- `warnings` (`string[]`)
- `overrides` (`string[]`)
- `timing_ms` (present only with `--timing`)

`terminal.reason` is a closed enum: `explicit_disable`, `env_disable`,
`explicit_metadata`, `explicit_protocol`, `env_protocol`, `agent_graphics`,
`non_tty_without_agent_graphics`, `ci_without_force_graphics`,
`tmux_conservative`, `terminal_signal`, `generic_fallback`.

Metadata is header-only: pixel data is never decoded in `metadata`,
`is-image`, or non-TTY `view`. Fields that cannot be determined safely from a
bounded header scan (`animated`, `frames`, `has_alpha`, `orientation`) are
`null`.

### Multiple paths

`metadata a.png b.png` and non-TTY `view a.png b.png` emit a JSON array with
one report per path, in argument order, and exit with the highest-priority
failure code of any individual path. Single-path invocations emit one object.

### Errors in JSON mode

When a command fails with `--json`, stdout contains one `Report` with
`ok: false` and a populated `error` object; stderr also gets the sanitized
message. Commands that already emitted a batch report return its exit code
without printing a second JSON object.

## `AGENT_GRAPHICS`

`AGENT_GRAPHICS` is a convention from the third-party `kitty-graphics-agent`
plugin (https://github.com/remorses/kitty-graphics-agent). Comma-separated
tokens are accepted.

- `AGENT_GRAPHICS=kitty` with piped stdout emits a Kitty graphics stream
  (`ESC _ G ... ESC \`) carrying a base64-encoded PNG in ≤4096-byte APC chunks.
  This takes precedence over `CI` suppression.
- `AGENT_GRAPHICS=metadata` emits JSON.
- `AGENT_GRAPHICS=kitty,metadata` emits Kitty graphics on stdout; add
  `--metadata-out <path>` to receive the JSON sidecar.
- `--agent=kitty` and `--agent=metadata` are explicit CLI equivalents.

Agent graphics are downscaled so the total emitted stream stays within
`--max-agent-bytes` (default 2 MiB) and `--max-output-bytes` (default 8 MiB).
Warnings describing downscaling go to stderr.

## Artifact mode

`termview render --to kitty image.png > image.apc` bypasses CI/TTY capability
detection and emits raw protocol bytes. It never writes JSON to stdout.
`--width`/`--height` make the artifact deterministic; `--emit-png` writes the
resized PNG separately.

## Exit codes

| Code | Meaning |
|---:|---|
| 0 | Success, including metadata-only fallback |
| 2 | Invalid usage or conflicting flags |
| 3 | Unsupported image format |
| 4 | Image decode or validation failure |
| 5 | Render/encode failure |
| 6 | I/O failure |
| 7 | Resource limit exceeded |
| 8 | Reserved (future security violation class) |
| 9 | Forced protocol unavailable in this build |
| 10 | Internal error |
