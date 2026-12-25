# crates/tessera-ui-macos/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Integration tests of the provider. Top-level targets are `native_views` and `native_loop` (both `harness = false`, `test = false`), `provider_core_values`, four single-file targets declared in `Cargo.toml`, and the autodiscovered `parity_fill_column` and `src_units`. Every subdirectory except `src_units/` holds modules that a target pulls in with `#[path]`, or the file of a single-file target.

## Key Files
| File | Description |
|---|---|
| `native_views.rs` | Runs windows-and-views cases one after another on the process main thread via `tessera_backend_test_support::runner::run_cases`, each in a child process. |
| `native_loop.rs` | Cases that own the `NSApplication` run loop (`appkit/`, three `status_item/` cases). |
| `provider_core_values.rs` | Realizes the reference trees and compares live views with the core's decision functions. |
| `parity_fill_column.rs` | The `fill_column` of the preview dump reports only colours a button paints. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `a11y/` | Accessibility checks (see `a11y/AGENTS.md`) |
| `appearance/` | Colours and spacing (see `appearance/AGENTS.md`) |
| `appkit/` | Run-loop timer and readable (see `appkit/AGENTS.md`) |
| `areas/` | Areas page live refresh (see `areas/AGENTS.md`) |
| `common/` | Shared helpers (see `common/AGENTS.md`) |
| `dialogs/` | Secondary surfaces (see `dialogs/AGENTS.md`) |
| `escape/` | Escape in text boxes (see `escape/AGENTS.md`) |
| `factory/` | Peer conformance (see `factory/AGENTS.md`) |
| `hud/` | HUD card (see `hud/AGENTS.md`) |
| `layouts/` | Layouts page (see `layouts/AGENTS.md`) |
| `narrow/` | Narrow window (see `narrow/AGENTS.md`) |
| `notices/` | Notices (see `notices/AGENTS.md`) |
| `pages/` | Per-page checks (see `pages/AGENTS.md`) |
| `parity/` | Parity with the core tree (see `parity/AGENTS.md`) |
| `parts/` | Probe (see `parts/AGENTS.md`) |
| `permission/` | Permission page (see `permission/AGENTS.md`) |
| `rows/` | Row updates and conformance (see `rows/AGENTS.md`) |
| `rules/` | Rules page and editor (see `rules/AGENTS.md`) |
| `shortcuts/` | Shortcuts page (see `shortcuts/AGENTS.md`) |
| `sidebar/` | Sidebar (see `sidebar/AGENTS.md`) |
| `src_units/` | Public-API behaviour of the `src/` modules (see `src_units/AGENTS.md`) |
| `status_item/` | Status item and tray menu (see `status_item/AGENTS.md`) |
| `undo/` | Cases `undo_live` and `macos_two_undo_keys` of `native_loop`: the Undo button and two presses of Command+Z put the gap back, over a real session with fake windows |
| `toast/` | Toast and failure band (see `toast/AGENTS.md`) |
| `window/` | Preferences window behavior (see `window/AGENTS.md`) |

## For AI Agents

### Working In This Directory
A new case is a module with `pub fn run` in the matching subdirectory, registered in `native_views.rs` or `native_loop.rs` through a `#[cfg(target_os = "macos")] #[path = ...] mod` entry. A single-file target in a subdirectory needs a `[[test]]` entry in `Cargo.toml`. Every harness-less test that builds an `AppKitRuntimeAdapter` calls `common::grant(&adapter)` before `configure_preferences`. A window, sheet or panel that a test hides is hidden with `common::make_invisible`, never with `setAlphaValue(0.0)` alone: a real click on it would reach the test and take the keyboard from the logged-in person, and the run fails. Never run bare binaries that ask for Accessibility. Tests check Tessera behavior only.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-macos` (cross-platform tests). Native cases: `cargo test -p tessera-ui-macos --test native_views -- <case> --exact`; runs that need Accessibility trust use the `app.tesseratiling.Smoke` bundle under `/tmp/tessera-mac-ax.lock` (see the crate charter). Single-file targets: `hud_accent_color`, `rule_editor_save`, `rows_conform`, `preferences_open_failures`, `provider_core_values`.

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-test-support`, `tessera-ui-macos`, `tessera-ui-platform-macos`, `tessera-core`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
