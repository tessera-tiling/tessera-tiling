# crates/tessera-ui-macos/tests/factory

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Peer conformance of `AppKitFactory`.

## Key Files
| File | Description |
|---|---|
| `peer_factory.rs, peer_factory_controls.rs, peer_factory_layout.rs, peer_factory_rows.rs, peer_factory_shell.rs` | Conformance cases: `assert_peers_conform::<AppKitProfile>` against the reference trees (controls, placement, rows, shell). |
| `peer_factory_support_1.rs, peer_factory_support_2.rs` | Helpers for the conformance cases. |
| `pages.rs` | The whole Preferences window of one section as the core declares it. |
| `harness.md` | Notes on the `harness = false` runner (main thread, window server). |

## For AI Agents

### Working In This Directory
Each file is a case module with `pub fn run`, pulled in by a top-level test target through `#[path]`; Cargo does not discover it on its own. A new case is added to the target's list. Tests check Tessera behavior only (not CI, scripts, docs text or host hardware). A test that builds an `AppKitRuntimeAdapter` calls `common::grant(&adapter)` before `configure_preferences`. Position tolerance is `1` point and may not pass `PEER_TOLERANCE_CEILING`.

### Testing Requirements
Target: `native_views` (`tests/native_views.rs`, `harness = false`, `test = false`). Run one case: `cargo test -p tessera-ui-macos --test native_views -- <case> --exact` (macOS, logged-in GUI session; Accessibility runs under the `app.tesseratiling.Smoke` bundle).

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-test-support`, `tessera-ui-macos`, `tessera-core`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
