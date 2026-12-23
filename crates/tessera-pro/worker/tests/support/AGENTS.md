# crates/tessera-pro/tessera-worker/tests/support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Fixtures shared by the `engine`, `service` and `sandbox` test binaries. Not a test target: each binary includes the files it needs with `#[path = "../support/<file>.rs"]`.

## Key Files
| File | Description |
|---|---|
| `builders.rs` | `window`, `window_at`, `window_100x100`, `screen_of` and other wire `JsWindow`/`Frame` builders. |
| `request.rs` | `make_eval_request` and request helpers; documents that deadlines are generous unless the timeout is the subject. |
| `service.rs` | `service()`: a `CustomLayoutService` over the real `tessera-layout-worker` binary. |

## For AI Agents

### Working In This Directory
Include a helper only from the binaries that use it so `allow(dead_code)` is never needed. Do not add a `tests/support.rs` target.

### Testing Requirements
No own target; exercised through `cargo nextest run --locked -p tessera-worker`.

### Common Patterns
Plain `pub fn` builders with no state.

## Dependencies

### Internal
`tessera-protocol`, `tessera-core`, `tessera-worker`.

### External
`serde_json`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
