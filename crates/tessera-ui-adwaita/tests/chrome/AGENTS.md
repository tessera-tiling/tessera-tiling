# crates/tessera-ui-adwaita/tests/chrome

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The libadwaita window chrome at several widths and states: header, fold, narrow and wide minimums, dialogs, error banner, saved toast, secondary surfaces.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; includes `../support/chrome.rs`. |
| `appearance.rs, header.rs, verdict_role.rs, matrix.rs` | Look, header and role checks. |
| `fixed_width.rs, responsive_widths.rs, narrow_layout.rs, narrow_minimum.rs, narrow_no_truncation.rs, wide_minimum.rs, search_layout.rs, gallery_grid.rs` | Width and layout behaviour. |
| `fold_height.rs, fold_open.rs, rejection_opens_fold.rs, not_above.rs` | Fold behaviour. |
| `dialog_closed_once.rs, dialog_escape.rs, error_banner.rs, saved_toast.rs, secondary_surfaces.rs, baseline_warnings.rs` | Dialogs, banner, toast, GTK warnings. |
| `accent_row.rs` | The Accent color and "Show notices in" rows read as the rows beside them. |
| `custom_card.rs` | The Custom layouts card: titles, filled controls, one title inset. |
| `cycle_separators.rs` | A separator stands between the rows of the layout cycle. |
| `fold_header.rs` | A fold header reads as a row of its list, with its divider. |
| `row_padding.rs` | Every list row keeps the core row padding, also with wrapped text. |
| `row_titles.rs` | Row titles of Shortcuts, Mouse and Layouts have the core size and weight. |
| `section_heading.rs` | Section headings share one bold weight and size. |
| `shortcuts_search_width.rs` | The Shortcuts search field fills the content column. |
| `slider_accent.rs` | A slider fills with the accent of a checked switch. |
| `work_area_height.rs` | The window takes its height back when a panel that cut the work area leaves. |
| `preferences_adaptive_width.rs, tab_pages_release.rs` | Own targets `preferences_adaptive_width` and `preferences_tab_pages_release` (single process; see `Cargo.toml`). |

## For AI Agents

### Working In This Directory
Test target `chrome`: `main.rs` `mod`s each file and includes `../support/chrome.rs`. Add a new test as a file plus a `mod` line in `main.rs`. `preferences_adaptive_width.rs` and `tab_pages_release.rs` are separate `[[test]]` targets, not `mod`s of `main.rs`; the latter counts process-wide theme listeners, so it must stay alone in its process.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-adwaita --test chrome` lists them; Live-session tests are `#[ignore]`d and need a private X server and session bus: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test chrome --run-ignored only --test-threads 1`.

## Dependencies

### Internal
`tessera-ui-linux-test-support` (`adwaita`), `tessera-ui`, `tessera-ui-gtk`.

### External
`gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
