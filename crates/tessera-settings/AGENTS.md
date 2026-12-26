# tessera-settings

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

**Mission:** Pure domain model for user settings. It defines typed preferences, defaults, numeric ranges, shortcut chord grammar and deterministic validation with no storage format and no I/O.

It does no I/O and knows no storage format. It is not responsible for how a value is stored or merged, nor for how a UI shows it.

## Main files

Paths are relative to `crates/tessera-settings/`.

| File | Responsibility |
|---|---|
| `src/lib.rs` | Crate root and public exports. |
| `src/settings.rs` | `Settings` snapshot read by UI providers, and `UndecodableSection`. |
| `src/preferences.rs` | `Preferences`, `InvalidPreference` and its kinds. |
| `src/preferences/choices.rs` | Closed-choice types: `NotificationStyle`, `WindowDecorations`, `ThemePreference`, `McpMode` and the open value `UiStyle`. |
| `src/preferences/language.rs` | `LanguagePreference` and `LANGUAGE_AUTO`. |
| `src/preferences/overflow_policy.rs` | Configuration spelling of the overflow policy (`overflow_policy_key`). |
| `src/limits.rs` | Defaults, numeric bounds and stored keys (`unsigned_bounds`, `float_bounds`). |
| `src/floating.rs` | Floating-rule models: `FloatingBundle`, `StoredValue`, `RemovedFloatingRule`. |
| `src/profiles.rs` | Context profiles: `Profile`, `ProfileOverlay`, the closed `OverlayKey` set and `InvalidProfileKind`; names and conditions come from `tessera_core::profiles`. |
| `src/shortcuts.rs` | `Bindings`, `KeyBinding`, chord parsing (`ChordError`) and `<Primary>` accelerator rules (`InvalidAccelerator`). |
| `Cargo.toml` | Manifest; `autotests = false` with the `settings` and `profiles` test targets. |
| `tests/` | Contract tests for accelerators, chords, defaults, language preference, profiles, shortcuts and validation. |

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Settings snapshot, preferences, limits, floating models and shortcuts (see `src/AGENTS.md`) |

## Owns

- Root `Settings` snapshot and `UndecodableSection` records (`src/settings.rs`) read by `tessera-ui` and UI providers.
- `Preferences`, `LanguagePreference` (`LANGUAGE_AUTO`) and closed-choice enums (`NotificationStyle`, `WindowDecorations`, `ThemePreference`, `McpMode`), the open value `UiStyle` with overflow policy key mapping (`src/preferences/`).
- Numeric bounds, default constants (`HUD_DURATION_MS_*`, `WINDOW_RESIZE_STEP_*`, `UNSIGNED_KEYS`, `UNSIGNED_FULL_RANGE`) and range lookup helpers (`unsigned_bounds`, `float_bounds`) in `src/limits.rs`.
- Neutral floating-rule models (`FloatingBundle`, `RemovedFloatingRule`, `StoredValue` in `src/floating.rs`) and neutral shortcut bindings with their accelerator grammar (`src/shortcuts.rs`).

## Must not

- Read or write a file, touch paths, parse YAML or JSON, or name storage details beyond key spellings.
- Read the process environment (`std::env`) or hold a platform `cfg`, an OS call or a toolkit type.
- Depend on `tessera-config` (would create a Cargo cycle), `tessera-ui*`, `tessera-backend*` or `tessera-app`.

## Error model

- Every error type derives `thiserror::Error`: `InvalidPreference` (`src/preferences.rs`), `ChordError` and `InvalidAccelerator` (`src/shortcuts.rs`), `InvalidProfileKind` (`src/profiles.rs`).
- Validation is pure and deterministic. Callers in `tessera-config` and `tessera-ui` map these errors to `tessera-i18n` catalog ids.

## Where new code goes

- A new preference value, its default, its numeric range and validation: `src/preferences/`, `src/limits.rs` or `src/settings.rs`. `tessera-config` then adds the stored YAML key and conversion.
- A default that is also a tiling rule: keep the constant in `tessera-core` and reference it here.
- How a value is stored, merged or saved on disk: `tessera-config`.

## Testing and focal command

- Unit tests (`#[cfg(test)]` in `src/preferences/` and `src/shortcuts.rs`) and contract tests in `tests/` cover default values, numeric bounds, enum parsing, chord parsing and accelerator validation.
- Never touch the filesystem, temporary directories or environment variables in tests.
- Focal command: `cargo nextest run --locked -p tessera-settings`

## Allowed dependencies

- Workspace: `tessera-core`, `tessera-i18n`
- External: `serde`, `strum`, `thiserror`

## Known deviations

- None.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
