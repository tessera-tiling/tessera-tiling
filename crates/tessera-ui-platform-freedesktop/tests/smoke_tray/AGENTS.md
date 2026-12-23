# crates/tessera-ui-platform-freedesktop/tests/smoke_tray

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose

Live StatusNotifierItem cases, included by `../smoke_tray.rs`. They run on a private session bus with a fake watcher.

## Key Files

| File | Description |
|---|---|
| `resilience.rs` | The watcher disappears, returns or flaps; no panic, the item registers again |
| `service.rs` | The properties and menu path a panel reads from the item |
| `sni.rs` | Spawn fails without a watcher; with one, the menu is published and a click reaches the app |

## For AI Agents

`cargo nextest run --locked -p tessera-ui-platform-freedesktop --test smoke_tray --run-ignored only` in the `dbus-no-watcher` harness.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
