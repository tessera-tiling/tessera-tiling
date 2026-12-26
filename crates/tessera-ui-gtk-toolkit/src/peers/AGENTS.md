# crates/tessera-ui-gtk-toolkit/src/peers

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The GTK realizer of the neutral node tree. `GtkFactory` makes one native peer per node; peers keep only what the tree cannot hold (focus, scroll, an open dialog, a chord in progress). Containers take axis, alignment, gap and padding from their hints, and `GnomeHig` from `tessera-ui-tables` turns each semantic name into a native value.

## Key Files
| File | Description |
|---|---|
| `factory.rs` | `GtkFactory`: the native control of each node kind (switch, drop-down, spin button, check button, entry) and the peer around it. Kinds GTK lacks keep the honest answer of their peer (tray, notifier from `tessera-ui-platform-freedesktop`). |
| `factory/` | The parts of `GtkFactory`: `containers.rs`, `controls.rs`, `number.rs`, `content.rs`, `surfaces.rs` realize each kind; `adopt.rs`, `control.rs` (+ `control/mark.rs`), `view.rs` hold what every peer shares; `layout.rs`, `board.rs`, `build.rs`, `glyph.rs`, `style.rs` build the widgets and CSS. |
| `flow_widget.rs` | `FlowWidget`: the container that lays a flow out along one axis with the size rules of the core. |
| `host.rs`, `host/layout.rs` | `Host`: the native container of a peer, how it adds, moves and lays out its children. |
| `slots.rs` | The slots of a shell and the surface a peer lives on. |
| `text_sink.rs` | `TextSink`: where the text of a node goes; fold parts, list and tab stops. |
| `peer_core.rs` | `Core`: what every peer shares (node, value, update, move, removal). |
| `look.rs` | Verdict classes, text scale, the look table and launcher icons. |
| `recorder/keys.rs` | GTK key events in the neutral shortcut grammar. |
| `hud.rs` | `GtkHudWindow` and the HUD nodes (`line`, `thumbnail`), realized with the same peers as Preferences. |
| `inline_flow.rs` | Layout manager for a wrapping group (`FLOWING` class); carries a `Native-Check` for `GtkFlowBox`. |
| `least_width.rs` | The least width a board card asks for; carries a `Native-Check` for `GtkFlowBox`. |
| `recorder.rs` | `GtkRecorder`: the shortcut recorder peer; keys of a recording stay here until they become one `Edit::Text`. |
| `row_columns.rs` | Layout manager that gives every row of a table the same title column and equal shares for its parts. |
| `tests.rs` | Unit tests: the horizontal flow with compact stacking, and the value label of a stepper. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `host/` | `layout.rs`: how a host lays out its children |
| `recorder/` | Parts of the shortcut recorder peer (`recorder.rs`) |

## For AI Agents

### Working In This Directory
- No number of design lives here: sizes, spacing and colours come from the node hints and the drawn values of `tessera-ui`.
- A peer holds only widget-local state; the core decides what a change means.
- A new custom layout or drawn widget needs a `Native-Check`/`Repo-Check` record in its `//!` header, as in `inline_flow.rs` and `least_width.rs`.
- `recorder/`: The display tests are `#[ignore]`d. Run the unit tests under a private X server: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --lib --run-ignored all`.

### Testing Requirements
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test peer_factory`
- Related targets: `--test probe`, `--test parity`, and `--test provider_core_values` in `tessera-ui-gtk` and `tessera-ui-adwaita`.

### Common Patterns
- `pub(super)` visibility for factory internals; `pub` only for types re-exported by the crate.

## Dependencies

### Internal
- `tessera-ui`, `tessera-ui-tables` (`GnomeHig`), `tessera-ui-platform-freedesktop`, `crate::preferences::widgets::common`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
