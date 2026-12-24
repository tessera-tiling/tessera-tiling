# crates/tessera-ui-adwaita/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Integration tests of the libadwaita look. Each subdirectory with a `main.rs` is one test target (`cargo nextest run --locked -p tessera-ui-adwaita --test <dir>`); each `.rs` file in this folder is its own target; `provider_core_values.rs` runs the shared core-value conformance harness against live `AdwFactory` peers. `support/` and `common/` hold fixtures included with `#[path]`. Nearly every test opens a window and is `#[ignore]`d for the live session.

## Key Files
| File | Description |
|---|---|
| `window_contract.rs` | The libadwaita window runs the scripted window contract of the kit and matches the reference. |
| `layouts_number_rows.rs` | On every swept Layouts page the sizes are number fields without a slider. |
| `reset_layouts_confirmation.rs` | "Restore layouts" asks first and emits the reset only on confirm. Own `[[test]]` target. |
| `provider_core_values.rs` | `the_provider_repeats_no_value_the_core_decides`: the shared conformance harness from `tessera-ui-test-support`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `a11y/` | Accessibility behaviour of the libadwaita Preferences window: accessible name of each control, roles, focus order of real flows and AT-SPI announcements |
| `chrome/` | The libadwaita window chrome at several widths and states: header, fold, narrow and wide minimums, dialogs, error banner, saved toast, secondary surfaces |
| `common/` | Shared fixtures for Adwaita integration-test binaries. It is included with `#[path]` by `tests/preferences/main.rs`, not a test target |
| `loader/` | Run-time loading of `libadwaita-1.so.0`: absent library, untrusted file, soname resolution of an elevated process |
| `narrow_width/` | The libadwaita Preferences window at narrow widths in every shipped catalog; one fixture (`fixture::open_at`) opens the window for each module |
| `parity/` | The libadwaita look beside the plain GTK look: shared widget inventory, paintable snapshots, HUD and debug parity per locale |
| `preferences/` | Pages and flows (see `preferences/AGENTS.md`) |
| `preferences_contributed/` | `main.rs` only: a page an extension contributes. Own process because it opens the in-process folder chooser |
| `support/` | Fixtures of the integration tests, one file per concern. Targets include the file they need with `#[path = "../support/<file>.rs"]`; each entry module includes the files it uses the same way (all but `preferences_contributed.rs` include `base.rs`) |
| `theme/` | Colour scheme of the libadwaita window: light and dark XFCE themes, live scheme switch, contrast of the selected row, portal `color-scheme` |

## For AI Agents

### Working In This Directory
- Tests check Tessera's own behaviour only; do not read source files as text, duplicate `tessera-i18n` catalog parity, or query host package managers (charter). Window-opening tests run only under a private X server and session bus, never on the user's display. A skipped test is not a pass. Four targets have an explicit `[[test]]` entry in `Cargo.toml` (`elevated_soname`, `preferences_adaptive_width`, `preferences_tab_pages_release`, `reset_layouts_confirmation`) because they need their own process.
- `a11y/`: GTK work runs through `support::synced` (directly or via `each_look`), never on the test thread.
- `chrome/`: `preferences_adaptive_width.rs` and `tab_pages_release.rs` are separate `[[test]]` targets, not `mod`s of `main.rs`; the latter counts process-wide theme listeners, so it must stay alone in its process.
- `common/`: Keep only fixtures several targets share; a helper used by one target goes in that target.
- `loader/`: `elevated_soname.rs` is its own `[[test]]` target; do not turn it into a `mod`.
- `support/`: Fixtures only; assertions of behaviour belong in the target that owns them. A missing libadwaita is reported as UNRUN through `libadwaita_or_unrun` of `tessera-ui-linux-test-support`, never as a pass.

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test <target> --run-ignored only --test-threads 1`; `cargo nextest run --locked -p tessera-ui-adwaita` alone runs only the non-ignored tests.

## Dependencies

### Internal
`tessera-ui-adwaita` (`test-support` feature), `tessera-ui-test-support`, `tessera-ui`, `tessera-core`, `tessera-settings`, `tessera-i18n`.

### External
`gtk4`, `gdk4-x11`, `x11rb`, `zbus`, `tempfile`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
