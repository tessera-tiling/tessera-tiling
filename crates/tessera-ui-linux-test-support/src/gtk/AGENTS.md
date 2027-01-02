# crates/tessera-ui-linux-test-support/src/gtk

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
Shared support for GTK widget tests. `../gtk.rs` declares these modules.

## Key Files
| File | Description |
|---|---|
| `accessible.rs` | Safe reads of the accessible properties, relations and states that GTK stores for a widget. |
| `areas.rs` | Finders and actions for the "Areas and windows" page. |
| `atspi.rs` | Reads the AT-SPI tree of this process over the accessibility bus; assertions are in `atspi/assertions.rs`. |
| `audit.rs` | Accessibility rules for a preferences page, read from the widget tree. |
| `badge_contrast.rs` | Contrast of a sidebar badge, read from what the window paints. |
| `behavior.rs` | Adapters that bind the shared behavior suites of `tessera-ui-test-support` to both GTK looks. |
| `conformance.rs` | Shared peer conformance and probe helpers. |
| `contributed.rs` | Checks of a contributed section in a live window, under any look. |
| `drawn_text.rs` | Weight, size and line start of a label as GTK draws it. |
| `empty_list.rs` | Checks the block that a list shows in place of its rows. |
| `error_banner.rs` | Opens a window whose save always fails, then measures and renders the error banner. |
| `fakes.rs` | HUD test doubles (`ScriptedPicker`) and probes. |
| `input.rs` | Key events, confirmed text, and the real X pointer and keyboard of an X11 session. |
| `line_sizes.rs` | Sizes of a title run and of the last line of a wrapped label. |
| `looks.rs` | The provider looks that tests loop over, and `LookProbe`. |
| `notice_parts.rs` | What a retained banner draws: its one leading image and its label. |
| `other_application.rs` | A window of another process in front of the window under test, on X11 with a window manager. |
| `pages.rs` | Preferences window fixtures and finders; control actions are in `pages/controls.rs`. |
| `restore_foot.rs` | Checks the room under the line at the foot of a settings page. |
| `row_padding.rs` | Checks the space a list row keeps above and below its words. |
| `search_field.rs` | Checks the Shortcuts search field against its content column. |
| `tree.rs` | Widget-tree walkers and finders. Do not copy them into a test file. |
| `x11.rs` | Compositor lifecycle, display discovery, window origin and root-window capture. |
| `guide.rs` | Reads the fixed canvas of the guide, also outside the viewport |
| `behavior/notice_press.rs` | The press on a notice card of GTK |
| `behavior/session_recorder.rs` | Drives the contributed shortcut row of GTK |
| `behavior/shown_reason.rs` | The reason of a disabled control as GTK shows it |
| `behavior/cycle_list.rs` | The focus ring and the border of the cycle list, read from its pixels |
| `behavior/keyed_window.rs` | `KeyedWindow`: the window driven by keys, with the values a reader gets |
| `behavior/pixels.rs` | A part of a live widget, painted and read back |
| `behavior/read_controls.rs` | What GTK gives a reader of each control of a page |
| `behavior/reduced_motion.rs` | The notice card and the layout pictures without motion |
| `behavior/selected_page.rs` | The selected sidebar row and its symbol at both scales |
| `behavior/whole_texts.rs` | The texts of every page in each language, at one width |

## Subdirectories
| Directory | Purpose |
|---|---|
| `atspi/` | `assertions.rs`: accessibility assertions shared by the GTK-family providers |
| `pages/` | `controls.rs`: finders and actions for controls in the preferences window |

## For AI Agents
A test that needs the accessibility registry prints `UNRUN` when `TESSERA_ATSPI=1` is not set (`atspi.rs`). These are helpers, not a test target. Run the tests of the crate that imports them with `cargo nextest run --locked -p <crate>`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
