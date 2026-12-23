# crates/tessera-pro/tessera-protocol/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Tests of the wire contract. `Cargo.toml` sets `autotests = false`; the only target is `protocol` (`tests/protocol.rs`), which includes `frame.rs` and `wire/main.rs` by `#[path]`.

## Key Files
| File | Description |
|---|---|
| `protocol.rs` | Test target; declares `frame` and `wire`. |
| `frame.rs` | Sidecar frame contract: 4 MiB limit, no empty frames, `io::Error` mapping. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `wire/` | Wire contract tests, one file per subject (see `wire/AGENTS.md`) |

## For AI Agents

### Working In This Directory
A new file must be declared in `protocol.rs` (or `wire/main.rs`) or it never runs. No filesystem, processes or host state.

### Testing Requirements
`cargo nextest run --locked -p tessera-protocol --test protocol`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
