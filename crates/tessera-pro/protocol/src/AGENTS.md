# crates/tessera-pro/protocol/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The versioned wire DTOs between the `tessera-worker` client and the layout worker sidecar, and the sidecar framing over the `tessera-frame` codec. Data shapes only.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | `PROTOCOL_VERSION`, lint gates and the versioning rules. |
| `request.rs` | `LayoutRequest`, `LayoutOperation`, `LayoutChange`, `JsWindow`, `Frame` and geometry/identity DTOs. |
| `response.rs` | `LayoutResponse`, `JsFrame`, `LayoutProblem`, `LayoutErrorCode`. |
| `frame.rs` | `read_sidecar_frame`, `write_sidecar_frame`, `SIDECAR_MAX_FRAME_BYTES`. |

## For AI Agents

### Working In This Directory
- Bump `PROTOCOL_VERSION` when a field is removed, reinterpreted or added as required.
- Keep `#[serde(deny_unknown_fields)]` on envelopes; no tiling policy, bounds validation, platform `cfg` or `std::env`.
- Do not depend on any `tessera-*` crate but `tessera-frame`.

### Testing Requirements
`cargo nextest run --locked -p tessera-protocol`.

### Common Patterns
Serde derive DTOs; frame helpers map `FrameError` to `io::Error`.

## Dependencies

### Internal
`tessera-frame`.

### External
`serde`, `serde_json`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
