# crates/tessera-i18n/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The localization API: `Localizer`, locale negotiation from injected sources, and the mapping of domain error codes to catalog message ids.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | `Localizer`, `shipped_locales`, `language_name`, `workspace_name`, `FALLBACK_LOCALE` and the re-exports of the modules below |
| `message.rs` | `Message`, `MessageIdError`, `layout_error_id`; `Message::new` also accepts the ids of registered extension bundles |
| `negotiation.rs` | `LocaleSources`, `LocaleEnv`, `LocaleChoice`, `resolve_locale`, `requested_locale_from`, `chosen_locale`, `shipped_locale_for`, `AUTO` per the charter. |
| `bundle.rs` | `CatalogBundle`, `check_bundles`, `register_bundles`: extension catalogs registered once; a shared id is refused. |
| `manifest.rs` | Catalog discovery and id parsing: `catalog_source`, `message_ids`, `catalog_ids`, `catalog_ids_with_prefix`, `validate_ids`. |

## For AI Agents

### Working In This Directory
- No OS locale code and no `std::env`; callers pass `LocaleSources`.
- `layout_error_id` is an exhaustive `match`: a new `LayoutError` variant fails the build until it is mapped.
- A missing lookup falls back to `en` or returns the message id; it never panics.

### Testing Requirements
`cargo nextest run --locked -p tessera-i18n --test locale_negotiation_contract --test catalogs`.

### Common Patterns
Pure functions of injected inputs; `Localizer::with_locale` for tests.

## Dependencies

### Internal
`tessera-core` (error types).

### External
`fluent`, `fluent-langneg`, `fluent-syntax`, `i18n-embed`, `rust-embed`, `serde`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
