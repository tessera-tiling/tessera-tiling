# crates/tessera-ui-macos/tests/appearance

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Colour and spacing checks on live views.

## Key Files
| File | Description |
|---|---|
| `mouse_diagram_color.rs` | Mouse-page pictures use the scheme accent. |
| `preview_accent.rs` | Layout pictures of the Layouts page take the accent in force, also after it changes. |
| `preferences_spacing.rs, preferences_spacing_support.rs` | Spacing of pages measured on live AppKit views. |
| `spacing_rects.rs` | Spacing picture windows follow the shared model. |
| `spacing_units_fit.rs` | Spacing page at minimum content size. |
| `units_column.rs` | Typed numbers and units line up in one column. |
| `chip_fill_appearance.rs` | An off chip has round ends and takes the inset colour of the window appearance, also after a theme change. |
| `chip_radius_and_tag_ink.rs` | Corner radius of a map monitor, ink of muted and plain tags, and the key-cap veil in each appearance. |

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
