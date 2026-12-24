# tessera-ui

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

`tessera-ui` is the OS-neutral and toolkit-neutral definition of Tessera's user interface. It decides what every surface (Preferences window, HUD, tray menu, notification) shows and how it behaves, as pure data: the preferences model, validation, search, the node tree with its layout and tokens, and the HUD, tray and notification models. It also owns the provider contract (registry, application duty traits), the runtime plugin ABI, and the conformance suite that every UI provider runs. It does not draw anything and has no knowledge of an operating system, a window manager or a GUI toolkit; the `tessera-ui-*` provider crates realize its declarations.

`tessera-ui` decides and every `tessera-ui-*` provider obeys: see "The neutral crates decide, the adapters obey" in the root `AGENTS.md`.

## Main files

|File|Responsibility|
|---|---|
|`src/lib.rs`|Module list, public re-exports, named application actions, and UI error enums.|
|`src/extension.rs`|The UI ports an extension fills: `SectionContribution` (a page `PageSet` opens before the core one), `IconBundle` and its process registry (`register_icons`, `registered_icons`) the providers draw contributed section icons from.|
|`src/preferences/model.rs`|`PreferencesModel`: the values the Preferences window renders.|
|`src/preferences/change.rs`|`PreferencesChange`: the edits a window reports, and their mapping to application actions.|
|`src/preferences/edit.rs`, `src/preferences/edit/`|Turns an edit of one native control into a `PreferencesChange`; `control_id.rs` holds the `ControlId` table, `bounds.rs` the numeric ranges.|
|`src/preferences/parse.rs`|Validation of the text a window reads (numbers, shortcuts, rule lists); invalid input gives a typed, localizable error.|
|`src/preferences/sections.rs`, `src/preferences/sections/`|Section promises and row groups (`SectionId`, `ShortcutSubject`); `destinations.rs`, `mouse.rs`, `shortcuts.rs` list the rows per section.|
|`src/preferences/navigation/`|Section table, local search, anchors and page memory of the window.|
|`src/preferences/pages.rs`, `src/preferences/pages/`|Each page of the window declared as a node tree (`shell.rs`, `rows.rs`, `layouts.rs`, `areas.rs`, `rules.rs`, `shortcuts.rs`, `about.rs`, and others) with its page state.|
|`src/view_model/pages/rules/`, `src/preferences/rule_form/`|Window rules: condition and effect types, Rules page rows and state, rule editor plan, tester, window picker, and the form a rule editor shows.|
|`src/view_model/pages/areas/`|State of the Areas and windows page: selection, filter, move and undo.|
|`src/preferences/layout_cycle.rs`|Layout gallery state: the cycle in use and the change a press asks for.|
|`src/preferences/window_session.rs`|Session state of the open window and the rule for when it may rebuild.|
|`src/preferences/shortcuts.rs`, `src/preferences/shortcuts/chord.rs`, `src/preferences/commands.rs`|Editable shortcut rows, the chord grammar of the recorder, and the command vocabulary by catalog id.|
|`src/preferences/debug.rs`|Redacted, paste-safe diagnostic report.|
|`src/view_model/`|`UiModel`, `PreferencesDraft` with the per-page descriptors (`draft/`), the pure page state (`pages/`), control descriptors (`descriptor.rs`), catalog ids (`ids.rs`), and the HUD overlay state (`hud_model.rs`).|
|`src/toolkit/component.rs`, `src/toolkit/layout.rs`, `src/toolkit/names.rs`|The node tree and its kinds, the pure layout resolver, and the closed set of semantic names (`Spacing`, `Color`, `Text`, `ControlSize`).|
|`src/toolkit/drawn.rs`|The single logical value of every drawn-content token (tokens and measures).|
|`src/toolkit/factory.rs`, `peers.rs`, `realize.rs`, `diff.rs`, `event.rs`, `input.rs`, `id.rs`, `fold.rs`|The factory a library implements, the peer contract, tree realization and diff by node id, neutral events and input, stable ids, and folds.|
|`src/toolkit/hud.rs`, `src/toolkit/tray.rs`|Surfaces that are not a Preferences page: the HUD tree, and the tray and notification trees.|
|`src/toolkit/native_exceptions.rs`, `src/toolkit/reference.rs`|The closed E1 to E5 list with `PEER_TOLERANCE_CEILING`, and the reference tree that peers are compared with.|
|`src/hud/`|HUD display: `place.rs` placement and fit math, `card.rs`, `notice.rs`, `message.rs`.|
|`src/tray/`, `src/tray.rs`|Tray model: menu (`menu.rs`), planned entries (`plan.rs`), shortcut hints, native backend contract, the shell-extension indicator port (`shell_channel.rs`), in-memory and unsupported backends.|
|`src/accent.rs`, `src/system_appearance.rs`|The accent in force and its legible roles; the system appearance port (`SystemAppearanceSource`, `follow_system_appearance`): a provider supplies the platform accent and its change notification, the core re-resolves the accent and refreshes every open surface through the accent listeners (contract: `tests/ui_a/system_appearance_contract.rs`).|
|`src/notification/`|Notification strategy, backend, notifier, body and errors.|
|`src/autostart.rs`|`AutostartProvider`, `AutostartState`, `AutostartError`, and the unsupported provider.|
|`src/provider/`|`UiProviderFactory` (`probe.rs`), `UiRegistry` (`registry.rs`), provider selection, platform and session facts, design.|
|`src/application/`|Application duty traits and `ApplicationHandle` (`src/application.rs`), actions, clipboard, lifecycle, surfaces, timers.|
|`src/plugin.rs`, `src/plugin/validate.rs`|Plugin ABI: header, entry symbol, `export_ui_plugin!`, and the header validation. Only place that may use `unsafe`.|
|`Cargo.toml`|Package manifest: dependencies and features.|
|`build.rs`|Records the compiler version and the source fingerprint that the plugin ABI check compares.|
|`src/preview/`, `src/thumbnail.rs`|Layout preview scene model and the thumbnail raster.|
|`src/brand.rs`, `src/wcag.rs`, `src/stacking.rs`, `src/trust.rs`, `src/redact.rs`, `src/integration.rs`|Brand colours (icon, tray and brand mark only), contrast math, surface stacking, plugin-trust judgement, report redaction, window-manager integration flow.|
|`../tessera-ui-test-support/src/conformance/`, `../tessera-ui-test-support/src/test_support/`|Conformance suite for provider crates (`rows.rs`, `peers.rs`) and test fakes, in the dev-only `tessera-ui-test-support` crate; providers take it as a dev-dependency.|
|`tests/ui_c/provider_conformance.rs`, `tests/ui_c/control_plan.rs`, `tests/ui_a/os_providers_contract_test.rs`|The conformance tests named in the focal commands.|
|`examples/generate_layout_svgs.rs`|Generator for the layout preview SVGs.|

## Subdirectories
| Directory | Purpose |
|---|---|
| `assets/` | Tessera's own artwork: icons, layout SVGs, tray and menu-bar images (see `assets/AGENTS.md`) |
| `examples/` | Holds the single example binary of the crate |
| `src/` | The crate source (see `src/AGENTS.md`) |
| `tests/` | Integration tests, one target per top-level file or per directory with `main.rs` (see `tests/AGENTS.md`) |

## Owns

- `src/preferences/` and `src/view_model/`: see `## Main files`.
- `src/provider/` and `src/application/`: `UiProvider`, `UiProviderFactory`, `UiRegistry`, the application duty traits (`AppLifecycle`, `ActionBus`, `Timers`, `Clipboard`, `HudHost`, `PreferencesHost`, `TrayHost`), `ApplicationHandle`, and the named application actions (`PERMISSIONS_ACTION`, `RESET_LAYOUTS_ACTION`, `SET_LANGUAGE_ACTION` and the rest in `src/lib.rs`).
- `src/plugin.rs`, `src/plugin/` (`plugin.rs` the ABI header and exported entry, `validate.rs` the header checks): the C-ABI v5 plugin contract (`ABI_VERSION = 5`, `ENTRY_SYMBOL = b"tessera_ui_plugin\0"`, `PluginHeader` with the plugin's own `register_sections`, `register_icons` and `register_bundles`, which the loader calls with the sections, icons and message catalogs the binary registered, `ValidatedPlugin`, and `export_ui_plugin!`, which exports `tessera_ui_plugin` and the optional `tessera_ui_plugin_set_language`, `tessera_ui_plugin_set_scheme` and `tessera_ui_plugin_set_accent`). The loader calls the matching function on every loaded plugin after a language, colour scheme or accent change. A plugin without them still loads. This is the only module in the crate allowed to use `unsafe`.
- `src/tray/`, `src/notification/`, and `src/autostart/`: neutral desktop service traits (`TrayProvider`, `ShellIndicatorChannel`, `NotificationStrategy`, `AutostartProvider`) and in-memory test fakes (`InMemoryTrayBackend`, `UnsupportedTrayBackend`).
- `src/hud/`, `src/preview/`, `src/thumbnail.rs`, `src/wcag.rs`, `src/brand.rs`, `src/stacking.rs`, `src/trust.rs`, `src/redact.rs`, and `src/integration.rs`: HUD placement math, layout previews, thumbnail raster, WCAG contrast math, brand constants, window stacking contracts, file-trust rules, report redaction, and compositor integration flows.
- `src/toolkit/`: the neutral node tree of every surface and the closed list of native exceptions.
- The contract that the dev-only `tessera-ui-test-support` crate (`conformance`, `test_support`; never a production dependency) checks: the shared provider conformance suite (`conformance::rows`, `conformance::peers`) that checks every toolkit provider against the same row and control contract. `conformance::peers` also holds the probe (`assert_probe_follows`) and the position tolerance ratchet (`assert_tolerance_ratchet` against `PEER_TOLERANCE_CEILING` in `toolkit/native_exceptions.rs`): a ceiling per library that only falls. `assert_names_follow_tree` checks that each provider takes every peer name from the tree it realized and never repeats a name it knows: the provider realizes `test_support::poisoned(&tree)` (same shape, every key renamed) and the names must move with it.
- Native control rule (`AGENTS.md`, *Before you write your own*): defines neutral control semantics (`ControlKind`) so each toolkit provider binds them to native toolkit widgets first before writing custom drawing code.
- Peer architecture: this crate declares, for every surface, a tree of nodes with stable ids, structure, order, groups and semantic names (`Spacing`, `Color`, `Text`, `ControlSize`), and the single logical value of every drawn-content token. Each provider library only realizes the tree (create, update, remove by id) with one fixed table from name to native value. The closed list E1 to E5 is the only set of visual values that may stay in a library: E1 system semantic colour (`Color`: window background, text, secondary text, disabled text, separator, accent, selection, hover, focus, field, card, sidebar, inset, success, warning, danger, on-accent, on-danger, overlay, on-overlay; every provider table carries all of them, no hex in the core), E2 system font family and text scale, E3 intrinsic control size, E4 protocol and API constants, E5 unit conversion. This crate holds no platform `cfg` for it. Owner-drawn cards use the same tree and tokens.

## This crate commands every `tessera-ui-*` library

Rule stated once in (`AGENTS.md`, *UI rules for `tessera-ui` and `tessera-ui-*`*); this crate holds the rule and each library only implements it.

- A library needs a value or rule that is not here: add it here first, as data of the node or the frame.

## Must not

- Name any concrete toolkit widget or OS handle (`gtk4::*`, `QObject`, `HWND`, `NSView`) or use `unsafe` outside `src/plugin/` (`#![deny(unsafe_code)]`).
- Hold logic tied to an OS or window manager: no `cfg(target_os)` attributes, no `Platform::HOST` or `std::env::consts::OS` branches, no environment variable reads (`#![cfg_attr(not(test), deny(clippy::disallowed_methods))]`), and no direct OS opener calls.
- Depend on a toolkit crate, a backend crate (`tessera-backend*`) or `tessera-config`. Edit the neutral types of `tessera-settings` instead.
- Embed hardcoded English or Portuguese user-facing strings. Every visible string resolves through `tessera-i18n`.
- Hold a second palette, luminance constant, or section table.

## Error Model

- Exports typed `thiserror::Error` enums and structs: `UiError`, `UiRuntimeError`, `UiRuntimeFailure`, `IntegrationError`, `NotificationError`, `LocationFault`, `TrayError`, `TrustError`, `FieldError`, `PickStartError`, `ChangeFailure`, and `AutostartError`.
- Maps domain and validation failures to `tessera-i18n` message IDs (`ui-*`, `error-*`).
- `Display` of these types is the message id and its data, with no translation. The words a reader sees come from `text(&Localizer)`, called where the failure is shown.
- Never names `AppError`, never implements `Display` or `std::error::Error` by hand, and never returns `Result<_, String>`.

## Where new code goes

- Colour is a role (`Color`, `ColorSpec`), never a hex or an RGB literal: a new role goes in `Color` and `Color::ALL`, and every provider table gets its native entry in the same change.
- Any rule that decides what a user sees or edits (section order, offer rules, control validation, HUD tokens, layout previews, WCAG contrast): here, as a pure function of values.
- OS or window-manager presentation facts: pass them in as capability values from `tessera-app`, never as platform branches in this crate.
- Native widgets, styling, and platform mechanisms: place them in the provider crate (`tessera-ui-gtk`, `tessera-ui-gtk-toolkit`, `tessera-ui-adwaita`, `tessera-ui-qt`, `tessera-ui-macos`, `tessera-ui-windows`, or `tessera-ui-platform-freedesktop`).
- `examples/`: The example only calls public `tessera_ui` items (`preview::build_scene`, `preview::svg::render_svg`, `preferences::layout_preview_slug`, `toolkit::drawn::DrawnValues`); keep it that way. It writes under `assets/layouts/`. Tests: `cargo run -p tessera-ui --example generate_layout_svgs`; the output is checked by `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^layout_svgs::/))'`.

## Allowed dependencies

- Workspace: `tessera-core`, `tessera-i18n`, `tessera-settings`.
- External: `percent-encoding`, `serde`, `serde_json`, `strum`, `thiserror`, `tracing`, `unicode-normalization`.
- Dev-dependencies: `fluent-syntax`, `insta`, `rstest`, `tempfile`, `tessera-ui-tables`, `tessera-ui-test-support`.

## Testing & Focal Command

- Focal command: `cargo nextest run --locked -p tessera-ui --all-features`
- Conformance command: `cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^provider_conformance::/)) or (binary(=ui_c) and test(/^control_plan::/)) or (binary(=ui_a) and test(/^os_providers_contract_test::/))'`
- Tests check only Tessera application behavior. Never write tests that inspect source text, documentation files, CI workflows, shell scripts, or host OS state.

## Known deviations
- `src/preferences/navigation/` still mixes several responsibilities. Split it into focused submodules.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
