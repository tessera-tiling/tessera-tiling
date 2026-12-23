# crates/tessera-ui-qt/tests/qt_ui/window

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The Preferences window as a whole: sidebar, header, pages, shortcut rows and frame.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Module list |
| `peer_frames.rs` | Places of live QML items against `solve`; every swept page keeps the layout invariants |
| `sidebar.rs, header_pages.rs, navigation_common.rs, new_pages.rs, about_panel.rs, rules_window.rs, shortcuts.rs` | Navigation and pages |
| `frame.rs, chrome_parity.rs, spacing.rs, subtitle_gap.rs, window_icon.rs, text_catalog.rs` | Frame, chrome, spacing, icon and catalog text |
| `page_switch_scroll.rs` | A page switch shows the new page from its top |

## For AI Agents

### Working In This Directory
Register a new module in `mod.rs`. Modules run inside the single `qt_ui` process on the offscreen platform and use the shared helpers in `../../support/`.

### Testing Requirements
`env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui`

## Dependencies

### Internal
`../../support/`, `tessera-ui-qt` crate internals, `tessera-ui-test-support`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
