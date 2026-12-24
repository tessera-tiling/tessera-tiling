# crates/tessera-ui/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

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
| `common/` | Test modules shared by several targets via `#[path = "../common/mod.rs"] mod common;`. Not a test target itself |
| `ui_c/action_catalog/` | The action catalog: the names it gives, the shortcuts it binds, the actions it requests and the input it validates, without a display |
| `ui_b/diagnostics/` | The debug summary a session shows and the divergence sentences when a window did not follow |
| `ui_c/general_page/` | The General, Layouts, Spacing, AI agents and Shortcuts pages of the neutral model against the structure of the GTK tab: same groups, same controls in the same order, and search anchors that reach a control |
| `ui_b/pages_layouts_state/` | State of the Layouts page: every neutral event it takes, the tree it answers with and what it asks the session for |
| `ui_b/pages_layouts/` | The Layouts page declared once: the cycle gallery, the add choice, cycle keys and the "Where to use" table |
| `ui_b/pages_areas/` | The Areas and windows page declared once from `AreasState`: board, filter, windows of the card shown, selection bar and last-move notice |
| `ui_a/pages_about/` | The About page declared once: identity card, Session card of the snapshot, session warnings and the action group, in every shipped locale |
| `ui_d/pages_shortcuts/` | The Shortcuts page declared once: filter chips, search entry, one row per command with a recorder leaf, conflict banner and the hint above the base combinations |
| `ui_d/pages_shell/` | The Preferences shell tree: stable ids, one navigation item per offered section in navigation order, frames at window size and in the compact form, and the shell state |
| `ui_d/pages_rules/` | The Rules page and the rule editor declared as trees: stable ids, spacing names, one dialog size no form state can shrink, catalog ids read by every node |
| `ui_c/pages_rows/` | The generic rows of a Preferences page: a group per run of controls, a row per control with the node its kind asks for, ids by control id, spacing by name |
| `ui_b/pages_rules_state/` | State of the Rules page and its editor: every neutral event the page and dialog take, the trees they answer with and what they ask the session for |
| `ui_a/pages_settings/` | The settings pages (Application, Appearance, Mouse), the permission consent and the integration group, pinned by id, order, kind and `LayoutSpec` with the frames they solve to, then every state transition their state object owns |
| `ui_c/preferences_navigation/` | Headless coverage of the navigation shell and local search: which sections exist, what the search matches, which control a hit belongs to and where a selection lands |
| `ui_a/preferences_sections/` | Headless coverage of the per-section promises: which adjustments are saved in the configuration, which hold only for the session and which are unavailable |
| `ui_d/preview/` | The neutral preview model: the palette the toolkits paint with, the scene they draw and the pose of every window in it |
| `ui_d/rules_state/` | The Rules page: the list of rules and the edits it takes, the verdict for a window, the areas it groups and the windows it offers to pick |
| `ui_b/rich_page_state/` | Toolkit-independent state of the rich preference pages (layout gallery, rules editor, diagnostics), so it runs on every CI leg |
| `ui_c/toolkit_factory/` | The abstract factory and the realizer: a tree becomes one peer per node, and a changed tree changes the existing peers instead of rebuilding the surface |
| `ui_a/toolkit_layout/` | The layout resolver: structure declared in the tree plus a table of native values gives frames that never overlap, stay inside the viewport and mirror exactly in right-to-left |
| `ui_c/tray_menu/` | The status tray menu: its order, the state line, the exclusive layout choice and the localized texts |
| `ui_d/ui_provider_registry/` | The UI provider registry with fake providers only (no toolkit, no display): the selection chain, forced choices, the reasons recorded for each provider passed over, and the last-resort rule |
| `ui_c/src_units/` | Behaviour of the crate's modules through its public API, split out of `src/` |

## For AI Agents

### Working In This Directory
- Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.
- A new test fails first for the behaviour, not for a missing tool. Never weaken an assertion or mock the implementation to get green.
- Tests open no window; no display or session bus is needed here; a test that did open a window would have to run under `xvfb-run -a dbus-run-session -- cargo nextest run --locked …`.
- Shared fakes and conformance suites come from the dev-only `tessera-ui-test-support` crate; design value tables from `tessera-ui-tables`.
- Snapshots under `snapshots/` change only when the declared tree changes on purpose.
- `ui_c/general_page/`: `narrow.rs` reads `narrow_430.jsonl`; regenerate it only from a new measurement.
- `ui_c/src_units/`: `cargo nextest run --locked -p tessera-ui -E 'binary(=ui_c) and test(/^src_units::/)'`
- `common/`: Helpers only, `#![allow(dead_code)]` because each target uses a subset. A change here affects every target that includes it: `action_catalog`, `pages_rows`, `pages_settings`, `pages_shell`, `pages_shortcuts`, `rich_page_state`, `rules_state`, `tray_menu`, `ui_provider_registry`, and the top-level `plugin_abi`, `provider_selection`, `rules_edit`, `rules_undo`, `tray_menu_localization` and `neutral_ui_model_and_provider_registry_parity`.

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
