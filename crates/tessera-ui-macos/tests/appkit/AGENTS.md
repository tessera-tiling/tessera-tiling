# crates/tessera-ui-macos/tests/appkit

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Run-loop behavior of the provider's runtime adapter.

## Key Files
| File | Description |
|---|---|
| `appkit_loop_readable.rs` | A wake trigger fires its callback once per drained post. |
| `appkit_loop_timer.rs` | `once_after` fires and `quit` makes `run` return. |

## For AI Agents

### Working In This Directory
Each file is a case module with `pub fn run`, pulled in by a top-level test target through `#[path]`; Cargo does not discover it on its own. A new case is added to the target's list. Tests check Tessera behavior only (not CI, scripts, docs text or host hardware). A test that builds an `AppKitRuntimeAdapter` calls `common::grant(&adapter)` before `configure_preferences`.

### Testing Requirements
Target: `native_loop` (`tests/native_loop.rs`, `harness = false`, `test = false`). `cargo test -p tessera-ui-macos --test native_loop -- <case> --exact` (macOS GUI session).

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-test-support`, `tessera-ui-macos`, `tessera-core`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
