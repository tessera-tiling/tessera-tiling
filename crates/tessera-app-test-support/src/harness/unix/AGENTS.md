# crates/tessera-app-test-support/src/harness/unix

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Unix and live-session helpers of the harness, declared in `../unix.rs`. `macos_ax.rs` is macOS only, `ui_plugin.rs` builds on every Unix, and the others are Linux only.

## Key Files
| File | Description |
|---|---|
| `gnome_live.rs` | Starts the real `tessera` binary on a headless GNOME Shell and reads what it did |
| `kwin_live.rs` | Installs and loads the KWin script of this build in the live KDE Plasma session |
| `macos_ax.rs` | Windows, display and waits for macOS tests over the mock Accessibility client |
| `preferences_control.rs` | A preferences window as a raw client of the control socket |
| `shell_control.rs` | `RecordingShell`: a `ShellControl` that records steps and fails those it is told to |
| `ui_plugin.rs` | Builds the GTK or iced UI plugin, or takes a prebuilt one, for tests that start the real binary |
| `x11.rs` | Connection to the X display of a test, with shared property reads; `require_monitor` ends a live case as `UNRUN` when its monitor is missing |
| `x11_session.rs` | A window manager and a titled client on one X display |

## For AI Agents
- Live tests must never use the display of the user.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
