# crates/tessera-ui-macos/tests/a11y

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Accessibility checks of the Preferences window.

## Key Files
| File | Description |
|---|---|
| `decorative_images_ax.rs` | Decorative images are hidden from accessibility. |
| `focus_ring_contrast.rs` | The focus ring is the core's `Focus` colour. |
| `headings_ax.rs` | Headings carry accessibility heading levels. |
| `permission_description_fits.rs` | The permission description wraps inside the page. |
| `permission_pill_announces.rs` | The status line announces state changes to VoiceOver. |
| `radio_group_ax.rs` | Rules/Agents radios form one radio group. |
| `sidebar_no_focus_ring.rs` | The focused sidebar draws no ring around the list; a focused button still does. |

## For AI Agents

### Working In This Directory
Each file is a case module with `pub fn run`, pulled in by a top-level test target through `#[path]`; Cargo does not discover it on its own. A new case is added to the target's list. Tests check Tessera behavior only (not CI, scripts, docs text or host hardware). A test that builds an `AppKitRuntimeAdapter` calls `common::grant(&adapter)` before `configure_preferences`.

### Testing Requirements
Target: `native_views` (`tests/native_views.rs`, `harness = false`, `test = false`). Run one case: `cargo test -p tessera-ui-macos --test native_views -- <case> --exact` (macOS, logged-in GUI session; Accessibility runs under the `app.tesseratiling.Smoke` bundle).

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-test-support`, `tessera-ui-macos`, `tessera-core`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
