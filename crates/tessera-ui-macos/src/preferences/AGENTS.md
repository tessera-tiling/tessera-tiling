# crates/tessera-ui-macos/src/preferences

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Preferences window of the AppKit provider: window construction, navigation (sidebar search), the per-page bodies, layout pictures, native widgets, the Accessibility permission panel, toasts and the colour palette.

## Key Files
| File | Description |
|---|---|
| `window.rs` | Native Preferences window: sidebar mirroring the `tessera-ui` section table, detail pane, permissions page. |
| `render.rs`, `render/sheets.rs` | `PageView`: the page realized with `AppKitFactory` peers; its dialogs and sheets. |
| `navigation.rs` | The borderless search-hit list hung under the search box as the core's `hung_rect` says, one flat button per hit. |
| `pages.rs` | `top`: the one place a page asks for its view. |
| `pictures.rs` | Layout and spacing previews, drawn from the `tessera_ui::preview` plan. |
| `permission.rs` | Accessibility permission model and panel. |
| `toast.rs` | Toast and failed-save band realized from the core's notice state. |
| `style.rs` | Semantic colour palette for AppKit surfaces. |
| `widgets.rs` | Native controls of the Preferences and consent windows. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `pages/` | Per-section page bodies (see `pages/AGENTS.md`) |
| `permission/` | Accessibility permission model and view (see `permission/AGENTS.md`) |
| `pictures/` | Mouse diagram view and picture tests (see `pictures/AGENTS.md`) |
| `widgets/` | Native control wrappers and layout helpers (see `widgets/AGENTS.md`) |
| `window/` | Window build, present, rebuild, plan (see `window/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`. `tessera-ui` owns sections, page trees, text keys and state; code here only realizes them. `rows.rs` in `widgets/` holds no AppKit types so the control-to-`PreferencesChange` path runs on any host.

### Testing Requirements
The native cases in `tests/` listed in `native_views`. `cargo nextest run --locked -p tessera-ui-macos` (cross-platform tests). Native cases: `cargo test -p tessera-ui-macos --test native_views -- <case> --exact`; runs that need Accessibility trust use the `app.tesseratiling.Smoke` bundle under `/tmp/tessera-mac-ax.lock` (see the crate charter).

## Dependencies

### Internal
`tessera-ui` (`preferences::pages`, `SECTIONS`, `NoticesState`), `tessera-ui-platform-macos`, `tessera-ui-tables`, `tessera-i18n`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`, `block2`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
