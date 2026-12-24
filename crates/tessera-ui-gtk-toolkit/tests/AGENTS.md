# crates/tessera-ui-gtk-toolkit/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Integration tests of the GTK toolkit shared by the plain GTK and libadwaita providers. Each provider's own conformance targets (`provider_core_values`, `window_contract`) live in its provider crate (`tessera-ui-gtk`, `tessera-ui-adwaita`) and use the `tessera-ui-linux-test-support` crate. Each subdirectory with a `main.rs` is one test target (one binary, one `mod` per area); single files at this level are their own targets. Tests open real GTK windows and need a display.

## Key Files
| File | Description |
|---|---|
| `probe.rs` | One edit in `tessera-ui` reaches every native widget: the reference tree is realized under `DrawnValues::DEFAULT` and its restructured twin under the probe values; every swept page keeps the layout invariants. |
| `smoke_single_instance.rs` | GApplication uniqueness over a private session bus (`--test smoke_single_instance -- --ignored`). |

## Subdirectories
| Directory | Purpose |
|---|---|
| `a11y/` | Accessibility behaviour of the Preferences window: accessible names, roles, the AT-SPI tree, focus of real flows and announcements |
| `hud/` | The GTK HUD: its text, window size and placement, focus, and the first frame it paints |
| `parity/` | UI parity inventory: the window built from the neutral model shows every section, every searchable control, one working command per section and a visible, localized rejection, in every compiled look and shipped locale |
| `src_units/` | Test target `src_units`: style rules, palette and picture, tested through hidden module paths of the toolkit. Tests that need a display are `#[ignore]`d |
| `preferences_contributed/` | Single `main.rs` target: a page that an extension contributes, in the plain GTK window |
| `preferences_spacing/` | Single `main.rs` target: the Spacing page at each swept width |
| `peer_factory/` | The GTK factory realizes every node kind of the reference trees as the native control GTK has for it; a second realization changes those peers instead of building new ones; the translation table answers every semantic name |
| `periodic_scheduling/` | The periodic scheduling test, alone in its binary: with the wake trigger or the tray clipboard test in one process it hangs |
| `preferences_areas/` | The Areas and windows page: layouts, previews, monitors and areas |
| `preferences_layouts/` | The main-area group of the Layouts page: its label stays on one line and the step rows take the core knob gap, not a provider padding. Checks the heading box and the knob-row spacing at three layers |
| `preferences_mouse/` | The Mouse page, realized from the core's tree |
| `preferences_navigation/` | Section navigation and accessibility of the Preferences window |
| `preferences_navigation_widgets/` | Widget-level checks of the navigation shell (Linux only) |
| `preferences_rules/` | The Rules page and its editor sheet, the draft kept across tab switches, and number entries |
| `preferences_search/` | Search and shortcuts of the Preferences window: results, accessible names, keyboard handover and Escape, in every shipped locale |
| `preferences_settings/` | Measures of rows on the settings pages, including Greybird (XFCE) theme roles |
| `preferences_shortcuts/` | The Shortcuts page: the anchors the search lands on, base combinations that open on their toggle, and the recorder (keys stay in the peer until a chord, then leave as one change) |
| `preferences_window/` | The Preferences window as a whole: chrome, actions, pages, banners, reload and keyboard behaviour |
| `reload_scenarios/` | What `tessera service reload` does to the Preferences window of a GTK-family provider. Not a test target of its own: other test targets include `mod.rs` through `#[path]`, passing the look as a parameter (the GTK tests with the plain look and libadwaita's when it loads, the libadwaita crate's test with libadwaita's); the including test provides `support` |
| `runtime_headless/` | The GTK runtime without a window of its own: startup failure, wake/EOF and the application icon |
| `support/` | The support module of the toolkit test binaries, included through `#[path]`. The shared GTK helpers live in the `tessera-ui-linux-test-support` crate (`src/gtk.rs` and `src/gtk/`); `mod.rs` re-exports them |
| `traits04/` | The GTK provider shows what the core declares for two parts of the window: one monitor topology with one tab per monitor, and the Layouts behavior groups open without a `Fold` |
| `tray_clipboard/` | The tray clipboard test, alone in its binary: with the periodic scheduling test in one process the copy callback never arrives |
| `wake_trigger/` | The wake trigger test, alone in its binary: it drains the default GLib main context and counts what it dispatches, so it cannot share a process with a test that attaches a source to that context |

## For AI Agents

### Working In This Directory
- Tests check Tessera's own behaviour; never scan Rust source, check CSS class names as the only oracle, or inspect host OS packages. A new test must fail first for the behaviour, not for a missing tool.
- Window tests run only under a private X server and session bus, never on the user's display. Do not use `pkill -f` or `killall`.
- Tests that cannot share a process (`periodic_scheduling`, `tray_clipboard`, `wake_trigger`) are separate binaries; keep them separate.
- `periodic_scheduling/`: Keep this a single-test binary; do not merge it with `wake_trigger` or `tray_clipboard`.
- `preferences_layouts/`: Spacing must come from the core knob gap; fail a check that finds provider padding.
- `preferences_navigation_widgets/`: Add widget checks to `linux.rs`.
- `reload_scenarios/`: Keep it free of a `main.rs`; the including target supplies `support`.
- `src_units/`: Run with `cargo nextest run --locked -p tessera-ui-gtk-toolkit --test src_units`; add `--run-ignored only` under a private X server for the display tests. `src_units/support/`: Both guards clean up on drop; keep them bound for the whole test.
- `support/`: A change affects every including binary; keep them building. Add a helper here only when more than one test file needs it.
- `tray_clipboard/`: Keep this a single-test binary.
- `wake_trigger/`: Keep this a single-test binary.

### Testing Requirements
- Whole crate: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit`.
- One target: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test <dir> --test-threads 1`.
- Layout and parity: `--test probe --test preferences_search` under the live-session harness, whose screen holds the swept viewports: `TESSERA_TEST_ENV=x11-bare:$$ xvfb-run -a -s "-screen 0 1920x1080x24" dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test probe --run-ignored only`. Without the harness, or on a screen smaller than a swept viewport, the `probe` sweeps print `UNRUN` and exit 3. A missing tool (exit 3) means the test did not run, not that it passed.

### Common Patterns
- `#[path = "../support/mod.rs"] mod support;` at the top of each target.
- Each `main.rs` opens with a `//!` doc naming the target and its live-session command.

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit`, `tessera-ui`, `tessera-ui-test-support`, `tessera-ui-linux-test-support`.

### External
- `tempfile`, `x11rb`, `zbus`, `thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
