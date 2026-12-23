# crates/tessera-ui-gtk-toolkit/tests/peer_factory

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The GTK factory realizes every node kind of the reference trees as the native control GTK has for it; a second realization changes those peers instead of building new ones; the translation table answers every semantic name.

## Key Files
| File | Description |
|---|---|
| ``main.rs`` | Test target root; declares the modules. |
| ``app_glyph.rs`, `own_app_icon.rs`` | Application glyph and icon. |
| ``overlays.rs`, `owner_hide.rs`` | Overlays and owner hiding. |
| ``peer_span_compact.rs`, `scrolling_list_compact_cap.rs`, `spacing_row.rs`, `split_columns.rs`` | Span, list cap, spacing and column layout. |
| ``slider_wheel.rs`` | Slider wheel behaviour. |
| ``box_only_number.rs`` | A number with its own caption keeps its accessible name on update. |
| ``button_one_line.rs`` | A button beside a tall text keeps its label on one line. |
| ``form_row_group.rs`` | A group that is a card row has the hairline and padding of a row. |
| ``help_limit.rs`` | Long row help wraps at its character limit and Tab passes it. |
| ``row_columns.rs`` | Rows with the same `Columns` line up. |
| ``symbol_glyph.rs`` | A diagram with no grid draws the glyph of its symbol. |
| ``text_edits.rs`` | A text field reports an edit only when its text changes. |

## For AI Agents

### Working In This Directory
- Add a new file as a `mod` line in `main.rs`; one test target, one `mod` per area.
- Tests open real windows, so run them only under a private X server and session bus. Assert on behaviour, not source text or CSS class names alone.

### Testing Requirements
Test target: `tests/peer_factory/main.rs` (it `mod`s every file here).
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test peer_factory`

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
