# crates/tessera-ui-adwaita/src/error

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Failure causes of the libadwaita provider. `reason.rs` defines the catalog message ids this provider refuses a session with, carried by the neutral `UiUnavailableReason::Provider`.

## Key Files
| File | Description |
|---|---|
| `reason.rs` | Constants `CANNOT_LOAD`, `NO_VERSION`, `TOO_OLD` and the missing-symbol cause, each a `tessera_i18n::Message`; a test checks every id exists in the English catalog. |

## For AI Agents

### Working In This Directory
Each new cause needs a message id in all 10 catalogs under `crates/tessera-i18n/i18n/` (the id starts with `error-`); do not put translated text here. `NativeError` itself is in `../error.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-adwaita --lib error::`

## Dependencies

### Internal
`tessera-i18n`, `tessera-ui::provider`.


## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
