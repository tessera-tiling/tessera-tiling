# tessera-i18n

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

**Mission:** Single source of truth for localization. It embeds the Project Fluent catalogs (`i18n/<lang>/tessera.ftl`) for all 10 shipped locales (`en`, `pt-BR`, `es`, `fr`, `de`, `it`, `ru`, `zh-CN`, `ja`, `ko`), negotiates locales from pure inputs and maps domain error codes to stable catalog message ids.

It holds the Fluent catalogs, picks the locale from values the caller passes in, formats messages and maps domain error codes to catalog ids. It is not responsible for reading the OS locale, for choosing which message to show, or for any UI.

## Main files

Paths are relative to `crates/tessera-i18n/`.

| File | Responsibility |
|---|---|
| `src/lib.rs` | `Localizer`, `FALLBACK_LOCALE` and the crate re-exports. |
| `src/message.rs` | `Message` and the error-code mapping (`layout_error_id`). |
| `src/negotiation.rs` | Locale negotiation (`LocaleSources`, `resolve_locale`, `chosen_locale`) and `AUTO`. |
| `src/manifest.rs` | Catalog discovery and message id parsing (`catalog_ids`, `message_ids`). |
| `i18n/<lang>/tessera.ftl` | The Fluent catalog of each shipped locale. `i18n/en` is the reference. |
| `i18n/GLOSSARY.md` | Agreed translation terms. |
| `build.rs` | Rebuild trigger when a catalog directory changes. |
| `Cargo.toml` | Test targets (`autotests = false`) and dependencies. |
| `tests/locale_parity/` | Key, placeholder, plural, glossary and script parity across all locales. |
| `tests/locale_negotiation_contract.rs`, `tests/system_languages.rs` | Locale negotiation rules. |
| `tests/error_mapping.rs` | Error code to catalog id mapping. |
| `tests/localization/` | Message lookup, formatting and negotiation. |
| `tests/*_ids.rs`, `tests/*_i18n.rs` | Per-screen checks that the ids a UI reads exist in every locale. |

## Subdirectories

| Directory | Purpose |
|---|---|
| `i18n/` | Fluent catalogs, one folder per locale, and the glossary (see `i18n/AGENTS.md`) |
| `src/` | `Localizer`, locale negotiation, error-code mapping and catalog manifest (see `src/AGENTS.md`) |
| `tests/` | Catalog, negotiation and mapping tests (see `tests/AGENTS.md`) |

## Owns

- Embedded Fluent catalogs (`i18n/<lang>/tessera.ftl`), catalog manifest discovery (`src/manifest.rs`: `catalog_ids`, `message_ids`) and `shipped_locales()` derived from the catalog tree.
- `FALLBACK_LOCALE` (`"en"`), `AUTO` (`"auto"`), pure locale negotiation (`LocaleSources`, `LocaleChoice`, `resolve_locale`, `requested_locale_from`, `chosen_locale`, `shipped_locale_for`) and `Localizer` (`src/lib.rs`).
- Domain error code mapping to catalog ids (`layout_error_id`).
- Extension catalogs: an extension registers its own Fluent bundle once with `register_bundles`; `Message::new` and the `Localizer` then resolve its ids. A bundle that defines a core id is refused.

## Must not

- Hold operating-system code, read the process environment (`LANG`, `LC_*`, `TESSERA_LANG`) or read the filesystem at run time. `tessera-app` reads OS locales once and passes `LocaleSources` in.
- Use dots in Fluent message ids, or add a message id without matching keys and placeholders in all 10 catalogs (`error-`, `ui-`, `hud-`, `log-`, `cli-`, `language-`).
- Hold a second fallback locale constant or require Rust code changes to ship a new catalog directory.
- Depend on `tessera-config`, `tessera-settings`, `tessera-ui*`, `tessera-backend*` or `tessera-app`. `tessera-core` never depends on `tessera-i18n`.

## Error model

- Exports no failure enum for message lookup. Missing or malformed runtime lookups fall back to `FALLBACK_LOCALE` (`"en"`) or return the message id itself so error reporting never panics.
- Domain errors stay typed (`thiserror::Error`) in their owning crates (`tessera_core::layout::LayoutError`) and map to catalog ids here.

## Where new code goes

- A new user-visible string: add a lowercase hyphen-separated id (`error-*`, `ui-*`, `hud-*`, `log-*`, `cli-*`, `language-*`) to all 10 `i18n/<lang>/tessera.ftl` catalogs with identical placeholders.
- Mapping a `tessera-core` error code to a catalog id: `src/message.rs` (`layout_error_id`).
- Choosing which message to show: the owning policy crate (`tessera-config`, `tessera-ui`, `tessera-app`), by catalog id.
- Reading the OS locale or environment variables: `tessera-app` (`crates/tessera-app/src/locale.rs` and `crates/tessera-app/src/platform.rs`).

## Testing and focal command

- Contract tests in `crates/tessera-i18n/tests/` verify key and placeholder parity across all 10 locales (`locale_parity`, a test directory), negotiation precedence (`locale_negotiation_contract`) and error mapping (`error_mapping`).
- Build localizers with `Localizer::with_locale` or explicit `LocaleSources` values in tests, never by mutating process environment variables.
- Focal command: `cargo nextest run --locked -p tessera-i18n --test locale_parity --test locale_negotiation_contract`

## Allowed dependencies

- Workspace: `tessera-core`
- External: `fluent`, `fluent-langneg`, `fluent-syntax`, `i18n-embed`, `rust-embed`, `serde`; tests only: `unicode-normalization`

## Known deviations

- None.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
