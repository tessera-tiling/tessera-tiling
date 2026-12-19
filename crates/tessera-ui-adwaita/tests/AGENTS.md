# crates/tessera-ui-adwaita/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Integration tests of the libadwaita look. Each subdirectory with a `main.rs` is one test target (`cargo nextest run --locked -p tessera-ui-adwaita --test <dir>`); `provider_core_values.rs` is a single-file target that runs the shared core-value conformance harness against live `AdwFactory` peers. `support/` and `common/` hold fixtures included with `#[path]`. Nearly every test opens a window and is `#[ignore]`d for the live session.

## Key Files
| File | Description |
|---|---|
| `provider_core_values.rs` | `the_provider_repeats_no_value_the_core_decides`: the shared conformance harness from `tessera-ui-test-support`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `a11y/` | Accessible names, roles, focus order, AT-SPI announcements (see `a11y/AGENTS.md`) |
| `chrome/` | Window chrome, responsive widths, dialogs, toasts (see `chrome/AGENTS.md`) |
| `common/` | Shared fixtures (see `common/AGENTS.md`) |
| `loader/` | Run-time loading and trust of libadwaita (see `loader/AGENTS.md`) |
| `narrow_width/` | Narrow-width layouts in every catalog (see `narrow_width/AGENTS.md`) |
| `parity/` | Libadwaita look beside the plain GTK look (see `parity/AGENTS.md`) |
| `preferences/` | Pages and flows (see `preferences/AGENTS.md`) |
| `support/` | Fixtures, one file per concern (see `support/AGENTS.md`) |
| `theme/` | Light, dark and portal colour scheme (see `theme/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour only; do not read source files as text, duplicate `tessera-i18n` catalog parity, or query host package managers (charter). Window-opening tests run only under a private X server and session bus, never on the user's display. A skipped test is not a pass. Four targets have an explicit `[[test]]` entry in `Cargo.toml` (`elevated_soname`, `preferences_adaptive_width`, `preferences_tab_pages_release`, `reset_layouts_confirmation`) because they need their own process.

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test <target> --run-ignored only --test-threads 1`; `cargo nextest run --locked -p tessera-ui-adwaita` alone runs only the non-ignored tests.

## Dependencies

### Internal
`tessera-ui-adwaita` (`test-support` feature), `tessera-ui-test-support`, `tessera-ui`, `tessera-core`, `tessera-settings`, `tessera-i18n`.

### External
`gtk4`, `gdk4-x11`, `x11rb`, `zbus`, `tempfile`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
