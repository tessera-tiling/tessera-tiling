# tessera-app

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

`tessera-app` is the composition root and the home of the `tessera` and `tessera-gui` executables. It reads the process environment once, selects the backend and UI provider, wires the lower crates together, parses the CLI, runs the daemon loop and turns lower-level failures into `AppError`. It is not responsible for any rule that a neutral crate can name: tiling, policy, UI model and OS calls belong to the crates below it.

**Mission:** Composition root and main `tessera` executable. It reads the process environment once, chooses the compiled-in backend set and statically registers backend adapters, loads or selects the UI provider, wires `tessera-config` and the extensions the build hands it, drives the daemon event loop and executes the effects returned by neutral state machines.

## Main files

Paths are relative to `crates/tessera-app/`.

| File | Responsibility |
|---|---|
| `src/main.rs`, `src/bin/tessera-gui.rs` | Thin `main` of the `tessera` and `tessera-gui` executables. `tessera-gui` is the Windows GUI-subsystem binary. |
| `Cargo.toml` | Manifest: the `tessera` and `tessera-gui` binaries, the `ui-plugins` and `ui-iced` features, per-OS dependencies and the two `harness = false` macOS test targets. |
| `README.md` | How to run the binary with a UI plugin, where the configuration lives, language choice and the desktop entries. |
| `src/lib.rs` | Crate root: module wiring, `init_logging`, `start_gui`, `start_process`, `run_gui` and the configuration path rules. |
| `src/cli.rs`, `src/cli/args.rs` | The parsed command line (`parse_args`, `Cli`) and the CLI grammar (`clap`, also compiled by `build.rs`). |
| `src/cli/debug_cli/`, `src/cli/service_cli.rs`, `src/cli/gnome_extension.rs` | Handlers of the `debug`, service and `gnome-extension` commands. |
| `build.rs`, `build/cli_assets.rs` | Build-time shell completions, manpage and Windows resources. |
| `src/error/` | `AppError` (`app_error.rs`), the `message_ids` constants (`ids.rs`), fatal messages (`src/error.rs`) and localized refusal text (`reason_text.rs`). |
| `src/locale.rs`, `src/paths.rs` | Locale choice from the environment and the `language` preference. Lookup of configuration and shipped data files. |
| `src/platform.rs`, `src/platform/` | The place for platform `cfg`, environment reads and OS seams: the compiled-in backend set (`NativePlatform::compiled_backends` in each OS file, used by `src/platform.rs` and `entry.rs`), `env.rs`, `dirs/` (base directories), `sync_folder.rs` (machine id bits and the check of the chosen sync folder), `ui.rs` and `ui_plugin.rs` (UI provider choice and plugin loading), `trust.rs`, `service_manager.rs`, `single_instance.rs`, `signals.rs`, `wake.rs`, and one file per OS (`linux.rs`, `macos.rs`, `windows.rs`, `other.rs`). |
| `src/runtime/` | Daemon lifecycle and loop: `daemon.rs`, `poller.rs`, `wakeup.rs` and `wakeup/`, `hud_controller.rs`; the panic hook is in `src/runtime.rs`. |
| `src/wiring.rs`, `src/wiring/` | Session assembly. `wiring.rs`, `startup.rs`, `lifecycle/`, `effects/`, `events/`, `observe/`, `config_store/`, `config_apply.rs`, `preferences/`, `shortcuts/`, `workspace/`, `tray.rs`, `decorations/` and `overflow.rs` connect the neutral crates to the backend, the UI and the configuration. |
| `src/extensions/custom_layouts.rs` | The custom-layout port (`CustomLayoutPort`), its Null Object `NoCustomLayouts` and the neutral layout data. |
| `src/extensions/context_profiles.rs` | The context-profile follower of one session (`ContextProfilePort`, `ObservedContext`) and its Null Object `NoContextProfiles`, under which the base configuration is always in force. The follower, its wall clock and network sources and the `profile` subcommand are in the Pro extension. |
| `src/extensions.rs` `with_session_launcher` | The launcher a window-session restore starts missing applications with; the core build keeps `UnsupportedLauncher`, so a restore places running windows only. The desktop-entry and bundle launchers and the `session` subcommand are in the Pro extension. |
| `src/extensions.rs` `with_sync_folder` | The folder configuration sync publishes to; the core build opens none, so sync stays off and `tessera sync` is refused. The folder on disk and the `sync` subcommand are in the Pro extension. |
| `src/extensions/pages.rs`, `src/wiring/pages.rs` | The page port (`PagePort`) and its Null Object `NoPages`: the state of the Preferences pages an extension contributes, kept opaque in `PreferencesModel::pages` by section slug, and the `PreferencesChange::Contributed` changes those pages send back. `PageHost` is what the session lends the port (implemented by `App` in `src/wiring/pages.rs`). Pro fills the Profiles, Sync and Window sessions pages. |
| `src/extensions/mcp_listener.rs` | The MCP listener port of one session (`McpListenerPort`) and its Null Object `NoMcpListener`, which shows an enabled listener as unavailable in the public build. The listener itself is in the Pro extension, which also contributes the MCP tools the preferences offer (`Extensions::with_mcp_tools`; the core build offers none). |
| `src/control.rs`, `src/control/` | Session side of the daemon control channel: `ControlJob` and `PendingOps` (the jobs the session runs); `control/facts.rs` holds the `SessionFacts` the port reads. |
| `tests/` | Integration tests, one file or directory per topic. The shared drivers and fixtures live in `tessera-app-test-support` (`harness`). |
| `examples/generate_cli_assets.rs` | Writes the completions and manpage from `cli::CliArgs` into `crates/tessera-app/data/` using `build/cli_assets.rs`; run it from the repository root. |

## Subdirectories

| Directory | Purpose |
|---|---|
| `build/` | Build-script helpers: CLI asset generation and Windows App Runtime staging (see `build/AGENTS.md`) |
| `data/` | Shipped desktop, service, manifest, manpage and completion files (see `data/AGENTS.md`) |
| `examples/` | The `generate_cli_assets` example |
| `src/` | Library and binary sources (see `src/AGENTS.md`) |

## Owns

- The compiled-in backend set (`NativePlatform::compiled_backends`, used by `src/platform.rs` and `src/platform/entry.rs`), platform seam (`src/platform/`), base directory lookup (`platform::dirs()`) and runtime Linux UI plugin loading (`libloading` in `src/platform/ui_plugin.rs`). Which adapters are compiled in is decided in `tessera-app`, never in `tessera-backend`.
- The only process environment reads (`std::env::var`, `var_os`, `vars`, `vars_os`, `home_dir`) and the non-adapter platform `cfg` blocks (the recorded exceptions are under Known deviations), confined to `src/platform.rs` and `src/platform/`.
- CLI grammar, shell completions and manpage generation (`build.rs`, `src/cli.rs`, `src/cli/args.rs`, `src/cli/`), daemon lifecycle, signals, single-instance lock and panic hook (`src/runtime/daemon.rs`, `src/runtime/poller.rs`, `src/runtime/wakeup.rs`, `src/runtime.rs`, `src/platform/signals.rs`, `src/platform/single_instance.rs`).
- Subsystem assembly (`src/wiring/`) and explicit user-consent mechanisms (`src/cli/gnome_extension.rs`, `src/platform/gnome.rs`).
- Conversion of lower-level port and adapter errors into `AppError` (`src/error/conversions.rs`), choice of `tessera-i18n` message ids (`message_ids` in `src/error/ids.rs`) and mapping `tessera-config` into core values and neutral preferences.

## Must not

- Hold domain or port policy: dispatcher decisions, poller policy, layout-evaluation state machines, failure streak and threshold, float and hide-tiled verdicts, availability matrices, MCP confirmation policy, overflow rules, HUD text, natural-size memory, retry or backoff.
- Hold locale fallbacks, section or key texts, or UI model logic.
- Read `std::env` outside `src/platform.rs` and `src/platform/`, or place platform `cfg` blocks outside `src/platform*` (the reviewer checks this in the diff; no test reads source code as text).
- Link `gtk4`, `tessera-ui-adwaita` or `tessera-ui-qt` into the production binary at compile time, load backends as dynamic plugins, or move the choice of compiled-in backends out of `tessera-app`.
- Call a toolkit beyond constructing a provider factory, or duplicate a check, parity test or trust rule that another crate owns.

## Error model

- Every error type derives `thiserror::Error`: `AppError` (`src/error/app_error.rs`), `UiRefusal` (`src/cli/debug_cli.rs`), `WakeUnavailable` (`src/runtime/wakeup.rs`), `PlatformDirError` (`src/platform/dirs.rs`), `LinkIntoReplaced` (`src/platform/dirs/legacy.rs`) `OutputIdentitySpaceExhausted` (`src/wiring/observe/outputs.rs`), `SyncError` (`src/wiring/sync/error.rs`) and `ProfileChoiceError` (`src/wiring/profiles.rs`).
- Lower-level crates return their own `thiserror` enums and never name `AppError`. `tessera-app` converts them (constructors in `src/error/conversions.rs`, or `impl From<...> for AppError` beside the caller) and binds each variant to a `tessera-i18n` catalog id in `src/error/`.
- Never return `Result<_, String>` or hand-write `Display` or `Error` impls (the reviewer checks this in the diff; no test reads source code as text).

## Where new code goes

- A rule (what happens, when, why): put it in the lowest neutral crate that can name it (`tessera-core`, `tessera-backend`, `tessera-settings`, `tessera-ui`) as a pure function or state machine. Keep only the call here.
- An OS or window-manager call: put it behind a trait in the adapter crate and select it here.
- A new environment read: read it once in `src/platform.rs` into the session environment value and pass that value down.
- A new CLI verb: add the `clap` grammar in `src/cli/args.rs`, a thin handler here and the logic in the owning crate.
- A new error id: add the constructor in `src/error/conversions.rs` and the `message_ids` constant in `src/error/ids.rs`, with a catalog entry in `tessera-i18n`.
- `examples/`: Includes `src/cli.rs` and `build/cli_assets.rs` with `#[path]`, so it compiles only the grammar, not the library. Tests: `cargo run -p tessera-app --example generate_cli_assets`.

## Session budget

`App` (`src/wiring.rs`) has a limit of 41 fields, and a file under `src/wiring/` a limit of 24 methods of `impl App`. The code is over both limits today, so do not add to either. A new follower of the session is a `SessionComponent` (`src/wiring/session_component.rs`) held as a named field and listed in `App::components` in tick order; it reaches the session only through `SessionContext`, which carries no backend and no UI handle. A follower that needs the whole session (the seat, profile and window-session followers today) stays an `App` step in `TICK` (`src/wiring/input.rs`). Raising either number is a reviewed change to this section.

## Testing and focal command
- Workspace assignment, tray, and behavior preference scenarios run in the `tests/layouts/`, `tests/preferences/` and `tests/lifecycle/` domain targets. Private tray and workspace invariants remain in `src/`.

- End-to-end wiring and CLI tests live in `crates/tessera-app/tests/`; module behaviour reachable through the public API lives in the domain target of its subject (`tests/<domain>/`). `claim_application`, `configure_preferences`, `install_reopen_action` and `REOPEN_BACKEND_ACTION` are `pub` only so `tests/preferences/startup_claim_application.rs` can reach them. The functions the relocated unit tests drive are `pub` for the same reason: custom-layout `native_frames` and `resolve_extension`, the reason-text functions, `platform::{run_launchd_service, run_service_with, reload_at, service_error}` (macOS), the UI-selection steps (`look_to_provider`, `with_configuration`, `marked`, `or_headless`, `HeadlessRuntime`), `report_delivery` and the language and HUD-timeout helpers.
- Run display tests only in a private live session, never on the user's display (CONVENTIONS.md, *Tests and release evidence*).
- Nothing on `App` is `#[doc(hidden)]`: tests reach the session through `App::handle(Input)`, its read accessors and its injection points (clocks, directory flush, feature access, sync folder, operation trace), whose fakes live in `tessera-app-test-support`. A test that needs a crate-private item lives inline under `src/`.
- Focal command: `cargo nextest run --locked -p tessera-app --test commands --test lifecycle -E 'test(/error_localization/)'` (or `cargo nextest run --locked -p tessera-app --test <target>` for a focal integration test). `cargo test` runs only the `harness = false` targets.

## Allowed dependencies

- Workspace: `tessera-backend`, `tessera-backend-gnome`, `tessera-backend-kwin`, `tessera-backend-macos`, `tessera-backend-windows`, `tessera-backend-x11`
- Workspace: `tessera-config`, `tessera-core`, `tessera-i18n`, `tessera-control`, `tessera-logfile`, `tessera-settings`
- Workspace: `tessera-ui`, `tessera-ui-iced` (optional, macOS and Windows), `tessera-ui-macos`, `tessera-ui-platform-freedesktop`, `tessera-ui-platform-macos`, `tessera-ui-platform-windows`, `tessera-ui-windows`
- Workspace, tests only: `tessera-backend-bridge`, `tessera-ui-adwaita`, `tessera-ui-gtk`, `tessera-ui-gtk-toolkit`, `tessera-ui-tables` and the `*-test-support` crates; build script: `tessera-app-build-support`
- External (composition root, CLI, OS and session mechanism): `clap`, `clap_complete`, `clap_mangen`, `ctrlc`, `etcetera`, `getrandom`, `libc`, `libloading`, `open`, `rustix`, `rustls`, `sd-notify`, `semver`, `signal-hook`, `sys-locale`, `thiserror`, `tokio`, `tracing`, `tracing-subscriber`, `ureq`, `windows`, `zbus`
- External (data): `serde`, `serde_json`, `tempfile`; tests only: `assert_cmd`, `predicates`, `proptest`, `rstest`, `futures-lite`, `gdk4-x11`, `gtk4`, `x11rb`

Why `tessera-ui-gtk`, `tessera-ui-gtk-toolkit`, `tessera-ui-adwaita`, `gtk4` and `gdk4-x11` are dev dependencies: the composition-root tests in `tests/` drive the real GTK and libadwaita windows (cross-provider parity, GNOME integration, rule retry). They share the GTK test support through `tessera-ui-linux-test-support`, which reads the X11 surface. Provider-only tests live in the provider crate.

## Known deviations

- GNOME drift check (`src/platform/gnome.rs`): use `tessera-backend-gnome`.
- Session classification (`src/platform/ui.rs`): move the classification to `tessera-backend`.
- Shortcut-collision text (`src/runtime/hud_controller.rs`): move to `tessera-ui`.
- Overflow rule (`src/wiring/overflow.rs`), float verdict, hide-tiled and natural-size memory (`src/wiring/`): move to `tessera-core`.
- Availability matrix and macOS shortcut withholding (`src/wiring/`): move to `tessera-ui` and `tessera-backend-macos`.
- Cross-provider parity tests in `tests/preferences/ui_and_parity/`: they drive the app session or its composition (backend ports, UI providers and platform services together), so no single provider crate can hold them.
- Integration tests in `tests/` gate only Unix-only items with `#[cfg(unix)]`: SIGHUP handling, file modes and the Unix helpers of `tessera-app-test-support`. The `cfg` names this platform limit, not an app branch.
- Platform `cfg` outside `src/platform*` that stays, each because the gated item cannot compile elsewhere (the reason is the platform, not an app branch): `src/cli.rs` module declarations of `gnome_extension`, `kwin_script` and `service_cli` (Linux-only mechanism); `src/wiring/language.rs` and `src/wiring/live_settings.rs` plugin broadcasts (`platform::ui_plugin` exists only on Linux with the `ui-plugins` feature). Test-only gates (`src/paths.rs`, `src/wiring/shortcuts/tests.rs`, `src/wiring/layout_suggestions/tests/suggestion.rs`, `src/wiring/tray/tests/provider.rs`) are exempt.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
