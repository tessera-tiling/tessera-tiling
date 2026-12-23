# crates/tessera-ui-gtk-toolkit/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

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
| `a11y/` | Accessibility behaviour (see `a11y/AGENTS.md`) |
| `hud/` | HUD window (see `hud/AGENTS.md`) |
| `parity/` | Parity inventory across looks and locales (see `parity/AGENTS.md`) |
| `src_units/` | Preferences picture, palette, scheme, and style tests; display-dependent cases remain ignored (see `src_units/AGENTS.md`). |
| `preferences_contributed/` | Single `main.rs` target: a page that an extension contributes, in the plain GTK window |
| `preferences_spacing/` | Single `main.rs` target: the Spacing page at each swept width |
| `peer_factory/` | Factory peers per node kind (see `peer_factory/AGENTS.md`) |
| `periodic_scheduling/` | Single-test binary (see `periodic_scheduling/AGENTS.md`) |
| `preferences_areas/` | Areas and windows page (see `preferences_areas/AGENTS.md`) |
| `preferences_layouts/` | Layouts page main-area group (see `preferences_layouts/AGENTS.md`) |
| `preferences_mouse/` | Mouse page (see `preferences_mouse/AGENTS.md`) |
| `preferences_navigation/` | Section navigation (see `preferences_navigation/AGENTS.md`) |
| `preferences_navigation_widgets/` | Navigation widget checks (see `preferences_navigation_widgets/AGENTS.md`) |
| `preferences_rules/` | Rules page and editor (see `preferences_rules/AGENTS.md`) |
| `preferences_search/` | Search and shortcuts (see `preferences_search/AGENTS.md`) |
| `preferences_settings/` | Settings row measures (see `preferences_settings/AGENTS.md`) |
| `preferences_shortcuts/` | Shortcuts page (see `preferences_shortcuts/AGENTS.md`) |
| `preferences_window/` | Whole window (see `preferences_window/AGENTS.md`) |
| `reload_scenarios/` | Reload scenarios included by other targets (see `reload_scenarios/AGENTS.md`) |
| `runtime_headless/` | Runtime without a window (see `runtime_headless/AGENTS.md`) |
| `support/` | Shared helpers (see `support/AGENTS.md`) |
| `traits04/` | Core-declared content shown by the provider (see `traits04/AGENTS.md`) |
| `tray_clipboard/` | Single-test binary (see `tray_clipboard/AGENTS.md`) |
| `wake_trigger/` | Single-test binary (see `wake_trigger/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Tests check Tessera's own behaviour; never scan Rust source, check CSS class names as the only oracle, or inspect host OS packages. A new test must fail first for the behaviour, not for a missing tool.
- Window tests run only under a private X server and session bus, never on the user's display. Do not use `pkill -f` or `killall`.
- Tests that cannot share a process (`periodic_scheduling`, `tray_clipboard`, `wake_trigger`) are separate binaries; keep them separate.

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
