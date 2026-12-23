# crates/tessera-ui-adwaita/tests/preferences

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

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
| `about/` | About identity card tests (see `about/AGENTS.md`) |
| `layouts/` | Layouts page (see `layouts/AGENTS.md`) |
| `reload/` | Rebuild flows (see `reload/AGENTS.md`) |
| `rules/` | Rules page and editor (see `rules/AGENTS.md`) |
| `shortcuts/` | Shortcuts page (see `shortcuts/AGENTS.md`) |
| `spacing/` | Spacing page (see `spacing/AGENTS.md`) |
| `tabs/` | Per-tab coverage (see `tabs/AGENTS.md`) |

## For AI Agents

### Working In This Directory
The layout of every swept page is checked by `parity` `probe::every_swept_page_keeps_the_layout_invariants`. The module docs in some files name older command lines; the target is `--test preferences`, filtered by module path (for example `layouts::`).

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test preferences --run-ignored only --test-threads 1`.

## Dependencies

### Internal
`tessera-ui::preferences`, `tessera-ui-gtk`, `tessera-settings`, `tessera-core`.

### External
`gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
