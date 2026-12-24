# crates/tessera-ui-macos/src/preferences/widgets

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The native `objc2-app-kit` controls and layout helpers of the Preferences and consent windows.

## Key Files
| File | Description |
|---|---|
| `controls.rs` | Labels, buttons, switches, pop-ups, text boxes wired to Rust closures (`PrefsAction`, `PrefsFieldDelegate`, `Wired`). |
| `controls/field.rs`, `controls/popup.rs` | Text fields with their delegate, and pop-up buttons. |
| `rows.rs` | What a row draws and how a native event maps to `PreferencesChange`; holds no AppKit types. |
| `layout.rs` | Anchor-based placement of columns and rows. |
| `column.rs` | Vertical column of views for custom bodies. |
| `stack.rs` | Collapsing vertical stack and check/radio state. |
| `surface.rs` | Page and card colours; card and panel on `NSBox`. |
| `scroll.rs` | `NSScrollView` page container. |
| `sidebar.rs` | Source list, data source and delegate. |
| `sidebar/cell.rs` | The cell of a sidebar row. |
| `search.rs` | Search box surface. |
| `fold.rs` | Fold row of the About page. |
| `focus_ring.rs` | Keyboard focus ring in the core's `Focus` colour. |
| `motion.rs` | Reduce-motion query. |
| `window.rs` | `Window`, its delegate and accessibility setters. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `window/` | Dialog content view, opening a dialog, the split view (see `window/AGENTS.md`) |
| `controls/` | The parts of `controls.rs`, the controls wired to Rust closures |

## For AI Agents

### Working In This Directory
Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`. Use the `rows.rs` split: keep AppKit types out of it.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-macos` (cross-platform and golden tests). Native cases: `cargo test -p tessera-ui-macos --test native_views -- <case> --exact`; runs that need Accessibility trust use the `app.tesseratiling.Smoke` bundle under `/tmp/tessera-mac-ax.lock` (see the crate charter).

## Dependencies

### Internal
`tessera-ui`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`, `block2`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
