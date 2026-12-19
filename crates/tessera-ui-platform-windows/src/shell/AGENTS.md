# crates/tessera-ui-platform-windows/src/shell

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The process-wide WinUI 3 shell: the `windows-reactor` application that owns the `NotifyIcon` and the `HudWindow`, the slot for provider-declared windows, the runtime availability probe and the run-lifetime anchor. The parent `../shell.rs` is the public API.

## Key Files
| File | Description |
|---|---|
| `native.rs` | The reactor shell: notification icon, flyout, HUD overlay window and the open slot for provider windows; run lifetime anchored by `lifetime::Anchor::ReactorTray`. |
| `lifetime.rs` | When the reactor run ends: closing windows, pending shows, services and notification icons. |
| `probe.rs` | Pure decision whether the WinUI 3 runtime can run (`RuntimeFacts`, `decide`, `Unavailable`), made before the reactor is called. |

## For AI Agents

### Working In This Directory
- `probe.rs` stays pure so the decision is tested on any host; without the runtime there is no fallback window, only the typed `Unavailable` reason.
- Provider windows are declared by `tessera-ui-windows` through `open_window`; Preferences code does not belong here.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-windows --test winui_probe`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
