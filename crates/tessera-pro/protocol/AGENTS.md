# tessera-protocol

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

`tessera-protocol` is the wire contract between the `tessera-worker` client of the official build and the `tessera-layout-worker` subprocess. It defines the versioned JSON request and response types (`PROTOCOL_VERSION = 4`) and the sidecar framing both sides use, over the `tessera-frame` codec. It holds data shapes only. It does not validate values against domain bounds, convert wire types to `tessera-core` types, run scripts, or depend on any `tessera-*` crate except `tessera-frame`.

## Main files

| File | Responsibility |
|---|---|
| `Cargo.toml` | Manifest (`Elastic-2.0`, `publish = false`); declares the single `protocol` test target. |
| `src/lib.rs` | `PROTOCOL_VERSION`, crate lints, and the versioning rules. |
| `src/request.rs` | `LayoutRequest`, `LayoutOperation`, `LayoutChange`, and the geometry and identity DTOs. |
| `src/response.rs` | `LayoutResponse`, `JsFrame`, `LayoutProblem`, and `LayoutErrorCode`. |
| `src/frame.rs` | The sidecar helpers `read_sidecar_frame`, `write_sidecar_frame` and `SIDECAR_MAX_FRAME_BYTES`, over `tessera-frame`. |
| `tests/wire/` | Wire contract tests, one file per subject (`request.rs`, `response.rs`, `change.rs`, `identity.rs`). |
| `tests/frame.rs` | Sidecar framing tests. |

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Request, response and sidecar frame DTOs (see `src/AGENTS.md`) |
| `tests/` | The `protocol` test target: sidecar framing and wire contract (see `tests/AGENTS.md`) |

## 2. Owns

- **Key modules:**
  - `lib`: `PROTOCOL_VERSION` constant and versioning rules.
  - `frame`: the sidecar helpers `read_sidecar_frame` and `write_sidecar_frame`, and `SIDECAR_MAX_FRAME_BYTES`; the codec itself (`FrameLimits`, `FrameError`, `read_frame`, `write_frame`) lives in `tessera-frame`.
  - `request`: `LayoutRequest`, `LayoutOperation`, `LayoutChange`, `JsWindow`, `Frame`, `CoordinateSpace`, `Point`, `RationalScale`, `Rotation`, `ApplicationIdentity`, `WindowRole`, `UnconstrainedDimension`, and `MAX_WIRE_ENTRIES`.
  - `response`: `LayoutResponse`, `JsFrame`, `LayoutProblem`, and `LayoutErrorCode`.
- **Invariants:**
  - Enforces `#![forbid(unsafe_code)]` and `#![cfg_attr(not(test), deny(clippy::disallowed_methods))]`.
  - Uses `#[serde(deny_unknown_fields)]` on request and response envelopes so version or schema mismatches fail explicitly with `LayoutErrorCode::InvalidRequest` or `ProtocolVersion`.
  - Requires a `PROTOCOL_VERSION` bump whenever a field is removed, reinterpreted, or added as required.
- **Allowed dependencies:**
  - Workspace: `tessera-frame`.
  - External: `serde`, `serde_json`.

## 3. Must not

- Depend on any `tessera-*` crate except `tessera-frame`, async runtime (`tokio`), JS engine (`rquickjs`), OS crate (`libc`, `rustix`, `windows`, `objc2`), or GUI toolkit.
- Hold tiling policy, layout math, or domain bounds validation.
- Use any platform `cfg` attribute (this crate has zero exceptions; the reviewer checks this in the diff) or read `std::env`.

## 4. Error Model

- **Error types:**
  - `FrameError` (`tessera-frame`, variants `TooLarge`, `Empty`, `Header`, `Io`); the sidecar helpers map it to `io::Error`.
  - `LayoutProblem` and `LayoutErrorCode` (`src/response.rs`, serialized inside `LayoutResponse::error`).
- **Conversion rules:**
  - `tessera-worker` and IPC callers map `FrameError` and `LayoutProblem` into their own typed errors (`CustomLayoutError`, `BackendError`), which `tessera-pro` converts into `AppError`.
- **Bans:** Never define or return `AppError`, never return `Result<_, String>`, and never hand-write `Display` or `std::error::Error` for an error type; the reviewer checks this in the diff.

## 5. Where new code goes

| Change | Target location |
|---|---|
| New worker request or response DTO field | `crates/tessera-pro/protocol/src/request.rs` or `src/response.rs` (bump `PROTOCOL_VERSION` if breaking) |
| Length-prefixed byte framing rule | `crates/tessera-frame/src/lib.rs`; sidecar limits in `crates/tessera-pro/protocol/src/frame.rs` |
| Conversion between wire DTOs and `tessera-core` types | `crates/tessera-pro/worker/src/mapping.rs` and `crates/tessera-pro/worker/src/geometry.rs` |
| Validation of script outputs against domain bounds | `crates/tessera-pro/worker/src/engine/validate.rs` |
| Tiling layout math or window rules | `crates/tessera-core` |

## 6. Testing & Focal Command

- Write wire contract tests in `crates/tessera-pro/protocol/tests/` covering JSON serialization round-trips, `deny_unknown_fields` rejection, and missing required fields. Wire tests live in `tests/wire/{request,response,change,identity}.rs` (one file per subject, shared helpers in `tests/wire/main.rs`); sidecar framing tests live in `tests/frame.rs`. Keep one test per (type, rule) pair.
- Do not write tautology tests that assert the number in `PROTOCOL_VERSION` or echo serde derive macros without testing wire rules.
- Test only Tessera application behaviour. Never touch the filesystem, spawn processes, or check host OS state.
- **Focal command:** `cargo nextest run --locked -p tessera-protocol`.

## 7. Known deviations

- `request.rs` redeclares `ApplicationIdentity`, `WindowRole`, `Point`, `RationalScale`, `Rotation`, and `CoordinateSpace`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
