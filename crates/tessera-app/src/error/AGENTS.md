# crates/tessera-app/src/error

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The app's failure type and the localized text of refusals. `AppError` carries a message id, an untranslated detail and the typed cause; presentation words come from `tessera-i18n`.

## Key Files
| File | Description |
|---|---|
| `../error.rs` | Module wiring, re-exports, and what `main` prints: `fatal_message` and `fatal_line`. |
| `app_error.rs` | `AppError`, `ErrorArg`, rendering, and the `From` conversions from lower-level crate errors. |
| `conversions.rs` | `AppError` constructors from configuration, command, backend and permission failures, each bound to its message id. |
| `ids.rs` | `message_ids` constants naming `tessera-i18n` catalog entries. |
| `reason_text.rs` | Localized sentence per typed refusal, degradation or probe failure (`degraded_reason_text`, `unsupported_reason_text`, `ui_unavailable_text`, `ui_reasons_text`). |

## For AI Agents

### Working In This Directory
- New error id: `From` conversion in `app_error.rs`, constant in `ids.rs`, and a catalog entry in all 10 catalogs of `tessera-i18n` (`cargo nextest run --locked -p tessera-i18n --test locale_parity`).
- Lower-level crates never name `AppError`; no hand-written `Display`/`Error` impls and no `Result<_, String>`.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --lib error`; `cargo nextest run --locked -p tessera-app --test commands commands_and_focus::` (`command_error_localization`), `--test lifecycle config::` (`config_error_localization`), `--test preferences ui_and_parity::` (`native_error_parity`).

## Dependencies

### Internal
`tessera_backend`, `tessera_core`, `tessera_config`, `tessera_i18n`, `tessera_ui`.

### External
`thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
