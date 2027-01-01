# crates/tessera-ui-macos/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Integration tests of the provider. Top-level targets are `native_views` and `native_loop` (both `harness = false`, `test = false`), `provider_core_values`, four single-file targets declared in `Cargo.toml`, and the autodiscovered `parity_fill_column` and `src_units`. Every subdirectory except `src_units/` holds modules that a target pulls in with `#[path]`, or the file of a single-file target.

## Key Files
| File | Description |
|---|---|
| `native_views.rs` | Runs windows-and-views cases one after another on the process main thread via `tessera_backend_test_support::runner::run_cases`, each in a child process. |
| `native_loop.rs` | Cases that own the `NSApplication` run loop (`appkit/`, `status_item/`, `undo/`). |
| `provider_core_values.rs` | Realizes the reference trees and compares live views with the core's decision functions. |
| `parity_fill_column.rs` | The `fill_column` of the preview dump reports only colours a button paints. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `a11y/` | Accessibility checks of the Preferences window |
| `appearance/` | Colour and spacing checks on live views |
| `appkit/` | Run-loop behavior of the provider's runtime adapter |
| `areas/` | The Areas and windows page |
| `common/` | Helpers shared by the native test targets |
| `dialogs/` | Secondary surfaces of the Preferences window |
| `escape/` | Escape in text boxes |
| `factory/` | Peer conformance of `AppKitFactory` |
| `hud/` | The HUD card |
| `layouts/` | The Layouts page |
| `narrow/` | The Preferences window at narrow widths |
| `notices/` | The notices of the Preferences window |
| `pages/` | Per-page checks of the Preferences window |
| `parity/` | Realized pages compared with the core's declaration |
| `parts/` | The probe |
| `permission/` | The permissions page |
| `provider/` | Core values and what VoiceOver hears, over the realized trees |
| `rows/` | Row updates and conformance |
| `rules/` | The Rules page and the rule editor |
| `shortcuts/` | The Shortcuts page |
| `sidebar/` | The Preferences sidebar |
| `src_units/` | The `src_units` test target: behaviour of the crate's modules through its public API, split out of `src/` |
| `status_item/` | The status item and tray menu |
| `undo/` | Cases `undo_live` and `macos_two_undo_keys` of `native_loop`: the Undo button and two presses of Command+Z put the gap back, over a real session with fake windows |
| `toast/` | The toast and failure band |
| `window/` | Preferences window behavior |

## For AI Agents

### Working In This Directory
- A new case is a module with `pub fn run` in the matching subdirectory, registered in `native_views.rs` or `native_loop.rs` through a `#[cfg(target_os = "macos")] #[path = ...] mod` entry. A single-file target in a subdirectory needs a `[[test]]` entry in `Cargo.toml`. Every harness-less test that builds an `AppKitRuntimeAdapter` calls `common::grant(&adapter)` before `configure_preferences`. A window, sheet or panel that a test hides is hidden with `common::make_invisible`, never with `setAlphaValue(0.0)` alone: a real click on it would reach the test and take the keyboard from the logged-in person, and the run fails. Never run bare binaries that ask for Accessibility. Tests check Tessera behavior only.
- `common/`: These modules are `mod`-ed by `native_views`, `native_loop` and `provider_core_values`; keep them free of test cases. Call `grant` rather than the real `AXIsProcessTrusted`. `run_cases` runs a case on the Mac of a person only when the program names it in its `windowless` list; every other case is `UNRUN` without `TESSERA_DISPOSABLE_DESKTOP=1`. Add a case to that list only when it orders no window, card, sheet or status item in, not even a transparent one, and run its sub-cases that do with `run_shown_case`. `TESSERA_ASSISTED_UI=1` also runs the audited cases of its `ASSISTED` list on a desktop in use, each window transparent; add a name only after reading its whole case.
- `factory/`: Position tolerance is `1` point and may not pass `PEER_TOLERANCE_CEILING`.
- `src_units/`: Run with `cargo nextest run --locked -p tessera-ui-macos --test src_units`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-macos` (cross-platform tests). Native cases: `cargo test -p tessera-ui-macos --test native_views -- <case> --exact`; runs that need Accessibility trust use the `app.tesseratiling.Smoke` bundle under `/tmp/tessera-mac-ax.lock` (see the crate charter). Single-file targets: `hud_accent_color`, `rule_editor_save`, `rows_conform`, `preferences_open_failures`, `provider_core_values`.

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-test-support`, `tessera-ui-macos`, `tessera-ui-platform-macos`, `tessera-core`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
