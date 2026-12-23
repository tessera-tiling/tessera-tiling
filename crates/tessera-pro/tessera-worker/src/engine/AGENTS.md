# crates/tessera-pro/tessera-worker/src/engine

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The QuickJS pieces behind `LayoutEngine` (`../engine.rs`): the JavaScript prelude, the sandboxed runtime and context, and the validation of what crosses the trust boundary. Compiled only with the `sidecar` feature.

## Key Files
| File | Description |
|---|---|
| `prelude.js` | Script run before user code (included by `sandbox.rs` with `include_str!`); defines the frozen `console` and the sandbox globals. |
| `sandbox.rs` | One live runtime and context, memory/stack/time limits, and the bridge calls into the script. |
| `validate.rs` | Checks on the request before it reaches JavaScript and on the script's return value before it reaches the host. |

## For AI Agents

### Working In This Directory
- Register no module loader, filesystem, process or network API in the QuickJS context (charter "Must not").
- Keep request and result limits symmetric: `tests/engine/boundaries.rs` checks both sides of each limit.
- This is the only place `rquickjs` is used.

### Testing Requirements
`cargo nextest run --locked -p tessera-worker --test engine` (add a module name after `--`, for example `boundaries`, `sandbox_contract`, `memory`, `timeout`).

### Common Patterns
`//!` module docs state the trust boundary; failures map to `LayoutErrorCode` values.

## Dependencies

### Internal
`tessera-core` (`geometry::Rect`), `tessera-protocol` request and response types.

### External
`rquickjs`, `serde_json`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
