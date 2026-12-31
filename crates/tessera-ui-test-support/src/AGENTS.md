# crates/tessera-ui-test-support/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Sources of the dev-only shared test support. `lib.rs` re-exports `pretty_assertions::{assert_eq, assert_ne}` and declares three modules, plus `macos` on macOS.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Re-exports and module list: `adapters`, `conformance`, `test_support` |
| `macos.rs` | macOS only: `thumbnail` (pixel readers of an `NSImage`), `quiet` (a preview that leaves the screen and the keyboard alone) and `status_item` (menu, button mark, tooltip and click of a live `NSStatusItem`) |
| `macos/notification_center.rs` | macOS only: the notices of the signed `app.tesseratiling.Smoke` bundle in the real Notification Center: what it holds and draws, and the only function that presses one. It reads no notice of another sender |
| `macos/app_windows.rs` | macOS only: what a process that the case started shows in its windows, read, pressed and selected through the Accessibility API |
| `first_frame.rs` | Reads the first-frame times the picture player logs; the preferences previews print them |
| `adapters.rs` | OS-neutral doubles for native provider contracts: `RecordingStacking`, in-memory tray and notification backends, `unavailable_*`, `unchecked_text`, `quiet_summary` |
| `conformance.rs` | Provider contract checks (autostart, tray, notification, runtime failures); declares and re-exports the submodules |
| `test_support.rs` | Shared fakes (`FakeIntegration`, `RecordingFactory`, `RecordingPeer`), the inline `test_env` guards, and the re-exports of the probe modules (`ProbeTable`, `TestTable`, `FlatTable`, `DRAWN_PROBE`, `resolve_names`, `restructured`, `poisoned`) |

## Subdirectories
| Directory | Purpose |
|---|---|
| `conformance/` | Peer, window, announcement and row-table conformance (see `conformance/AGENTS.md`) |
| `test_support/` | Mac preferences model, the drawn-values probe and its tables (see `test_support/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Each check panics with a message naming the broken rule. An unsupported capability must be an explicit typed error, never a silent success. Keep fakes OS-neutral; no platform `cfg` and no toolkit type.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-test-support`.

## Dependencies

### Internal
`tessera-ui`, `tessera-core`, `tessera-settings`, `tessera-i18n`, `tessera-backend-test-support`.

### External
`pretty_assertions`, `serde_json`, `strum`; on macOS the `objc2` family.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
