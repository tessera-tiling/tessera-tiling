# crates/tessera-ui-platform-freedesktop/tests/support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Helpers shared by the test targets through `#[path = "support/..."]` includes (not test targets themselves).

## Key Files
| File | Description |
|---|---|
| `autostart_fixture.rs` | The `FakeServiceManager` of `tessera-ui-linux-test-support` and the shipped files the autostart tests run against. |
| `fake_watcher.rs` | Fake `org.kde.StatusNotifierWatcher` for the tray tests. |
| `watcher_lock.rs` | Cross-process lock serializing tests that claim the watcher name. |
| `test_env.rs` | The live-test guard for binaries that need a live-session profile. |

## For AI Agents

### Working In This Directory
- Each test crate uses a subset, hence `#![allow(dead_code)]` in some files.
- Fakes talk plain D-Bus on the private bus; never the owner's.

### Testing Requirements
Exercised through `cargo nextest run --locked -p tessera-ui-platform-freedesktop --test autostart_provider`, and `--test smoke_tray --test smoke_notification_dbus --run-ignored only` in their live sessions.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
