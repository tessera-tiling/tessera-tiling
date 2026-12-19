# crates/tessera-ui-platform-windows/vendor/windows-reactor-pre/src/test_support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Test doubles compiled in when the `test` feature or `cfg(test)` is on; `lib.rs` mounts `adapter.rs` and `work.rs` as the `adapter` and `work` modules through `#[path]`.

## Key Files
| File | Description |
|---|---|
| `adapter.rs`, `work.rs` | Test adapter and work queue |
| `component.rs`, `reconcile.rs`, `reference.rs` | `impl` blocks exposing internals to tests |

## Subdirectories
| Directory | Purpose |
|---|---|
| `native/` | Native-layer test support (see `native/AGENTS.md`) |

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
