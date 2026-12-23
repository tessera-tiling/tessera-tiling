# Tessera Engineering Conventions

Reference by topic. Read the whole file before a Git/GitHub operation.

## Project

What Tessera is and the supported profile: `AGENTS.md`, *What Tessera is*. The product target is not limited to Arch; Arch is the available
validation environment.

## Commands

These commands run in the Cargo workspace; this table is their single source. `mise run ci` runs the local gate with the same cargo commands as the Linux CI job; the `tessera` binary links no UI toolkit, GTK and libadwaita come from the run-time plugin crate `tessera-ui-plugin-gtk`.

| Action | Command |
|---|---|
| Run | `cargo run` |
| Test | `cargo nextest run --locked --workspace --all-targets` |
| Build | `cargo build --workspace --all-targets` |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| Typecheck | `cargo check --workspace --all-targets` |
| Preflight | `cargo fmt --all --check && cargo check --workspace --all-targets && cargo clippy --workspace --all-targets -- -D warnings && cargo nextest run --locked --workspace --all-targets && cargo build --workspace --all-targets` |
| CI | `gh pr checks` when a pull request is open |

## Architecture

- Keep the Cargo workspace flat under `crates/`: one crate per real boundary, no micro-crates. The role table and the split rule below say what a real boundary is.
- Keep `tessera-core` free of GTK, X11, YAML, transport, and other `tessera-*` dependencies.
- The dependency arrow runs one way: `tessera-backend` depends on `tessera-core`, never the reverse — it is a Cargo cycle, not a style rule. `tessera-core` names only its own types (`Rect`, `WindowId`, `Placement`); whoever sits above both translates at the boundary.
- Only `tessera-backend-x11` may depend on `x11rb`; no public crate depends on QuickJS (`rquickjs`).
- Keep tiling policy and shared state protocol-neutral in the pure Rust core.
- Keep X11, EWMH, RandR, and XKB behavior inside the Xfwm4 adapter.
- Report capabilities only when their operation facets are implemented.
- Keep Xfwm4 as the first-release adapter. Tessera never becomes a window manager or compositor and never competes with the session's one: it observes state and requests operations.
- Register backends statically: `tessera-app` builds the compiled-in `BackendRegistry` from static `BackendFactory` values in `NativePlatform::compiled_backends`; never load a backend as a plugin. Select one active backend per session.
- Add another backend only after semantic contract tests and real-session smoke pass.
- Report capabilities per atomic operation. A missing operation is unsupported, never a silent success; a delivered request is not an applied change, only observed state counts as applied. Return explicit unsupported or failed results; NEVER report success through a no-op.
- Keep the rule in a neutral crate and the mechanism in an adapter for every platform-dependent operation (files, process, session, desktop services, own windows), not only window control.
- A new port is a trait or value in a neutral crate with: a capability answer, an explicit unsupported result (never an empty success), a fake, and a contract test in `crates/<crate>/tests/`. Its signature names no toolkit or OS handle (`gtk::*`, `HWND`, `NSWindow`, `zbus::*`, `x11rb::*`).
- Add a dependency at its latest stable release that is at least 3 days old: `cargo info <crate>`, `cargo add`, then `cargo deny check`. `.cargo/config.toml` sets `registry.global-min-publish-age = "3 days"`.
- Treat an application Space as a tiling scope, not an XFCE virtual desktop.
- Keep XFCE's global workspace semantics across RandR outputs.
- Do not claim Wayland support until a compositor adapter — or a compositor-specific control path — passes geometry and event contract tests. The standard protocol does not let a client position another client's window; extensions and compositor IPC differ per compositor and are not evidence until exercised in a real session.
- Compute the applied layout intent through one path, with the configured constraints (margins, minimum sizes, learned floors). The frames sent to the backend, the overflow decisions and the diagnostics read that computation; a second path that must agree with it is a defect. Layout previews are thumbnails, not applied geometry, and are exempt by design.

### Crate roles and the split rule

Every crate has exactly one role, read from its name. `dependency_rules` (`cargo nextest run --locked -p tessera-backend --test dependency_rules`) reads the roles from `crates/tessera-backend/tests/crate_roles.rs` and checks every rule below from `cargo metadata` for the Linux, macOS and Windows triples. A crate that matches no role fails; a new crate is added to the role table in the same commit.

| Role | Crates | May depend on | Linkage | Required test target |
|---|---|---|---|---|
| Contract | `tessera-backend`, `tessera-ui` | the neutral crates of its bounded list | `rlib` | — |
| Adapter | `tessera-backend-<backend>` | `tessera-backend`, `tessera-core`, `tessera-frame`; the shared driver (GNOME and KWin only) | `rlib` | `contract` |
| Shared driver | `tessera-backend-bridge` | `tessera-backend`, `tessera-core`, `tessera-frame` | `rlib` | `contract` |
| Provider | `tessera-ui-gtk`, `-adwaita`, `-qt`, `-macos`, `-windows`, `-iced` | `tessera-ui`, shared toolkit, platform services, value tables, UI neutral crates; never another provider, an adapter or a plugin library | `rlib` | `provider_core_values` |
| Shared toolkit | `tessera-ui-<toolkit>-toolkit` | `tessera-ui`, platform services, value tables, UI neutral crates; never a provider | `rlib` | — |
| Platform services | `tessera-ui-platform-<os>` | `tessera-ui`, value tables, UI neutral crates; never a provider | `rlib` | — |
| Plugin library | `tessera-ui-plugin-<family>` | `tessera-ui` and providers only | `cdylib` only | — |
| Value tables | `tessera-ui-tables` | `tessera-ui` only | `rlib` | — |
| Test support | `tessera-<family>-test-support` | anything of its family; only ever a dev-dependency of its own family or the app | `rlib` | — |
| Build support | `tessera-<family>-build-support` | neutral crates; only ever a build- or dev-dependency | `rlib` | — |
| Composition root | `tessera-app` | anything | binary | — |
| Neutral | the bounded list in `crate_roles.rs` (`tessera-core`, `tessera-settings`, `tessera-config`, ...) | only the crates its entry names | `rlib` | — |

- **Split rule (R1).** A crate exists only when it has two or more workspace consumers, or its role has a boundary the test enforces (neutral bounded list, dev-only test support, build-only build support, `cdylib` plugin library), or it is one leaf of a family (adapter, provider). Anything else is merged into its single consumer.
- **Linkage (R4).** Only plugin libraries are `cdylib`, and only a plugin library links a provider; a provider that is also a plugin library is split into the provider (`rlib`) and `tessera-ui-plugin-<family>`.
- **Test shape (R5).** Each provider owns its `provider_core_values` target and each adapter and the shared driver its `contract` target; a shared crate never runs a provider's or an adapter's conformance for it.
- **Accepted deviations.** A finding is fixed at its root. The only way past a rule is an entry of `ACCEPTED_DEVIATIONS` in `dependency_rules.rs` with its rule, the date it was granted and its reason; the test fails as soon as the finding it excuses is gone, so the entry is deleted in the commit that removes the deviation.

### Provider crate layout

Each `tessera-ui-<toolkit>` crate (`gtk`, `adwaita`, `qt`, `windows`, `macos`, `iced`) uses the same path for a role it has; a crate keeps only roles it needs. The GTK column names files of `tessera-ui-gtk` and of `tessera-ui-gtk-toolkit`, which `tessera-ui-gtk` and `tessera-ui-adwaita` share: `tessera-ui-gtk` holds `lib.rs` and `provider.rs`, the toolkit holds the other roles, and `module_organization_rules` reads both crates as one provider. The iced column names the files `tessera-ui-iced` has today: `module_organization_rules` records each canonical role it still lacks.

| Role | GTK | Adwaita | Qt | Windows | macOS | iced |
|---|---|---|---|---|---|---|
| Module declarations and public re-exports | `lib.rs` | `lib.rs` | `lib.rs` | `lib.rs` | `lib.rs` | `lib.rs` |
| Provider registry entry and adapter | `provider.rs` (in `tessera-ui-gtk`) | `provider.rs` | `provider.rs` | `provider.rs` | `provider.rs` | `provider.rs` |
| Toolkit runtime | `runtime.rs` | `runtime.rs` | `runtime.rs` | `runtime.rs` | `runtime.rs` | `runtime.rs` |
| Toolkit node roles | `profile.rs` | `profile.rs` | `profile.rs` | `profile.rs` | `profile.rs` | `profile.rs` |
| Peer factory and realized tree | `peers.rs`, `peers/` | `peers.rs`, `peers/` | `peers.rs`, `peers/` | `peers.rs`, `peers/` | `peers.rs`, `peers/` | `peers.rs`, `peers/` |
| Preferences window and parts | `preferences.rs`, `preferences/` | `preferences.rs`, `preferences/` | `preferences.rs`, `preferences/` | `preferences.rs`, `preferences/` | `preferences.rs`, `preferences/` | `preferences.rs`, `preferences/` |
| HUD surface | `hud.rs` | `hud.rs` | `hud.rs` | `hud.rs` (the HUD window is in `tessera-ui-platform-windows`) | `hud.rs` | `hud.rs` |
| OS or toolkit mechanism | `platform.rs`, `platform/` | `platform.rs`, `platform/` | `platform.rs`, `platform/` | `platform.rs`, `platform/` | `platform.rs`, `platform/` | `platform.rs`, `platform/` |
| Breeze role-color map | — | — | `palette.rs` | — | — | — |
| Tray-menu thumbnail rasterizer | — | — | — | `tray/thumbnail.rs` | — | — |
| AppKit thumbnail drawing mechanism | — | — | — | — | `platform/thumbnail.rs` | — |
| Application display-name lookup | — | — | — | — | `platform/app_name.rs` | — |

`palette.rs` is Qt-specific because Breeze values are needed where Qt cannot name a theme color. FreeDesktop uses `platform/app_name.rs` for the same application-name role as macOS; both export `app_display_name(&str) -> Option<String>`. Windows has no current caller and gets no invented lookup.

- `provider.rs` holds a provider registry entry and adapter; `runtime.rs` holds a toolkit runtime when it is a distinct role.
- `profile.rs` holds toolkit node roles.
- `preferences/` keeps one name for each part: `window`, `navigation`, `chrome`, `style`, `widgets`, `pictures` (diagrams, previews, rich text), `toast`, `permission`, and `pages/` with one file per page (`about`, `areas`, `layouts`, `rules`, `settings`, `shortcuts`).
- `hud.rs`, `tray.rs` (`tray/icon.rs`, `tray/thumbnail.rs`), `autostart.rs`, `announce.rs` (GTK: `platform/announce.rs`, the AT-SPI mechanism), `notification.rs`, `clipboard.rs`, `translation.rs`, `error.rs`: one file per desktop service, named by the service.
- `platform.rs` and `platform/`: everything that talks to the OS or toolkit library (FFI, loader, bridge, run loop, single-instance lock). `unsafe` and other mechanism live here; the rule stays in the neutral crate.

The layout covers root module names and `mod.rs` absence in all six toolkit providers, plus matching `platform/app_name.rs` in macOS and FreeDesktop. FreeDesktop otherwise has a desktop-service tree, not a toolkit-provider layout. `tessera-ui-plugin-gtk` and `tessera-ui-plugin-qt` contain only the plugin ABI entry point; neither shared crate has provider layout roles.

A module is `foo.rs` with its children in `foo/`, never `foo/mod.rs`; its tests are `foo/tests.rs`.

### Backend adapter layout

Each window-manager backend crate (`tessera-backend-x11`, `-kwin`, `-gnome`, `-macos`, `-windows`) uses the same root path for a role it has: `lib.rs` (module declarations and re-exports), `adapter.rs` (the `BackendFactory` entry), `session.rs` with `session/` (the `SessionDriver`), `client.rs` with `client/` (the transport or OS client seam), `hotkeys.rs`, `contracts.rs` and `error.rs`; protocol internals stay in their own submodule (`xfwm4/`, `package.rs`, `transport.rs`, `protocol.rs`). `tessera-backend-bridge/src/lib.rs` only declares and re-exports. The table names where each role lives today; `module_organization_rules` records each canonical root role a crate still lacks.

| Role | X11 (xfwm4) | KWin | GNOME | macOS | Windows |
|---|---|---|---|---|---|
| Module declarations and re-exports | `lib.rs` | `lib.rs` | `lib.rs` | `lib.rs` | `lib.rs` |
| `BackendFactory` entry | `adapter.rs` | `adapter.rs` | `adapter.rs` | `adapter.rs` | `adapter.rs` |
| `SessionDriver` | `session.rs`, `session/` | `session.rs`, `session/` | `session.rs`, `session/` | `session.rs`, `session/` | `session.rs`, `session/` |
| Transport or OS client seam | `client.rs`, `client/` | `client.rs`, `client/` | `client.rs`, `client/` | `client.rs`, `client/` | `client.rs`, `client/`, `system.rs`, `system/` |
| Global hotkeys | `hotkeys.rs`, `hotkeys/` | `hotkeys.rs` | `hotkeys.rs` | `hotkeys.rs` | `hotkeys.rs` |
| Contract and wire types | `contracts.rs`, `contracts/` | `contracts.rs`, `protocol.rs` | `contracts.rs`, `protocol.rs` | `contracts.rs` | `contracts.rs` |
| Error types | `error.rs` | `error.rs` | `error.rs` | `error.rs` | `error.rs` |

`module_organization_rules` (`cargo nextest run --locked -p tessera-backend --test module_organization_rules`) holds the module rules of every `crates/*/src/` tree on a shrink-only allow-list (`crates/tessera-backend/tests/module_organization_allowlist.txt`): no `foo/mod.rs`, no `#[path]` outside test-only code, production files of at most 600 lines (aim for 500), no non-root module of 20 lines or fewer, no `preferences::pages` import from `tessera-ui/src/view_model/`, the canonical provider and backend roles above, and only existing `src/` paths in `crates/*/AGENTS.md`.

### Platform profiles and consent

- Announce support per complete profile: OS, version, session, integration and architecture. "Linux", "Wayland" or "macOS" alone is not a profile.
- Cover only the latest stable release of each OS and window manager in a Tessera release; pin the exact version in the support manifest and prove it with CI plus a real-session smoke.
- A compositor integration (GNOME Shell extension, KWin script) is installed, enabled and removed by the user, with handshake, health check and version compatibility. Tessera never writes compositor configuration and never installs an integration on its own.
- A persistent permission (macOS Accessibility) requires explicit consent at the point of risk, is revalidated at runtime, and degrades to an explicit unsupported result when revoked.
- Support rests on public, documented platform APIs. Private APIs (macOS `CGS*`, undocumented COM interfaces) are never a support requirement.
- The UI toolkit choice is independent of the window-control backend: Linux keeps GTK, macOS and Windows use native providers.
- A UI provider uses the toolkit's native control for every control; own drawing needs a `Native-Check` record (`AGENTS.md`, *Before you write your own*).

### Configuration preference storage

Preference keys (`CONFIG_KEYS` entries with `KeyKind::Preference`) are stored verbatim in `AppConfig::extra` and decoded by the typed `Preferences` view; they are deliberately not direct `AppConfig` fields.

- `AppConfig` stays constructible with struct literals, which other crates rely on; a new required field would break them.
- `save_config` writes the stored value back verbatim, so `window-resize-step: 10` keeps its integer spelling instead of being canonicalized to `10.0`.
- Read a preference through `AppConfig::preferences` or a scalar accessor (`AppConfig::mouse_swaps_windows`, ...); never reach into `extra` for a preference key in new code.
- `crates/tessera-config/tests/preferences/flags.rs` enforces the contract (`preference_keys_live_in_extra_and_are_read_through_typed_views`, `saved_document_preserves_the_stored_preference_spelling`). Promoting a preference to a typed `Document`/`AppConfig` field must update those tests and justify the spelling and source-compatibility change.

## Compatibility and safety

- Behaviour differences between platforms and unsupported settings are reported to the user, never hidden.
- Keep custom JavaScript without filesystem, process, network, or module-loader access.
- Bound custom JavaScript execution time and memory.
- Reconcile geometry requests with effective frames; do not loop on rejected or clamped requests.
- Keep the backend event stream complete and ordered in the **semantic** sense, not as a replay of protocol events: every state change the core depends on (window set, frames, focus, workspace, layout) reaches it, and emission order is documented where it differs from the protocol's. Coalescing and suppression — frames during a drag, pointer-enter debouncing — are allowed, but must be an explicit, documented policy; a drain that fails partway must not discard events silently.
- Validate configuration, protocol data, and other external inputs at their boundaries.
- i18n exception: the MSI `DowngradeErrorMessage` in `.github/workflows/packages/windows/tessera.wxs` stays English-only, because WiX cannot run tessera-i18n (Fluent does not run inside the MSI). The "every user-facing string through tessera-i18n" rule does not apply to it.
- Use maintained dependencies; do not add `serde_yaml` or `global-hotkey`.
- Every external dependency, existing or new, stays at its latest published version. The version requirement in `Cargo.toml` names that exact version, and `Cargo.lock` resolves to it. Before adding or changing a dependency, check crates.io for the current release, its license, and its MSRV, and keep the workspace MSRV (1.100) satisfied. `cargo update --workspace --locked` must stay green.
- The automated gate (`cargo update` plus a lockfile diff) enforces the latest release **within the declared semver range**: a new patch or minor is picked up automatically, a new **major** is not, because a major bump can change the API and needs a deliberate review. Adopting a new major is a change like any other: update the requirement, migrate the call sites, and run the preflight.

## Tests and release evidence

- Test observable behavior, boundaries, state transitions, and failures.
- Tests check the application only: never a test of CI or workflows, of `scripts/`, of packaging recipes, of release or version plumbing, of git hooks, of the toolchain pin, of documentation text, or of which host or operating system runs.
- Tests live inside the crates, in `crates/<crate>/tests/` or in `#[cfg(test)]` modules, and are written only in Rust. No test lives outside `crates/`, and no test is written in Python or another language. The one exception is the JS harness of the packaged JavaScript (for example the GNOME extension's `main.js`/`extension.js`): its behavior is only provable on a JS engine, so a Rust test in the owning crate drives that harness as a script under test, and the harness is never a standalone test suite.
- Shared integration-test helpers live in `tests/common/mod.rs`, imported with `mod common;`; keep test-local helpers beside tests and use `common/fixtures.rs` only when fixtures are shared.
- Use `#[path]` only when Cargo layout requires it; never cross crate boundaries.
- Put helpers used by multiple crates in their owning crate's `test_support` module behind `test-support`, enabled through dev-dependencies.
- A test that opens a window runs under a private X server and session bus (`xvfb-run -a dbus-run-session -- cargo nextest run --locked …`, as the Linux CI job does), never on the user's display or session bus.
- Packaging and release scripts are not tested from Rust: they live with their own checks under `.github/workflows/packages/` (for example `windows/test_package.py`, run by `mise run ci`). A test that needs an external tool prints an `UNRUN:` line when it is missing; set `TESSERA_REQUIRE_TOOLS` (a comma-separated tool list, or `all`) so that a missing tool fails the test instead.
- A skipped test is never a pass. A test that needs a profile or tool the plain run lacks is `#[ignore = "<reason>"]` (cargo lists it as ignored with the reason); a test that must decide at run time prints a `UNRUN: <reason>` line before returning. Record which ignored tests you ran with `-- --ignored`, in which environment.
- Keep core tests independent of X11; use live tests for backend behavior.
- A test that asserts a filesystem path must compare the path the code actually reports: `save_config` resolves the target first so a symlinked config file keeps working, and the error therefore names the resolved path (macOS resolves `/var` to `/private/var`). Keep the assertion exact.
- Run `mise run ci` on `main` after a merge. A check the host cannot run is `UNRUN`, never a pass. The full CI matrix runs before a merge once pull requests are in use.
- Do not claim cross-distribution support until CI and XFCE/X11 smoke pass on Arch and one non-Arch distribution.
- Keep semantic-release tags, `Cargo.toml`, and the binary-reported version identical.
- Release only artifacts built successfully from the version selected by semantic-release.

## Always Green / Shift Left

- A red gate on `main` is fixed before new work touches that crate.
- Run focused tests before broad validation gates.
- NEVER dismiss a reproducible failure as pre-existing, unrelated to the session, not introduced by your changes, or out of scope. Reproduce it, then fix it or record the command, the output, the file and the blocker when a fix is not reachable.
- Keep unrelated defect fixes in separate commits.

## Discovered defects

- Preserve a failing-before regression test when practical.
- Fix the root cause in shared code instead of suppressing symptoms.
- When the production behaviour is deliberate and documented, fix the environment-dependent assumption in the test instead of changing the behaviour.
- Do not weaken a test to hide a real regression.
- Document external blockers and exact reproduction steps when a fix is not reachable.

## Commit and pull-request rules

- Use Conventional Commits.
- Use pull requests on GitHub; do not push directly to `main`.
- Include the required CI and live-smoke results in pull requests.

The default build is the core. Official packages live below `crates/tessera-pro/`. Core packages must never depend on that folder, including test, build and target dependencies.
