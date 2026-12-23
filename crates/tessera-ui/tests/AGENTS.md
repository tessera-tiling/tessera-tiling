# crates/tessera-ui/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Integration tests of `tessera-ui`. Each top-level `*.rs` file is its own test target; each directory with a `main.rs` is one target named after the directory. They run on any host with no display, no toolkit and no real OS service: providers are fakes, and surfaces are checked as node trees. `common/` holds modules shared by several targets through `#[path = "../common/mod.rs"]`.

## Key Files
| File | Description |
|---|---|
| `provider_conformance.rs`, `control_plan.rs`, `os_providers_contract_test.rs` | The conformance targets named in the charter's conformance command |
| `core_*.rs` | The core decides what a library would otherwise decide: Escape, hints, layout commands and declarations, text defaults, window minimum fit, preview plan, form width |
| `pages_*.rs`, `surfaces_*.rs` | Page and surface trees and their state: cards, dialogs, notices, permission, previews, folds, HUD, tray (many pinned by `snapshots/`) |
| `preferences_*.rs`, `settings_*.rs`, `spacing_*.rs`, `mouse_*.rs`, `notification_*.rs` | Preferences model, sections, defaults, spacing page, mouse page and notification section |
| `hud_*.rs`, `tray_*.rs`, `preview_*.rs`, `toolkit_*.rs`, `drawn_*.rs` | HUD, tray, preview scene, toolkit model and drawn-value tokens |
| `probe_*.rs`, `conformance_*.rs`, `native_*.rs` | Probes and conformance checks that a provider follows the tree, and the closed native-exception list |
| `plugin_abi.rs`, `provider_selection.rs`, `neutral_ui_model_and_provider_registry_parity.rs` | Plugin ABI, desktop-aware provider selection and registry parity |
| `debug_*.rs`, `error_display.rs`, `shortcut_*.rs`, `rules_*.rs`, `rule_*.rs` | Debug report privacy, typed error `Display`, shortcut conflicts and announcements, rules editing and verdicts |
| `layout_svgs.rs`, `third_party_licenses.rs` | Committed layout SVGs and the third-party licence file |
| `about_content.rs`, `about_gnome_env.rs` | About facts shared by every provider, and the environment tags of a GNOME session |
| `accessibility_checks.rs`, `accessibility_and_model_invariants.rs` | Accessible names and localized text without raw message ids, and rejection of a broken rule selector |
| `preferences_config_defaults.rs`, `preferences_manifest.rs`, `overflow_policy_preferences.rs` | Undecodable preferences, message ids against the catalog, and the overflow policy selector |
| `ux_prefs_polish.rs`, `mouse_controls_unreachable.rs` | Preferences visual details, and mouse controls disabled when no window manager is reached |
| `debug_runtime_facts_injected.rs` | Session facts of the report come from the model, never from the environment |
| `layout_thumbnail.rs`, `unbounded_min_height.rs` | Layout thumbnail raster, and an unbounded minimum height reported without overflow |
| `system_appearance_contract.rs`, `window_contract_reference.rs`, `native_exceptions.rs` | System accent port, window contract against a reference host, and the native-exception list |

## Subdirectories
| Directory | Purpose |
|---|---|
| `snapshots/` | `insta` snapshots of page and surface trees (data, no AGENTS.md) |
| `common/` | Modules shared by several targets, not a target itself (see `common/AGENTS.md`) |
| `action_catalog/` | Action catalog: names, shortcuts, requests, validation (see `action_catalog/AGENTS.md`) |
| `diagnostics/` | Debug summary and divergence sentences (see `diagnostics/AGENTS.md`) |
| `general_page/` | General, Layouts, Shortcuts and narrow-window pages against the GTK tab structure (see `general_page/AGENTS.md`) |
| `pages_about/`, `pages_areas/`, `pages_layouts/`, `pages_layouts_state/` | Page and page-state targets (see each `AGENTS.md`) |
| `pages_rows/`, `pages_rules/`, `pages_rules_state/`, `pages_settings/`, `pages_shell/`, `pages_shortcuts/` | Page and page-state targets (see each `AGENTS.md`) |
| `preferences_navigation/`, `preferences_sections/` | Navigation, search and per-section promises (see each `AGENTS.md`) |
| `preview/` | Preview palette and widget model (see `preview/AGENTS.md`) |
| `rich_page_state/`, `rules_state/` | Rich-page and Rules-page state (see each `AGENTS.md`) |
| `toolkit_factory/`, `toolkit_layout/` | Factory/realizer and layout resolver (see each `AGENTS.md`); `toolkit_layout/golden/` holds golden text data |
| `tray_menu/` | Status tray menu (see `tray_menu/AGENTS.md`) |
| `ui_provider_registry/` | UI provider registry (see `ui_provider_registry/AGENTS.md`) |
| `src_units/` | Module behaviour split out of `src/` (see `src_units/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.
- A new test fails first for the behaviour, not for a missing tool. Never weaken an assertion or mock the implementation to get green.
- Tests open no window; no display or session bus is needed here; a test that did open a window would have to run under `xvfb-run -a dbus-run-session -- cargo nextest run --locked …`.
- Shared fakes and conformance suites come from the dev-only `tessera-ui-test-support` crate; design value tables from `tessera-ui-tables`.
- Snapshots under `snapshots/` change only when the declared tree changes on purpose.

### Testing Requirements
- All: `cargo nextest run --locked -p tessera-ui --all-features`.
- One target: `cargo nextest run --locked -p tessera-ui --test <name>` (file stem or directory name).
- Conformance: `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^provider_conformance::/)) or (binary(=ui_c) and test(/^control_plan::/)) or (binary(=ui_a) and test(/^os_providers_contract_test::/))'`.

### Common Patterns
- Directory targets split into domain-named module files plus `support.rs`.
- Page targets compare a rendered tree dump with a golden text, in every shipped locale (`shipped_locales()`).

## Dependencies

### Internal
`tessera-core`, `tessera-i18n`, `tessera-settings`, `tessera-ui`, dev-only `tessera-ui-test-support` and `tessera-ui-tables`.

### External
`insta` (snapshots), `fluent-syntax`, `serde_json`, `tempfile`, `strum`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
