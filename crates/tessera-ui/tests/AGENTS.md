# crates/tessera-ui/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Integration tests of `tessera-ui`. Four test targets, `ui_a` to `ui_d`, hold every test as a module: a file, or a directory with a `mod.rs`. The `main.rs` of the target declares it. They run on any host with no display, no toolkit and no real OS service: providers are fakes, and surfaces are checked as node trees. `common/` holds modules shared by several targets through `#[path = "../common/mod.rs"]`.

## Key Files
| File | Description |
|---|---|
| `ui_c/provider_conformance.rs`, `ui_c/control_plan.rs`, `ui_a/os_providers_contract_test.rs` | The conformance targets named in the charter's conformance command |
| `core_*.rs` | The core decides what a library would otherwise decide: Escape, hints, layout commands and declarations, text defaults, window minimum fit, preview plan, form width |
| `pages_*.rs`, `surfaces_*.rs` | Page and surface trees and their state: cards, dialogs, notices, permission, previews, folds, HUD, tray (many pinned by `snapshots/`) |
| `preferences_*.rs`, `settings_*.rs`, `spacing_*.rs`, `mouse_*.rs`, `notification_*.rs` | Preferences model, sections, defaults, spacing page, mouse page and notification section |
| `hud_*.rs`, `tray_*.rs`, `preview_*.rs`, `toolkit_*.rs`, `drawn_*.rs` | HUD, tray, preview scene, toolkit model and drawn-value tokens |
| `probe_*.rs`, `conformance_*.rs`, `native_*.rs` | Probes and conformance checks that a provider follows the tree, and the closed native-exception list |
| `ui_c/plugin_abi.rs`, `ui_a/provider_selection.rs`, `ui_b/neutral_ui_model_and_provider_registry_parity.rs` | Plugin ABI, desktop-aware provider selection and registry parity |
| `debug_*.rs`, `ui_b/error_display.rs`, `shortcut_*.rs`, `rules_*.rs`, `rule_*.rs` | Debug report privacy, typed error `Display`, shortcut conflicts and announcements, rules editing and verdicts |
| `ui_c/layout_svgs.rs`, `ui_c/third_party_licenses.rs` | Committed layout SVGs and the third-party licence file |
| `ui_a/about_content.rs`, `ui_b/about_gnome_env.rs` | About facts shared by every provider, and the environment tags of a GNOME session |
| `ui_b/accessibility_checks.rs`, `ui_a/accessibility_and_model_invariants.rs` | Accessible names and localized text without raw message ids, and rejection of a broken rule selector |
| `ui_d/preferences_config_defaults.rs`, `ui_b/preferences_manifest.rs`, `ui_c/overflow_policy_preferences.rs` | Undecodable preferences, message ids against the catalog, and the overflow policy selector |
| `ui_d/ux_prefs_polish.rs`, `ui_d/mouse_controls_unreachable.rs` | Preferences visual details, and mouse controls disabled when no window manager is reached |
| `ui_a/debug_runtime_facts_injected.rs` | Session facts of the report come from the model, never from the environment |
| `ui_d/layout_thumbnail.rs`, `ui_b/unbounded_min_height.rs` | Layout thumbnail raster, and an unbounded minimum height reported without overflow |
| `ui_a/system_appearance_contract.rs`, `ui_a/window_contract_reference.rs`, `ui_a/native_exceptions.rs` | System accent port, window contract against a reference host, and the native-exception list |

## Subdirectories
| Directory | Purpose |
|---|---|
| `ui_a/snapshots/`, `ui_b/snapshots/`, `ui_c/snapshots/`, `ui_d/snapshots/` | `insta` snapshots of page and surface trees (data, no AGENTS.md) |
| `common/` | Modules shared by several targets, not a target itself (see `common/AGENTS.md`) |
| `ui_c/action_catalog/` | Action catalog: names, shortcuts, requests, validation (see `action_catalog/AGENTS.md`) |
| `ui_b/diagnostics/` | Debug summary and divergence sentences (see `diagnostics/AGENTS.md`) |
| `ui_c/general_page/` | General, Layouts, Shortcuts and narrow-window pages against the GTK tab structure (see `general_page/AGENTS.md`) |
| `ui_a/pages_about/`, `ui_b/pages_areas/`, `ui_b/pages_layouts/`, `ui_b/pages_layouts_state/` | Page and page-state modules (see each `AGENTS.md`) |
| `ui_c/pages_rows/`, `ui_d/pages_rules/`, `ui_b/pages_rules_state/`, `ui_a/pages_settings/`, `ui_d/pages_shell/`, `ui_d/pages_shortcuts/` | Page and page-state modules (see each `AGENTS.md`) |
| `ui_c/preferences_navigation/`, `ui_a/preferences_sections/` | Navigation, search and per-section promises (see each `AGENTS.md`) |
| `ui_d/preview/` | Preview palette and widget model (see `preview/AGENTS.md`) |
| `ui_b/rich_page_state/`, `ui_d/rules_state/` | Rich-page and Rules-page state (see each `AGENTS.md`) |
| `ui_c/toolkit_factory/`, `ui_a/toolkit_layout/` | Factory/realizer and layout resolver (see each `AGENTS.md`); `toolkit_layout/golden/` holds golden text data |
| `ui_c/tray_menu/` | Status tray menu (see `tray_menu/AGENTS.md`) |
| `ui_d/ui_provider_registry/` | UI provider registry (see `ui_provider_registry/AGENTS.md`) |
| `ui_c/src_units/` | Module behaviour split out of `src/` (see `src_units/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.
- A new test fails first for the behaviour, not for a missing tool. Never weaken an assertion or mock the implementation to get green.
- Tests open no window; no display or session bus is needed here; a test that did open a window would have to run under `xvfb-run -a dbus-run-session -- cargo nextest run --locked …`.
- Shared fakes and conformance suites come from the dev-only `tessera-ui-test-support` crate; design value tables from `tessera-ui-tables`.
- Snapshots under `snapshots/` change only when the declared tree changes on purpose.

### Testing Requirements
- All: `cargo nextest run --locked -p tessera-ui --all-features`.
- One module: `cargo nextest run --locked -p tessera-ui -E 'test(/^<module>::/)'` (file stem or directory name).
- Conformance: `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^provider_conformance::/)) or (binary(=ui_c) and test(/^control_plan::/)) or (binary(=ui_a) and test(/^os_providers_contract_test::/))'`.

### Common Patterns
- Directory modules split into domain-named module files plus `support.rs`.
- Page modules compare a rendered tree dump with a golden text, in every shipped locale (`shipped_locales()`).

## Dependencies

### Internal
`tessera-core`, `tessera-i18n`, `tessera-settings`, `tessera-ui`, dev-only `tessera-ui-test-support` and `tessera-ui-tables`.

### External
`insta` (snapshots), `fluent-syntax`, `serde_json`, `tempfile`, `strum`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
