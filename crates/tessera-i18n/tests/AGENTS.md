# crates/tessera-i18n/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Contract tests of the catalogs and negotiation. `Cargo.toml` sets `autotests = false` and declares exactly four test targets; every other file is a module of one of them.

## Key Files
| File | Description |
|---|---|
| `catalogs.rs` | Test target `catalogs`: `mod`s (by `#[path]`) nearly every top-level `*.rs` file here, plus `localization/main.rs`. |
| `catalog_bundles.rs` | Test target `catalog_bundles`: a registered extension bundle resolves; a bundle that shares an id is refused. |
| `locale_negotiation_contract.rs` | Test target `locale_negotiation_contract`: startup negotiation, `TESSERA_LANG` override, `auto` and English fallback as pure functions. |
| `error_mapping.rs`, `message_ids.rs`, `system_languages.rs`, `shipped_catalogs.rs`, `catalog_discovery.rs`, `orphan_ids.rs` | Error mapping, typed ids, system language chain, embedding fidelity, discovery from the tree, orphan id detection (in `catalogs`). |
| `*_ids.rs`, `*_i18n.rs`, and per-screen files such as `cli_help.rs`, `page_slogan.rs`, `reason_prose.rs` | Per-surface checks that the ids and placeholders a UI reads exist in every locale (in `catalogs`). |
| `about_fold_state_ids.rs` | The fold state words of the Windows About page exist and differ in every locale. |
| `accent_catalog_ids.rs` | Every locale defines the message ids of the accent rows. |
| `application_copy.rs` | Application page helps name no command or variable; the layouts-reset label ends with an ellipsis. |
| `catalog_stress.rs` | Id parity, interpolation and fallback of unknown keys. |
| `catalog_surface_coverage.rs` | Every locale defines every English message id. |
| `count_agreement.rs` | Counted tools and shortcuts agree in number in pt-BR, fr and ru. |
| `form_label.rs` | `ui-form-label` ends with the colon of each language. |
| `gtk_shortcuts_page_ids.rs` | The cancel name of the GTK shortcuts page keeps `{ $action }`. |
| `language_help.rs` | The language field help does not explain the `TESSERA_LANG` override. |
| `layouts_used_notice.rs` | The "layout used" notice names the layout and the area. |
| `license_open_failed.rs` | Every locale says why the license page did not open. |
| `macos_session_shortcuts_ids.rs` | Composed labels of the macOS shortcuts page keep their arguments. |
| `native_formatting.rs` | Argument interpolation, missing arguments, plural forms and concurrent use. |
| `no_isolation_marks.rs` | Formatted text has no bidi isolation marks. |
| `operation_diagnostics.rs` | Operation diagnostic messages are translated and follow the id naming rule. |
| `preferences_navigation_i18n.rs` | Navigation, search and section state ids of Preferences. |
| `preferences_tabs_i18n.rs` | Texts and placeholders of the Preferences tabs. |
| `prototype_english_copy.rs` | The English catalog holds the English text of the prototype. |
| `prototype_parity.rs` | Every prototype id is defined in all ten locales. |
| `provider_log_messages.rs` | Provider log messages exist and render the OS detail. |
| `qt_review_ids.rs` | Key cap and window title ids of Qt keep their placeholders. |
| `qt_shortcuts_ids.rs` | Names of the Qt shortcuts page keep their placeholders. |
| `rule_enabled_keys.rs` | Every locale has the per-rule switch texts. |
| `theme_catalog_ids.rs` | Every locale defines the ids of the theme row. |
| `window_lists_unreadable_i18n.rs` | The warning for unreadable window lists is translated in every locale. |
| `windows_parity_ids.rs` | Ids of the Windows preferences window resolve and keep their placeholders. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `locale_parity/` | Test target `locale_parity` (`path = "tests/locale_parity/main.rs"`): every shipped catalog exposes the Fluent messages and variables of the English one |
| `localization/` | Module tree of the `catalogs` test target (declared in `catalogs.rs` with `#[path = "localization/main.rs"]`): message lookup, formatting and locale negotiation |
| `common/` | Shared test helpers for the i18n test binaries. Each binary includes `mod.rs` and uses only part of it (`#![allow(dead_code)]`) |
| `support/` | Data shared by parity tests |

## For AI Agents

### Working In This Directory
- A new top-level test file must be added to `catalogs.rs` as `#[path = "<file>.rs"] mod <file>;`, otherwise it never runs (`autotests = false`).
- Build localizers with `Localizer::with_locale` or explicit `LocaleSources`; never mutate the process environment.
- `common/`: Keep helpers surface-neutral; `catalogs.rs` allows `clippy::duplicate_mod` because each suite owns its copy.
- `locale_parity/`: A loanword equal to its English text must be listed in `support/borrowed_text.rs`, not special-cased in a test.
- `localization/`: This is not its own test target; run it through `catalogs`.
- `support/`: Add an id here only when the locale genuinely uses the English word; untranslated text is a catalog fix, not a list entry.

### Testing Requirements
`cargo nextest run --locked -p tessera-i18n --test locale_parity --test catalogs --test catalog_bundles --test locale_negotiation_contract`.

### Common Patterns
Iterate `shipped_locales()` and assert per locale; read ids through `tessera_i18n::manifest`.

## Dependencies

### Internal
`tessera-i18n`.

### External
`fluent`, `fluent-syntax`, `unicode-normalization`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
