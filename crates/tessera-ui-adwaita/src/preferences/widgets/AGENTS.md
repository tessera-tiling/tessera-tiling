# crates/tessera-ui-adwaita/src/preferences/widgets

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The libadwaita widgets of the preferences window over GObject by name: dialogs, helpers and the tree walker behind the frames `../../preferences.rs` gives the `GtkLook` seam. Rows are the peers in `src/peers.rs`.

## Key Files
| File | Description |
|---|---|
| `dialogs.rs` | `AdwDialog` rule editor and `AdwAlertDialog` questions (consent, layout reset); `AdwDialogHandle`. |
| `helpers.rs` | Registered-type lookup by name, `preferences_page`, `preferences_group`, toast helper. |
| `walker.rs` | `find`, `find_where` and the test-only `walk` over the widget tree. |
| `tests.rs` | Widget-level tests of the look. |

## For AI Agents

### Working In This Directory
Charter rules apply (`../AGENTS.md`): no new literal size, colour, font or icon, no branch for one page or control id, no duplicated `tessera-ui` tables or texts. A declaration an `AdwDialog` cannot honour is answered with a typed error rather than approximated.

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --lib preferences::widgets --run-ignored only`

## Dependencies

### Internal
`tessera-ui` (`preferences::pages::dialogs`, `toolkit::layout`, `toolkit::component`), `tessera-ui-gtk` (`PageFrame`, `DialogHost`, `GroupFrame`), `crate::platform::loader::Adw`.

### External
`gtk4`, `glib`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
