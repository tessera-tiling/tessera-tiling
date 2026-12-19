# crates/tessera-ui-gtk-toolkit/examples/support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
GTK mechanics shared by the capture previews. Example-only: the `tessera-ui-gtk-toolkit` and `tessera-ui-adwaita` previews include these files through `#[path]`, so no new crate is needed.

## Key Files
| File | Description |
|---|---|
| `preferences_state_driver.rs` | Which state of the core capture table a run asks for, and how its steps press, flip, choose and type in the real widgets. Finds the sheet a state opens so the preview never photographs the window instead. |
| `preferences_measure.rs` | `dump`: writes the widget geometry, computed text colour and rendered samples of a window to a JSON file. |
| `preview_config.rs` | The environment contract of the previews: `from_env()` owns every `std::env` read, `from_map()` is the test seam. |

## For AI Agents

### Working In This Directory
- Keep env reads in `preview_config.rs` (`from_env()`); other files take the value.
- These files are compiled into more than one example crate; a change must keep every includer building.
- Each preview keeps its own provider setup, model fixture and output; do not move those here.

### Testing Requirements
- `cargo build -p tessera-ui-gtk-toolkit --examples`; the libadwaita includer builds through `tessera-ui-adwaita`.

## Dependencies

### Internal
- `tessera_ui::preferences::capture` (the state table).

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
