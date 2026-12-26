# crates/tessera-ui-adwaita/tests/preferences

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The `preferences` test target: the libadwaita Preferences window, section by section. `main.rs` includes `../support/preferences.rs`, `../support/child.rs` and `../common/mod.rs`, and `mod`s every file and subdirectory below.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root and the `application(name)` helper. |
| `about.rs, application.rs, areas.rs, areas_output_tabs.rs, debug_section_parity.rs, error_banner.rs, integration_group.rs, language.rs, mouse_diagrams.rs, overlay_rows_hidden.rs, percent_entry_escape.rs, saved_toast.rs, workspace_controls.rs` | One page or behaviour each. |
| `combo_popover.rs` | An open dropdown stays inside its row and pads its items. |
| `combo_value_width.rs` | A dropdown is as wide as the value it shows. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `about/` | The About identity card and Session card: each environment fact shows the text the core tree gives it, in the declared order |
| `layouts/` | The Layouts page: gallery of layouts in the cycle, preview, where-to-use |
| `reload/` | Reload flows: focus that survives a rebuild and a window replaced by one of the same model |
| `rules/` | The Rules page in a real window: switch, edit/remove buttons, "New rule", editor layer, default radios, feedback band |
| `shortcuts/` | The Shortcuts page in a real window: filter, recorder, "More options" row, base-combination toggle |
| `spacing/` | The Spacing page: gap between windows, screen edges, usable area, title bars; one distance edits four edges, per-side values are shown read-only |
| `tabs/` | Per-tab coverage of the Preferences window (debug, decorations, layout groups, look choice, ordering, refused choices, Shortcuts "All") |

## For AI Agents

### Working In This Directory
- The layout of every swept page is checked by `parity` `probe::every_swept_page_keeps_the_layout_invariants`. The module docs in some files name older command lines; the target is `--test preferences`, filtered by module path (for example `layouts::`).
- `layouts/`: The reset confirmation check is a separate `[[test]]` target, `../reset_layouts_confirmation.rs`; run it with `--test reset_layouts_confirmation`.
- `rules/`: Order, sentences and tester verdicts are tested in `tessera-ui`, not here. `editor/`: Module of `preferences::rules`; `mod.rs` starts with `use super::*`.
- `shortcuts/`: Groups, order and refusal text are tested in `tessera-ui`, not here.

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test preferences --run-ignored only --test-threads 1`.

## Dependencies

### Internal
`tessera-ui::preferences`, `tessera-ui-gtk-toolkit`, `tessera-settings`, `tessera-core`.

### External
`gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
