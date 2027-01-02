# crates/tessera-ui-iced/src/shell

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
Parts of the daemon loop (`../shell.rs`).

## Key Files
| File | Description |
|---|---|
| `view.rs` | What each window of the daemon shows, and its theme. |
| `shared.rs` | `Shared`: command queue, reported events and timer and wake scheduler. |
| `drag.rs` | A cycle row dragged in a pane window: grab, carry, drop or cancel. |
| `card_window.rs` | The window of a HUD card: its place, its shape, its dress and the window of its badge. |
| `tests/conformance.rs` | The card window keeps the shared HUD rules, badge included. |
| `stepper.rs` | The text in the box of a stepper, held by the window until it counts or a step starts from it |
| `tests.rs` | Tests of pane windows, dialogs, theme and the HUD window settings. |
| `card_window.rs` | The window of a HUD card |
| `events.rs` | What the daemon loop listens to, and the message each system event becomes |
| `focus.rs` | One keyboard target per painted pane, shared with the accessibility adapter |
| `guide.rs` | The guide window and its work area |
| `guide/observation.rs` | Records the layout and renderer calls of the guide for the tests |
| `menu.rs` | The menu of a drop-down and its keyboard preview |
| `minimized.rs` | Asks the system whether a pane window is minimized |
| `raise.rs` | Brings an open window to the reader when it is asked for again |
| `redraws.rs` | Asks for the next frame of a picture after the window has drawn the last one |
| `pane.rs` | Carries out the commands of a pane window |
| `turns.rs` | What starts a turn of the loop: a post from any thread, and the one timer armed |
| `tests/page/main_pane_slider.rs` | The main pane slider under the pointer and the arrow keys, what it shows, says and paints |
| `tests/page/nav_badge.rs` | The conflict badge of the selected row, as a window without the focus paints it |
| `tests/page.rs` | The preferences window as the loop drives it, for the two above |
| `tests/turns.rs` | Every work that waits starts a turn by itself, and an idle daemon sleeps |
| `tests/raise.rs` | A request restores the open window, or shows it anew on Wayland |
| `tests/keyed_reader.rs` | The window driven by its keys and read through its accessible tree |
| `tests/redraws.rs` | A window whose redraws the system holds back prepares no picture |
| `welcome.rs` | The focus order of the Welcome window |

## For AI Agents
- The loop has no periodic tick. Work from outside a turn posts through `LoopWaker`; work with a time goes into `events::due`. Work that does neither never runs: add its case to `tests/turns.rs`.
- `cargo nextest run --locked -p tessera-ui-iced shell`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
