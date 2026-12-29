# Tessera: repository guidance

`CLAUDE.md` is a symlink to this file. Edit only `AGENTS.md`. The guides for users live in the wiki of the public repository `tessera-tiling`; it is not checked out here. The three reference pages of the wiki are made here, in `crates/tessera-app/data/wiki-reference/` (see `crates/tessera-app/data/AGENTS.md`).

## What Tessera is

Tessera is a tiling application. It observes state and asks the session's window manager or compositor to move windows; it never becomes or competes with one. The XFCE on X11 (xfwm4), GNOME, KDE Plasma, macOS and Windows backends are verified (`SupportTier::Verified`); GNOME and KDE Plasma need the user-installed Shell extension or KWin script. A backend is announced as verified only after a verified control/event contract, contract tests and a real-session smoke.

Stack: Rust, GTK 4, X11/EWMH through `x11rb`, QuickJS through `rquickjs`, Serde YAML, Fluent through `i18n-embed`. Domain `tesseratiling.app`, application id `app.tesseratiling.Tessera`.

## Crates

Read `crates/<crate>/AGENTS.md` before editing a crate.

| Crate | Mission | Owns | Must not | Charter |
|---|---|---|---|---|
| `tessera-core` | Protocol-neutral tiling domain | Tiling policy, geometry, placements, layouts, workspaces, `Backoff`, typed `CoreError` codes | Depend on GTK, X11, YAML, Fluent, OS APIs or another `tessera-*` crate | [`crates/tessera-core/AGENTS.md`](crates/tessera-core/AGENTS.md) |
| `tessera-backend` | Backend port and operation driver | Capability facets, `SessionDriver` traits, capability values, event queue, deadline driver, adapter contract tests | Name concrete adapters, load backend plugins, call OS/WM APIs, or choose which adapters are compiled in | [`crates/tessera-backend/AGENTS.md`](crates/tessera-backend/AGENTS.md) |
| `tessera-backend-x11` | `xfwm4` / X11 adapter | X11, EWMH, RandR, XKB and XTest mechanism, window read-back, window writes through `x11rb` | Leak `x11rb` types, hold driver policy or replace `xfwm4` | [`crates/tessera-backend-x11/AGENTS.md`](crates/tessera-backend-x11/AGENTS.md) |
| `tessera-backend-gnome` | Opt-in GNOME Shell Wayland adapter | Extension Unix socket IPC client, peer credential checks, extension hash integrity, accelerator tables | Install or enable the extension without user consent, or link GTK/Mutter | [`crates/tessera-backend-gnome/AGENTS.md`](crates/tessera-backend-gnome/AGENTS.md) |
| `tessera-backend-kwin` | Opt-in KDE Plasma KWin Wayland adapter | KWin script IPC client, D-Bus handshake, script hash integrity, fractional-scale origin math | Install or enable the script without user consent, or block on synchronous D-Bus waits | [`crates/tessera-backend-kwin/AGENTS.md`](crates/tessera-backend-kwin/AGENTS.md) |
| `tessera-backend-macos` | macOS Accessibility and CoreGraphics adapter | Public `AXUIElement` and CoreGraphics window mechanism, event-tap hotkeys, TCC trust checks | Use private macOS APIs (`CGS*`), elevate privileges or run live AX tests outside `app.tesseratiling.Smoke` | [`crates/tessera-backend-macos/AGENTS.md`](crates/tessera-backend-macos/AGENTS.md) |
| `tessera-backend-windows` | Windows 11 User32 and DWM adapter | Win32 `HWND`, DWM cloaking/frame bounds, WinEvent hooks, public `IVirtualDesktopManager` | Use private COM IIDs, undocumented Win32 APIs or claim `WindowWorkspaceMove` | [`crates/tessera-backend-windows/AGENTS.md`](crates/tessera-backend-windows/AGENTS.md) |
| `tessera-backend-bridge` | Shared driver of the GNOME and KWin compositor-extension backends | Shared serde wire types, `BridgeSessionDriver<P: CompositorPlatform>`, paged snapshot/resync core, `ExtensionPolicy` | Become an adapter (no I/O except kernel files under `/proc` and `/sys`, no `BackendFactory`), depend on `tessera-backend-*`, or branch on a compositor name | [`crates/tessera-backend-bridge/AGENTS.md`](crates/tessera-backend-bridge/AGENTS.md) |
| `tessera-frame` | Length-prefixed byte codec for Rust IPC channels | `FrameLimits`, `FrameError`, `read_frame`, `write_frame` | Depend on any `tessera-*` crate, name a channel or open a transport | [`crates/tessera-frame/AGENTS.md`](crates/tessera-frame/AGENTS.md) |
| `tessera-logfile` | Log file of a process whose standard error nobody reads | `LogTee`: standard error teed with a size-rotated, owner-only file | Depend on any `tessera-*` crate, choose the log path or read the environment | [`crates/tessera-logfile/AGENTS.md`](crates/tessera-logfile/AGENTS.md) |
| `tessera-config` | YAML configuration persistence | `AppConfig` codec (`serde-saphyr`, `yaml-edit`), schema diagnostics, unknown-key preservation, atomic writes | Discard unknown fields, use `serde_yaml`, read `std::env` or be depended on by a core crate other than `tessera-app` | [`crates/tessera-config/AGENTS.md`](crates/tessera-config/AGENTS.md) |
| `tessera-settings` | Pure domain model for user settings | `Settings`, `Preferences`, `FloatingBundle`, numeric bounds, defaults, shortcut grammar, pure validation | Read or write files, parse YAML, read `std::env` or depend on UI, backends or `tessera-config` | [`crates/tessera-settings/AGENTS.md`](crates/tessera-settings/AGENTS.md) |
| `tessera-i18n` | Localization catalogs and locale negotiation | Embedded Fluent catalogs for 10 locales, `FALLBACK_LOCALE`, pure negotiation, error-code key maps | Hold OS locale code, read `LANG`/`TESSERA_LANG` or use dots in message ids | [`crates/tessera-i18n/AGENTS.md`](crates/tessera-i18n/AGENTS.md) |
| `tessera-ui` | OS- and toolkit-neutral UI model | Preferences section/key tables, view models, HUD/tray/notification models, WCAG tokens, provider traits, the `tessera_ui_plugin` ABI | Name a toolkit widget, branch on OS/WM, depend on `tessera-config` or use `unsafe` outside `plugin/` | [`crates/tessera-ui/AGENTS.md`](crates/tessera-ui/AGENTS.md) |
| `tessera-ui-tables` | Per-system design value tables | `GnomeHig`, `XfceGreybird`, `Libadwaita`, `QtTable`, `AppKitTable`, `Win32Translation`, `IcedTable`: the native value of every `tessera-ui` name, pure data on any host | Depend on a toolkit, OS API or any crate but `tessera-ui`, use `unsafe`, read the live system | [`crates/tessera-ui-tables/AGENTS.md`](crates/tessera-ui-tables/AGENTS.md) |
| `tessera-ui-platform-freedesktop` (Linux) | FreeDesktop integration | `ksni` SNI tray, `notify-rust` notifications, `.desktop` and systemd user autostart, atomic file writes | Render Preferences or HUD windows, hold notification policy or compile off Linux | [`crates/tessera-ui-platform-freedesktop/AGENTS.md`](crates/tessera-ui-platform-freedesktop/AGENTS.md) |
| `tessera-ui-gtk` (Linux) | Plain GTK 4.18 UI provider | `GtkProvider`: provider id, probe, the application it opens | Draw widgets or depend on another provider | [`crates/tessera-ui-gtk/AGENTS.md`](crates/tessera-ui-gtk/AGENTS.md) |
| `tessera-ui-gtk-toolkit` (Linux) | GTK 4.18 toolkit shared by the GTK and libadwaita providers | Preferences window, `GtkLook` seam, HUD overlay, peers, runtime, AT-SPI announcements | Duplicate `tessera-ui` tables or texts, implement a `UiProviderFactory`, or link Libadwaita at compile time | [`crates/tessera-ui-gtk-toolkit/AGENTS.md`](crates/tessera-ui-gtk-toolkit/AGENTS.md) |
| `tessera-ui-adwaita` (Linux) | Libadwaita look for GNOME | Runtime `libloading` binding to `libadwaita-1.so.0` implementing `GtkLook` | Link `libadwaita` at compile time, panic when absent or duplicate `tessera-ui` appearance logic | [`crates/tessera-ui-adwaita/AGENTS.md`](crates/tessera-ui-adwaita/AGENTS.md) |
| `tessera-ui-plugin-gtk` (Linux) | GTK/Libadwaita runtime library | `cdylib` exporting GTK 4 and Libadwaita providers over `tessera_ui_plugin` | Link backend or tiling crates, define a global allocator or hold UI business logic | [`crates/tessera-ui-plugin-gtk/AGENTS.md`](crates/tessera-ui-plugin-gtk/AGENTS.md) |
| `tessera-ui-iced` | Experimental opt-in iced provider (Linux, macOS, Windows) | `MirrorStore` of live peers, iced/layer-shell HUD | Decide structure, sizes, spaces, colors or order, depend on a backend or `tessera-config`, or use `unsafe` beyond the blocks its charter lists | [`crates/tessera-ui-iced/AGENTS.md`](crates/tessera-ui-iced/AGENTS.md) |
| `tessera-ui-plugin-iced` (Linux) | iced runtime library | `cdylib` `libtessera_ui_plugin_iced.so` exporting `IcedProvider::SYSTEM` over `tessera_ui_plugin` | Compile off Linux, hold UI rules or strings, declare a global allocator or depend on core, settings, config, i18n or a backend | [`crates/tessera-ui-plugin-iced/AGENTS.md`](crates/tessera-ui-plugin-iced/AGENTS.md) |
| `tessera-ui-qt` (Linux) | Qt 6 / QML / Kirigami UI provider | C++/QML bridge (`cxx-qt`), Kirigami Preferences/HUD for KDE Plasma | Hardcode QML prose, link backends, duplicate `tessera-ui` tables, build off Linux or be a `cdylib` | [`crates/tessera-ui-qt/AGENTS.md`](crates/tessera-ui-qt/AGENTS.md) |
| `tessera-ui-plugin-qt` (Linux) | Qt runtime library | `cdylib` `libtessera_ui_plugin_qt.so` exporting `QtProvider` over `tessera_ui_plugin` | Compile off Linux, hold UI rules, widgets or strings, declare a global allocator or depend on anything but `tessera-ui` and `tessera-ui-qt` | [`crates/tessera-ui-plugin-qt/AGENTS.md`](crates/tessera-ui-plugin-qt/AGENTS.md) |
| `tessera-ui-macos` (macOS) | Native AppKit UI provider | Preferences window, `NSPanel` HUD, notice thumbnail, AppKit peers | Use private macOS APIs, touch AppKit views off the main thread or hold OS services | [`crates/tessera-ui-macos/AGENTS.md`](crates/tessera-ui-macos/AGENTS.md) |
| `tessera-ui-platform-macos` (macOS) | macOS OS services shared by providers | `NSStatusItem` tray, `UserNotifications`, `LaunchAgents` autostart, run loop and main menu, layout thumbnails | Depend on a provider, render Preferences or hold UI policy | [`crates/tessera-ui-platform-macos/AGENTS.md`](crates/tessera-ui-platform-macos/AGENTS.md) |
| `tessera-ui-windows` (Windows) | Native WinUI 3 UI provider | WinUI 3 Preferences window (`windows-reactor`), Fluent peers | Hold Windows OS services or draw a Preferences control WinUI 3 already has | [`crates/tessera-ui-windows/AGENTS.md`](crates/tessera-ui-windows/AGENTS.md) |
| `tessera-ui-platform-windows` (Windows) | Windows OS services shared by providers | Notification-area tray and flyout, `AppNotification` toasts, `HKCU\...\Run` autostart, HUD window, Win32 runtime, clipboard, single-instance mutex, fatal alert, GDI/FFI | Depend on a provider, render Preferences, leak GDI handles, or hold UI policy | [`crates/tessera-ui-platform-windows/AGENTS.md`](crates/tessera-ui-platform-windows/AGENTS.md) |
| `tessera-control` | Daemon control contract | `Request`, `Response`, title-free session views, mutation `Expectation`, `read_response`, the Unix peer UID check | Depend on any `tessera-*` crate except `tessera-core`, run a window operation, open a socket or expose a window title | [`crates/tessera-control/AGENTS.md`](crates/tessera-control/AGENTS.md) |
| `tessera-backend-test-support` | Shared test support for backend ports and adapters (dev-only) | `FakeClock`, adapter contract suites, live-session runner | Be a production dependency, name an adapter or the bridge (adapter doubles live in each adapter behind its `test-doubles` feature), or be published | [`crates/tessera-backend-test-support/AGENTS.md`](crates/tessera-backend-test-support/AGENTS.md) |
| `tessera-ui-test-support` | Shared test support for UI models and providers (dev-only) | Provider conformance suites, adapter fakes | Be a production dependency or be published | [`crates/tessera-ui-test-support/AGENTS.md`](crates/tessera-ui-test-support/AGENTS.md) |
| `tessera-app-test-support` | Shared test support for application-level behavior tests (dev-only) | Shared assertions, fakes and the integration-test harness of `tessera-app` | Be a production dependency or be published | [`crates/tessera-app-test-support/AGENTS.md`](crates/tessera-app-test-support/AGENTS.md) |
| `tessera-ui-linux-test-support` (Linux) | Shared GTK test support for the GTK-family providers and the app (dev-only) | Widget walkers, fakes, audits, live HUD capture and reload scenarios | Be a production dependency or be published | [`crates/tessera-ui-linux-test-support/AGENTS.md`](crates/tessera-ui-linux-test-support/AGENTS.md) |
| `tessera-app-build-support` | Build-time helpers of `tessera-app` | Staging of the Windows App Runtime and the resources of the Windows executables | Depend on any `tessera-*` crate, be a normal dependency of a runtime crate, or be published | [`crates/tessera-app-build-support/AGENTS.md`](crates/tessera-app-build-support/AGENTS.md) |
| `tessera-app` | Composition root and `tessera` binary | Compiled-in backend set (`NativePlatform::compiled_backends`), `src/platform*` env/OS seam, CLI, daemon loop, `AppError` conversion | Hold domain/port policy, read `std::env` outside `src/platform*` or link GTK/Qt at compile time | [`crates/tessera-app/AGENTS.md`](crates/tessera-app/AGENTS.md) |

The seven packages of Tessera Pro are in `crates/tessera-pro/` under the Elastic License 2.0 (see [`crates/tessera-pro/AGENTS.md`](crates/tessera-pro/AGENTS.md)). The core is GPL-3.0-or-later.

## Directories

| Directory | Purpose |
|---|---|
| `crates/` | Every workspace crate (see `crates/AGENTS.md` and each crate's charter) |
| `.github/` | CI workflows, composite actions, session containers and the packaging scripts (see `.github/AGENTS.md`) |
| `.cargo/`, `.config/` | Cargo settings (`global-min-publish-age`) and tool configuration |

Nested `AGENTS.md` files carry a `**Parent context:**` line; read the nearest one before editing a directory.

## Architecture

### The neutral crates decide, the adapters obey

This rule comes before every other rule of this section.

- `tessera-backend` and `tessera-ui` hold the rules. `tessera-backend-*` and `tessera-ui-*` only carry them out.
- A `tessera-ui-*` crate has no size, radius, distance, colour, text, order, step, visibility condition or meaning of a press of its own. It reads them from `tessera-ui` and draws them with its toolkit.
- A `tessera-backend-*` crate has no policy, retry rule, order of operations or judgement of a result of its own. It reports facts and runs the operation that `tessera-backend` asks for.
- A difference between systems is a value that the neutral crate holds for that system, not a condition in the adapter.
- An adapter keeps only what its toolkit, window manager or OS does by itself: the native control, its focus and animation, the accessibility bridge, the protocol.
- Fix a fault in the neutral crate first, also when it was seen on one system only. Change an adapter only when it does not follow the rule or when its mechanism is at fault.
- Test the rule once in the neutral crate. The conformance and contract suites prove that every adapter follows it.

### Boundaries

- Tiling policy is protocol-neutral and lives in the core. Backend protocol details stay out of it.
- Backends expose capability facets and values through `tessera-backend`, one active adapter per session. Each adapter's `BackendFactory` declares its `BackendSlug`, aliases and `SupportTier`; `tessera-backend` holds the generic `BackendRegistry` of static factories, and `tessera-app` alone chooses which adapters are compiled in (`NativePlatform::compiled_backends`, one per OS in `src/platform/`). Backends are never loaded as plugins.
- Crate dependency rules are an executable test: `cargo nextest run --locked -p tessera-backend --test dependency_rules` (backends depend only downward, UI crates never on a backend, the bridge only for GNOME/KWin/app). A forbidden edge is fixed at its root; the test lists no exception except a dated, reasoned entry that fails once the edge is gone.
- Facets are atomic per operation and optional. A missing capability is reported as unsupported, never as success. A mutation counts as applied only when the resulting state is observed; a delivered request is not an applied change.
- Platform-dependent behaviour follows the same split: the rule lives in a neutral crate, each OS, window manager or toolkit supplies only the mechanism behind a trait or a value the composition root injects.
- A platform `cfg` (`cfg`, `cfg!` or `cfg_attr` naming `target_os`, `target_env`, `target_abi`, `target_vendor`, `target_family`, `unix` or `windows`) is allowed only in `crates/tessera-app/src/platform.rs`, `crates/tessera-app/src/platform/` and the adapter/mechanism crates (`tessera-backend-<name>`, `tessera-ui-<name>`), plus tests and build scripts. Any other file needs its reason recorded in its crate's `AGENTS.md`. Neutral crates ask for the platform as a value (`tessera_ui::Platform`).
- The process environment (`std::env::var`, `var_os`, `vars`, `vars_os`, `home_dir`) is read only by the composition root and passed down as a value; `clippy.toml` forbids these calls elsewhere. Tests, test/preview harnesses, build scripts, and a toolkit/mechanism crate reading its own toolkit variable (such as `GTK_THEME` in `tessera-ui-gtk-toolkit`) are exempt.
- A new port is a trait or value in a neutral crate with a capability answer, an explicit unsupported result, a fake and a contract test under `crates/<crate>/tests/`. Its signature names no toolkit or OS handle.
- Errors are types. Ports, adapters and mechanisms return their own `thiserror` enum and never name `AppError`; the composition root converts it and picks the message id. No hand-written `Display`/`Error` impls. `Display` is the message id and its data, never translated text. No new `Result<_, String>` in crate `src/` (tests, test harnesses, and build scripts are exempt).
- A changed signature migrates every caller, fixture and export in the same commit. No shims, aliases or compatibility re-exports.
- Code comments never reference plans, task ids or process.

## Dependencies

Add a dependency only when needed. Use the latest stable release that is at least 3 days old (`cargo info <crate>`), add it with `cargo add -p <package> <crate>@<version>`, then run `cargo deny check`. `.cargo/config.toml` sets `registry.global-min-publish-age = "3 days"`, so Cargo will not resolve younger releases. An urgent security fix may override it once: `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update -p <crate> --precise <version>`.

## Tests

- Build on the native system: the Mac builds macOS only, the Linux host builds Linux (also in containers), and Windows builds on its Windows machines. No Nightly, Zig or Linux builds on the Mac for this workflow. Use the pinned stable Rust toolchain. Keep Mac incremental builds warm for routine work; a clean gate is explicit.
- Build each commit once per compatible target, profile and feature set. Run `cargo nextest archive --locked` on the producer; desktops, VMs, agents and CI slices run `cargo nextest run --archive-file` without `--locked` or install the matching package without compiling. Report the exact commit and build host. Keep distinct native builds when their architecture or libraries do not match; an unavailable required run is UNRUN. Pass this rule to every subagent.
- Before starting or resuming builds from a worktree, read the current workspace-root `AGENTS.md`. Give every new or resumed subagent the native build and artifact reuse rules. Reject verification from a prohibited build or a replay with unknown provenance.
- Compare cache or linker changes one at a time against current Cargo and the system's default linker, with isolated measurement targets. Do not change the default before measuring a benefit on its route.
- Tests are Rust only, inside the crates (`crates/<crate>/tests/` or `#[cfg(test)]`). The one exception is the JS harness of the packaged JavaScript, driven by a Rust test.
- Tests check the behaviour of Tessera's own code. Do not test CI, workflows, shell scripts, packaging, release plumbing, git hooks, the toolchain pin, documentation text, or which host runs the test. Do not read source files or design mockups as text in a test.
- A new test fails first for the behaviour, not for a missing tool. Never weaken an assertion or mock the implementation to get green.
- A test that opens a window runs only under a private X server and session bus (`xvfb-run -a dbus-run-session -- cargo nextest run --locked …`, as the Linux CI job does), never on the user's display or session bus. A missing tool (exit 3) means the test did not run; a skipped test is not a pass.
- Never run `pkill -f` or `killall` with a text pattern. Stop only the process group you started (`kill -- -<pgid>`).
- Authoring: assertions come from `pretty_assertions`, re-exported by the `*-test-support` crates (`use tessera_backend_test_support::{assert_eq, assert_ne}`); input tables and duplicated builders are `rstest` `#[case::name]` tables and named `#[fixture]`s; fakes are hand-written and state-based in the `*-test-support` crates. `mockall` is allowed only for one narrow port whose interaction a fake cannot express, with a design note and an entry in the allow-list of `crates/tessera-backend/tests/test_architecture_allowlist.txt`. `serial_test` is not used: remove the shared state (injected clock, `TempDir`, per-test ports) instead. `test_architecture_rules` rejects both crates in a `[dev-dependencies]` section without that entry.

### Prototype parity

A Preferences UI change passes the prototype parity gate for each provider it touches. Each FAIL is a bug and needs a bug change.

### macOS Accessibility

Every run that needs the Accessibility permission packages Tessera with `TESSERA_BUNDLE_ID=app.tesseratiling.Smoke` and `TESSERA_CODESIGN_IDENTITY="Tessera Local Signing"` (`.github/workflows/packages/macos/bundle-app.sh` or `bundle-test-app.sh`) and launches it with `open -n --env …` under `lockf -k /tmp/tessera-mac-ax.lock`, with private HOME/XDG/TMPDIR. Never use another bundle id, an ad-hoc signed bundle, or a bare `cargo test` or example binary that asks for Accessibility: each leaves a stale entry in System Settings that must be removed by hand. Never run a granted test bundle from a terminal.

## Before you write your own

Use what is native or already exists; create only when nothing does. Stop at the first step that answers.

1. **The native control of the profile's toolkit.** GNOME: GTK 4 and libadwaita. XFCE: GTK 4 without libadwaita. KDE: Qt Quick Controls, Kirigami and Kirigami Addons. macOS: AppKit. Windows: Win32 common controls (comctl32 v6) for tray, HUD and autostart; Preferences moves to WinUI 3 through `windows-reactor` inside `tessera-ui-windows`. Cards that show application content are drawn with the structure and tokens of `tessera-ui`. Check the toolkit's documentation.
2. **A component already in the repository.** `rg -n '<name or role>' crates/tessera-ui crates/<provider crate>`.
3. **A maintained community crate**, over a custom implementation. In use: `etcetera` (base directories, read once behind `platform::dirs()`), `ksni` (SNI tray), `tempfile` (atomic writes), `glob-match`, `freedesktop-desktop-entry`, `open`, `tracing` and `tracing-subscriber`, `fluent` + `i18n-embed`, `serde-saphyr`, `x11rb`, `thiserror`.
4. **Your own code**, only with this record in the commit body:

   ```
   Native-Check: <toolkit> <control you checked> — <documentation URL> — <reason>: <one line>
   Repo-Check: rg '<pattern>' <paths> → no match
   ```

   Reasons: `ABSENT` (the toolkit has no such control in the supported version), `CONTENT` (content the application draws: layout thumbnail, diagram, brand colour), `A11Y <test name>` (the native control fails an existing accessibility test), or an explicit user decision to draw it.

Where a native control and a design mockup differ, the native control stays.

### UI rules for `tessera-ui` and `tessera-ui-*`

- **Values.** A `tessera-ui-*` library only chooses which native component to use. Position, order, group, alignment and the semantic name of every space, size, text style and colour are declared once in `tessera-ui`. The library holds one fixed table from semantic name to native value. The only visual values that stay in a library are: system semantic colours, the system font family and the user's text scale, the intrinsic size of a native control, protocol and API constants (for example the tray `PIXMAP_SIZES`), and unit conversion.
- **State.** `tessera-ui` holds the state of every surface in one state object: each value the user sees, each default, which dialog is open. A library keeps no value, writes no default, decides no rule, and never reads a native control back to learn state. It sends a neutral event; `tessera-ui` changes the state and the tree. Only the caret, text selection, scroll position, focus and a drag in progress stay in the native control.
- **Commands.** The core commands. `tessera-ui` decides every position, order, group, size, spacing, wrap or stack, framing, placement, dialog behaviour (modal, Escape, resize), text, default and state. A library only picks the native widget that obeys.

## Internationalization

- Every user-facing message goes through the i18n layer. No hardcoded strings in configuration diagnostics, preferences, HUD, tray/desktop entries, CLI output or window-manager error reporting.
- Ten locales: `en` (default/fallback), `pt-BR`, `es`, `fr`, `de`, `it`, `ru`, `zh-CN`, `ja`, `ko`. Adding a language is a new catalog directory, never code changes. Every message id exists in all 10 catalogs.
- Library: `i18n-embed` + `fluent`. Do not add a second i18n library.
- Catalogs and locale negotiation live in `crates/tessera-i18n/`; other crates depend on it and never embed `.ftl` files. Catalogs are `crates/tessera-i18n/i18n/<lang>/tessera.ftl`.
- Message ids are lowercase, hyphen-separated, no dots, and start with `error-`, `ui-`, `hud-`, `log-` (log only), `cli-` or `language-`.
- `tessera-core` produces typed errors and codes, never localized prose, and does not depend on `tessera-i18n` or Fluent. Presentation crates map codes to catalog keys.
- Locale resolution order: `TESSERA_LANG`, the `language` preference (unless `auto`, the default), the system's preferred languages (first one Tessera ships), then `en`. The composition root reads the system list once and injects it; `tessera-i18n` holds no OS code. A regional variant or script collapses onto its language's catalog (`es_MX` → `es`, `pt_PT` → `pt-BR`, `zh_SG` → `zh-CN`); a language without a catalog resolves to `en`. An unknown `language` value is reported, kept in the file, and read as `auto`. `--help` and `--version` run before the configuration is read and use the environment alone. Only the composition root reads `TESSERA_SYSTEM_LANGUAGES`, which replaces the system list with colon-separated tags in preference order; tests use it because macOS takes the list from Apple preferred languages, not `LC_*` or `LANG`.
- Check: `cargo nextest run --locked -p tessera-i18n --test locale_parity`.

## Commits

Conventional Commits, signed (`git commit -S`), staged by explicit path (`git add <path>`; never `git add -A`, `git add .` or `git commit -a`). If signing fails, stop and fix it; never disable it. Work starts from `beta`: branch from it and open the pull request against it. A release is promoted by merging `beta` into `rc` and `rc` into `main`. The PR title follows the same format as a commit. Automated agents must not commit, push or sync without explicit authorization. Do not include credentials or `.env` files. Do not edit `CHANGELOG.md`: semantic-release writes it from the commit messages.

## Never

- Never replace or compete with xfwm4.
- Never claim Wayland or another backend without its verified control/event contract.
- Never use dynamic backend plugins, or report unsupported operations as success.
- Never treat a delivered request as an applied change.
- Never add a platform `cfg` or native call to a neutral crate (`tessera-core`, `tessera-backend`, `tessera-config`, `tessera-settings`, `tessera-i18n`, `tessera-ui`) or to `tessera-app` outside `src/platform*`; add a port and an adapter (tests and build scripts are exempt).
- Never read the process environment outside `crates/tessera-app/src/platform*` (except tests, test/preview harnesses, build scripts, and a toolkit/mechanism crate's own toolkit variable); take it from `platform::dirs()`, `SessionEnvironment` or a parameter.
- Never return `Result<_, String>` from new non-test/non-harness/non-build-script code, or `AppError` from a port, adapter or mechanism.
- Never add a dependency below the latest stable release that is at least 3 days old.
- Never install or enable a compositor integration (GNOME Shell extension, KWin script) or request a persistent permission (macOS Accessibility) without explicit user consent.
- Never require private platform APIs (macOS `CGS*`, private COM interfaces).
- Never discard unsupported configuration fields.
- Never create a GitHub repository, remote, release or other external artifact without an explicit target.

## Key Files

| File | Description |
|---|---|
| `Cargo.toml`, `Cargo.lock` | Workspace manifest and lock file |
| `rust-toolchain.toml`, `mise.toml` | Pinned Rust toolchain; pinned tools and tasks |
| `clippy.toml`, `deny.toml`, `_typos.toml` | Lint bans, `cargo-deny` policy, spell-check exceptions |
| `Cross.toml` | `cross` images for Linux targets |
| `about.toml`, `about.hbs`, `THIRD_PARTY_LICENSES.txt` | `cargo-about` configuration, template and generated notices |
| `.pre-commit-config.yaml`, `.gitleaks.toml`, `.gitmessage` | Pre-commit hooks, secret scan exceptions, commit message template |
| `.releaserc.json` | semantic-release configuration |
| `.gitignore`, `.gitattributes`, `.dockerignore` | Ignored files, line endings and binary types, container build context |
| `README.md`, `CONTRIBUTING.md`, `CONVENTIONS.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md` | Project introduction, contribution and engineering rules, conduct, security policy |
| `LICENSE`, `LICENSE-EXCEPTION.md` | GPL-3.0 text and the additional permission under its section 7 |

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.

The default build is the core. Official packages live below `crates/tessera-pro/`. Core packages must never depend on that folder, including test, build and target dependencies.
