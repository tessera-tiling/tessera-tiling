# tessera-ui-test-support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

Dev-only shared test support for UI models and providers (`publish = false`). It holds the contract checks every UI provider must pass, the recording fakes and in-memory adapters the provider crates' tests share, and the shared environment guards for live-session tests. It is never part of a release build and ships no production behaviour.

## Owns

- `src/conformance.rs` and `src/conformance/`: contract checks for the provider traits (autostart, tray, notification, runtime failures), the peer conformance harness (`PeerInventory`, `assert_peers_conform`), the window contract (`WindowHarness`, `ReferenceHost`, `assert_window_conforms`), the screen-reader announcement recorder, the preference row table (`preference_rows` and the three checks over it), and the realized behavior suites every provider binds: keyboard and accessibility (`NativeKeyboard`, `assert_keyboard_conforms`), HUD content and timeline (`RealizedHud`, `assert_hud_conforms`, `assert_hud_plays_timeline`, `ManualTimers`), recorder chords (`NativeRecorder`, `assert_recorder_follows_core`) the system accent refresh with its per-part read-back (`RealizedAccent`, `assert_accent_refresh_conforms`) and the ceiling of parts left to the system accent (`assert_accent_ceiling`).
- `src/adapters.rs`: OS-neutral doubles for the native provider contracts (`RecordingStacking`, `InMemoryTrayBackend`, `InMemoryNotificationBackend`, `unavailable_tray`, `unavailable_notification`, `FakeSystemAppearance`).
- `src/test_support.rs` and `src/test_support/`: fakes shared by provider tests (`FakeIntegration`, `RecordingFactory`, `RecordingPeer`, `FlatTable`, `DRAWN_PROBE`), the Mac preferences model for previews and tests, and the live-session environment guards.

## Must not

- Be a production dependency of any crate: consumers list it under `[dev-dependencies]` only.
- Name a toolkit widget, or add a platform `cfg` outside the observers of the live system: checks take the provider through a trait or a value the provider's own test supplies.
- Weaken a contract rule to make one provider pass; fix the provider.

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Crate sources: `lib.rs` and the `adapters`, `conformance` and `test_support` modules (see `src/AGENTS.md`) |
| `tests/src_units/` | The crate's own tests of the checks (see `tests/src_units/AGENTS.md`) |

## Key Files

| File | Description |
|---|---|
| `Cargo.toml` | Manifest; the `objc2` dependencies are macOS only |

## Testing

`cargo nextest run --locked -p tessera-ui-test-support` runs the checks' own tests, including the peer harness scenarios in `tests/src_units/peers.rs`. Provider suites exercise the conformance functions, for example `tessera-ui-qt`'s `qt_ui::components::rows_conform`.

## Dependencies

Workspace: `tessera-backend-test-support`, `tessera-core`, `tessera-i18n`, `tessera-settings`, `tessera-ui`. External: `pretty_assertions`, `serde_json`, `strum`, and on macOS `objc2`, `objc2-app-kit`, `objc2-foundation`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
