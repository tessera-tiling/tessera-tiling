# crates/tessera-ui/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Source of the neutral UI crate. `lib.rs` lists the modules and re-exports; each module decides what one surface or duty shows or does, as pure data. Providers (`tessera-ui-*`) realize it.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Module list, public re-exports, and named application actions |
| `accent.rs`, `brand.rs`, `color_scheme.rs` | Accent colour in force, brand colours per scheme, requested and resolved colour scheme |
| `headless.rs` | OS-neutral headless `ApplicationHandle` runtime for daemon-only sessions and tests |
| `integration.rs` | Opt-in window-manager integration kinds, states and actions |
| `integration/wire.rs` | How an integration handle travels to a remote window |
| `redact.rs`, `trust.rs`, `stacking.rs`, `wcag.rs` | Report redaction, plugin-trust judgement, surface stacking port, WCAG contrast math |
| `thumbnail.rs` | Layout thumbnail raster and the tray bitmap encoder trait |
| `hud.rs`, `tray.rs`, `preferences.rs`, `provider.rs` | Module roots of the directories of the same name |
| `application.rs` | Contracts a provider runtime implements, one per duty, and `ApplicationHandle` |
| `autostart.rs` | Login-autostart contract each platform provider implements |
| `extension.rs` | UI ports an extension fills: Preferences pages, tray entries and icons |
| `notification.rs` | `NotificationStrategy`, `HudNotificationStrategy` and the `Notifier` |
| `plugin.rs` | ABI of a UI provider loaded from its own shared library |
| `preview.rs` | Toolkit-free preview scene model of the tiling layouts |
| `system_appearance.rs` | Port for the platform accent and its change notification |
| `toolkit.rs` | Root of the neutral node model |
| `view_model.rs` | `UiModel` and `PreferencesDraft`, shared by every provider |
| `panel.rs` | The shortcut guide that every provider draws; providers return only user input |
| `panel/picture.rs` | The picture of a layout on its card in the guide |
| `panel/scene.rs` | The guide as a canvas in logical pixels; the native viewport clips and scrolls it |
| `working_set.rs` | Session progress and final actions, shared by all panel providers |

## Subdirectories
| Directory | Purpose |
|---|---|
| `accent/` | The accent in force on each thread, the ink of a text in the accent, and the unit tests of `accent.rs` |
| `application/` | Application duty traits and `ApplicationHandle` (see `application/AGENTS.md`) |
| `autostart/` | Login-autostart contract and policy (see `autostart/AGENTS.md`) |
| `hud/` | HUD text, card, placement and timeline (see `hud/AGENTS.md`) |
| `notification/` | Notification strategy, backends and notifier (see `notification/AGENTS.md`) |
| `plugin/` | UI plugin ABI, the only place that may use `unsafe` (see `plugin/AGENTS.md`) |
| `preferences/` | Preferences model, edits, pages, rules, shortcuts (see `preferences/AGENTS.md`) |
| `preview/` | Layout preview scene model and SVG/picture plans (see `preview/AGENTS.md`) |
| `provider/` | UI provider contract, registry, selection, platform facts (see `provider/AGENTS.md`) |
| `toolkit/` | Node tree, layout resolver, names, drawn values, factory and peers (see `toolkit/AGENTS.md`) |
| `tray/` | Tray menu model, plan and backends (see `tray/AGENTS.md`) |
| `view_model/` | `UiModel`, `PreferencesDraft`, descriptors, catalog ids (see `view_model/AGENTS.md`) |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- `src/plugin/` is the only place `unsafe` is allowed (`#![deny(unsafe_code)]` elsewhere).
- New module: declare it in `lib.rs` and add a row to the charter's `Main files` table.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui --all-features`; the unit tests live in `#[cfg(test)]` modules beside the code.

## Dependencies

### Internal
`tessera-core`, `tessera-i18n`, `tessera-settings`.

### External
`percent-encoding`, `serde`, `serde_json`, `strum`, `thiserror`, `tracing`, `unicode-normalization`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
