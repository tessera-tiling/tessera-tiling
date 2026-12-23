# crates/tessera-ui-gtk/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Probe and conformance tests of the plain GTK provider.

## Key Files
| File | Description |
|---|---|
| `provider_probe.rs` | The probe needs only a display, and neither it nor the runtime version initializes GTK. |
| `provider_core_values.rs` | Live `GtkFactory` peers with the `GnomeHig` table show the values and behaviour the core decides. |
| `window_contract.rs` | The plain-look Preferences window obeys the window contract of the core; a window that restates a core value fails. |

## For AI Agents

Shared GTK support comes from `tessera_ui_linux_test_support::gtk`. Keep `provider_probe.rs` free of tests that initialize GTK. Live tests run only under a private X server and session bus:

`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk --test provider_core_values --test window_contract --run-ignored only`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
