# Changelog

# [0.1.0-alpha.1](https://github.com/tessera-tiling/tessera-tiling-src/compare/0.0.0...0.1.0-alpha.1) (2026-12-11)


### Bug Fixes

* **macos:** adapt the window to the controller's reopen, editor sheets, refused toggles; rewrite tests that pinned the old rebuild ([b779295](https://github.com/tessera-tiling/tessera-tiling-src/commit/b779295fca2f76dfb809efad8b40fc2e37875b36))
* **macos:** announce a page outcome once ([7fbeb71](https://github.com/tessera-tiling/tessera-tiling-src/commit/7fbeb7167dd5a3745b272ade7d6ef447b5416d56))
* **macos:** reload and saves update the window in place; tests follow the controller contract ([3f30e13](https://github.com/tessera-tiling/tessera-tiling-src/commit/3f30e13cda5408d4dea9f11cfbf30f72cf884700))
* **macos:** route notices and header through the window controller ([faf566a](https://github.com/tessera-tiling/tessera-tiling-src/commit/faf566a2497a777c3771731cca935f3a8675a479))
* **macos:** skip an announcement only for a live note that already says it ([ff564f1](https://github.com/tessera-tiling/tessera-tiling-src/commit/ff564f159a6d7afc9ddc61007263b0f33212329c))
* **macos:** the page test source lists windows like the window does ([edd7f50](https://github.com/tessera-tiling/tessera-tiling-src/commit/edd7f50d8b7b01ff89670c22e2251476aa583958))
* **macos:** use the relocated window conformance harness ([fb8bb95](https://github.com/tessera-tiling/tessera-tiling-src/commit/fb8bb956dbb6c3b7ca42c8a590ad7a4bc6253951))
* **release:** build the release commit payload from files ([c8956c8](https://github.com/tessera-tiling/tessera-tiling-src/commit/c8956c87144ae142fc7f3c3845d1b739bf485862))
* **release:** LF checkout, git safe.directory in containers, dSYM debug info ([03c4bf0](https://github.com/tessera-tiling/tessera-tiling-src/commit/03c4bf0ccb29ebcf577123781a481dde0aacb555))
* **ui-gtk-toolkit,ui-adwaita:** refresh shown window on open and migrate reload/focus tests ([cc6cdfe](https://github.com/tessera-tiling/tessera-tiling-src/commit/cc6cdfe7e784717c718c394607e2671b77471a0c))
* **ui-gtk-toolkit:** a page the stack is moved to is the reader picking its section ([37d93e6](https://github.com/tessera-tiling/tessera-tiling-src/commit/37d93e6c0e868128dc8444999cdbe6ddc1ec718f))
* **ui-gtk:** hold the preferences window weakly and show pages before reading them ([ec7170b](https://github.com/tessera-tiling/tessera-tiling-src/commit/ec7170b5c144e150b5a87581d28be7018bedad9b))
* **ui-gtk:** honor snapshot active_tab on fresh open and show pages in chrome tests ([61ef5fe](https://github.com/tessera-tiling/tessera-tiling-src/commit/61ef5fed5ce08e9ecbb347905bd19ed1cf013ea2))
* **ui-gtk:** preserve preferences focus and page lifetime ([72b1d59](https://github.com/tessera-tiling/tessera-tiling-src/commit/72b1d59ff64f52f39cd52f79aca83f3b62ae38c0))
* **ui-macos:** import the AppKit menu only on macOS ([4cf127a](https://github.com/tessera-tiling/tessera-tiling-src/commit/4cf127a3fda4f5c5be390a8be531a6d6c6047dee))
* **ui-qt:** complete the Where to use skip in rows_of_tree ([0184e3b](https://github.com/tessera-tiling/tessera-tiling-src/commit/0184e3ba2d0547393c8ac7f379266960e960ddfb))
* **ui-qt:** drop leaked Preferences window, guard section echo, align rows_conform with core pages ([9127b9a](https://github.com/tessera-tiling/tessera-tiling-src/commit/9127b9a2976903a0cd29da39b55a1504ca03ee0d))
* **ui-qt:** leave the About cards' rows out of the page rows ([f29f3f6](https://github.com/tessera-tiling/tessera-tiling-src/commit/f29f3f6adb31f7d844e05d3b93084c3b40f9e0da))
* **ui-qt:** leave the Where to use group out of the page rows ([496c63b](https://github.com/tessera-tiling/tessera-tiling-src/commit/496c63b5c145bc5d0bfee325a28c14ca14aeecb4))
* **ui-qt:** project nested row controls, box-only folds, and live page trees ([e15fcc7](https://github.com/tessera-tiling/tessera-tiling-src/commit/e15fcc742bf989c173c404c280f4faf78b48de01))
* **ui-qt:** skip cycle and custom subtrees owned by LayoutGalleryPanel in rows_of_tree ([2491d1f](https://github.com/tessera-tiling/tessera-tiling-src/commit/2491d1faec09ffb3d34b03f45c6730bf9f02aece))
* **ui-windows:** keep the unnamed view path warning-free without test support ([47dd1c8](https://github.com/tessera-tiling/tessera-tiling-src/commit/47dd1c88db31bb77aa17a1704178c68ae0fc3e5b))


### Features

* **release:** publish 0.1.0-alpha.N prereleases tagged with the bare semver ([9f8da85](https://github.com/tessera-tiling/tessera-tiling-src/commit/9f8da85abe270ad0c6b2782982d24bb4dd615140))

All notable changes to Tessera are documented here in
[Conventional Commits](https://www.conventionalcommits.org/) style. This file is
rewritten by `@semantic-release/changelog` (`.releaserc`); entries below record the
work completed in this workspace. No release tag exists yet: the workspace has no
published release and no remote, so version headings stay under `Unreleased` until
semantic-release selects the first semver.

## Unreleased

### Breaking Changes

* feat(core,config)!: migrate window title matching from case-insensitive globs
  to unanchored case-sensitive regular expressions for parity with the v0.24.3
  reference (`UserConfiguration.swift:540-548`). Legacy glob patterns containing
  `*` are not automatically converted; instead, an explicit migration diagnostic
  (`error-config-legacy-glob-window-title`) is reported on YAML load while
  preserving the original string in configuration and YAML. Invalid regular
  expressions produce a localizable `error-config-invalid-regex` diagnostic.

* feat(app)!: `per-workspace-layouts` now defaults to on (ADR-002 D3). Without
  the key each workspace remembers its layout, ratio, main-pane count and
  per-output layouts, and `tessera-workspace-layouts` is written on every layout
  or workspace change. At startup and on a `SIGHUP` reload, a stored entry for
  the active workspace now beats `layouts[0]`, which only applies to a workspace
  without an entry. Set `per-workspace-layouts: false` to keep one layout for
  every workspace; the file is then never written or pruned by that memory.

### Added

* feat(protocol): the custom-layout window model carries optional neutral
  identity and role fields. `appId` and `role` join `applicationIdentity`,
  `windowRole` and `coordinateSpace`; a key the host does not know is missing
  from the payload, so a layout reads a missing key as "not known" and a
  payload without any of them still loads (`docs/custom-layouts.md`).
* feat(i18n,config,ui): the `language` preference (`auto`, `en`, `pt-BR`) and a
  Language row in Preferences → General. The order is `TESSERA_LANG`, `language`,
  `LC_ALL`, `LC_MESSAGES`, `LANG`, `en`; `--help`, `--version` and errors raised
  before the file is read follow the environment only; an unknown value is
  reported (`error-config-unknown-language`), kept in the file and read as `auto`.
  A change in Preferences applies at once; a `SIGHUP` reload does not switch the
  language.
* feat(app): window-to-workspace assignments (`workspace-assignments`) by class,
  instance and title regular expressions; sticky windows are never moved; a move
  the window manager ignores is sent again once and then reported. Preferences →
  Layouts lists workspaces by name, with **Choose…** (open windows) and **Click a
  window** (Xfwm4 picker facet, 10 s timeout) to fill in the application.
* feat(app,backend-x11): `window-decorations: keep | hide-tiled` hides the Xfwm4
  title bar and border of tiled windows only; client-side-decorated, shaped, dock,
  desktop and splash windows are never touched; the original hints stay on the
  window (`_TESSERA_SAVED_MOTIF_WM_HINTS`), so a clean shutdown restores every
  window and the next start recovers a killed session. No focus border is drawn.
* feat(core,app): `LayoutConciliator` corrects only what Tessera ordered (a
  frame, an iconify, a workspace move), resends a bounded number of times (2
  attempts, 500 ms) and reports an exhausted order, and adopts what the user did
  (a floating window moved, a window restored from the taskbar, a window moved to
  another workspace).
* feat(ui): the Debug tab lists **Problems found** in the user's language, the
  copyable report keeps stable `key=value` codes with percent-encoded free text,
  and the HUD says "Tessera could not place <app>" once when Tessera gives up on
  an order. `tessera debug windows` gains the `INSTANCE` column and the
  `wm_instance` JSON key.
* feat(core,ui): `grid` layout, Tessera's own and not a reference layout.
  Windows share the area in an even grid of `ceil(sqrt(n))` columns, filled
  column by column with the extra rows in the last columns, or the same over
  rows on a portrait area. It ignores the main pane, keeps the learned width
  floors per column, and ships with its preview, names in `en` and `pt-BR`,
  and the `select-grid-layout` action.
* feat(ui): the libadwaita look of the preferences window, picked automatically,
  not a preference. A build with the Cargo feature `adwaita` (the deb, rpm and
  Arch packages turn it on) loads libadwaita 1.5 or newer at start with `dlopen`
  and never links it: where the library is missing, too old or incomplete the
  window uses plain GTK and the log says why. The libadwaita window has its own
  frame (`AdwApplicationWindow`, header bar, sidebar split view, breakpoint) and
  boxed-list rows, and follows the XFCE dark or light theme (the settings portal
  first, then the theme name and background). `TESSERA_UI=gtk|adwaita` forces a
  look for one run; `tessera --debug-info` names the look in use and why it fell
  back. The packages only recommend libadwaita; building them needs GTK 4.10 or
  newer. A `ui-style` key left by an earlier development build is kept and
  ignored.
* refactor(backend): the diagnostic dumps now read the window system through a
  backend-neutral inspection facet (`tessera-backend::InspectionFacet` and the
  neutral inspection model), so another backend can supply `debug windows`,
  `debug apps`, and `--debug-info` without the app importing X11 types. The
  JSON output is unchanged, and a backend that cannot inspect reports the
  operation as unsupported instead of an empty inventory.
* feat(ui): live animated layout preview in the preferences window, drawn with
  Cairo from the real `tessera-core` frames (reacts to pane count and ratio,
  static when `gtk-enable-animations` is off), plus 17 generated animated SVGs in
  `crates/tessera-ui/assets/layouts/` documented in `docs/layouts.md`
  (`cargo run -p tessera-ui --example generate_layout_svgs`; drift guarded by
  `tests/layout_svgs.rs`).
* chore(assets): the app icon moved to
  `crates/tessera-ui/assets/icons/org.xfce.Tessera.svg` (exposed as
  `tessera_ui::ICON_SVG`) and the desktop entries moved to
  `crates/tessera-app/data/`; root `tessera.svg`, `data/` entries, and `logos/`
  were removed. Packagers must update source paths (`docs/install.md`).
* feat(core): geometry primitives with checked arithmetic — `Rect`, `Insets`,
  `Rect::inset`, `Rect::intersection`, and rejected zero-sized geometry
  (`crates/tessera-core/src/geometry.rs`, 4 tests in `tests/geometry.rs`).
* feat(core): `Tall`, `TallRight`, `Wide`, `TwoPane`, and `TwoPaneRight` layouts with
  cumulative boundary rounding, bounds guards, and explicit `LayoutError` values
  (`crates/tessera-core/src/layout.rs`).
* feat(core): the remaining twelve native v0.24.3 reference layouts —
  `ThreeColumnLeft`, `MiddleWide`, `ThreeColumnRight`, `FourColumnLeft`,
  `FourColumnRight`, `Fullscreen`, `Column`, `Row`, `Floating`,
  `WidescreenTall`, `WidescreenTallRight`, and `Bsp` — for all 17 layout keys; 63
  layout tests cover 0/1/2/many windows, portrait and landscape areas, margins,
  ratio/count boundaries, and exact-coverage invariants.
* feat(i18n): `tessera-i18n` crate with Fluent catalogs for `en` (fallback) and
  `pt-BR`, `LC_ALL`/`LC_MESSAGES`/`LANG` negotiation, regional collapse
  (`pt*` → `pt-BR`), and `LayoutError` → catalog-id mapping; every key is asserted to
  exist in every shipped locale.
* feat(workspace): nine-crate Cargo workspace (`resolver = "3"`, edition 2024,
  MSRV 1.89) with the core/platform boundary enforced by crate dependencies and
  `default-members = ["crates/tessera-app"]`.
* feat(backend-kwin): `integrity` module with a SHA-256 digest check for KWin
  script bytes (`sha256_hex`, `verify`, case-insensitive comparison) and the
  `KWinIpcError::IntegrityMismatch` error. The check is not yet called from the
  script load path; the script is still loaded without verification.

### Fixed

* fix(app): turning autostart off removes the autostart entry before disabling
  the unit, and a failed write or systemd call restores the entry and keeps the
  unit's previous state. Previously a read-only `~/.config/autostart` left the
  unit disabled with the entry still present. The unit now lists
  `~/.config/autostart` in `ReadWritePaths`.

* fix(notifications): an operating system without a notification provider no
  longer falls back silently to the Linux D-Bus backend. Delivery reports
  `UnsupportedPlatform` and the HUD still shows the message. The provider is
  now chosen in `tessera-app` (`platform.rs`), not in `tessera-ui`.
* fix(notifications): the default macOS and Windows notification strategies
  no longer deliver into an in-memory store and report success. Without a real
  OS backend they report `UnsupportedPlatform`, so the Notifier falls back to
  the HUD. The in-memory backends are reached only through the explicit
  `in_memory()` constructors.
* fix(x11,core): windows no longer grow and shrink in a loop after Tessera
  starts. A client that resized itself after a request settled (honouring its
  minimum size, its resize increments, or an Electron/Chrome re-layout) was
  reported as a mouse resize; the ratio recovered from it ignored the learned
  floors, so it rewrote and persisted `main-pane-ratio`, retiled every window and
  fed the next self-resize back in. Only a drag with a held button is a pointer
  resize now, and the ratio is recovered through the same constrained layout
  computation that places the windows.
* fix(config): an unknown `window-decorations`, `notification-style` or
  `overflow-policy` value no longer fails the load. It is reported
  (`error-config-unknown-preference-value`), read as the default and kept in
  the file, like an unknown `language`.
* fix(config): a preference saved from Preferences writes only the key it
  changes. Keys already in the file keep their stored spelling
  (`window-resize-step: 10` no longer becomes `10.0`), and keys the user never
  wrote stay out of the file while they keep their default.
* fix(app): a window minimum the layout cannot satisfy is refused and rolled
  back in memory and on disk, instead of staying saved and breaking tiling.
* fix(i18n): `tessera --help` prints real line breaks in every locale.
* fix(ui): folders open through the `open` crate; a missing path or a file is
  refused before any handler is launched.
* refactor(app): autostart and tray sit behind provider traits selected in
  `platform.rs`; a platform without one reports an explicit unsupported error.
* refactor(app): diagnostics (config, shortcut collisions, errors) go through
  `tracing` and still reach stderr by default.

* fix(core): the stateful BSP tree now goes through the same constraint
  computation as every other layout, so screen padding, frame margins, the
  minimum size and learned floors apply to it; before, BSP windows were placed
  edge to edge on the raw work area.
* fix(core): an odd `window-margin-size` keeps the full gap between windows and
  to the screen edge (a 7px margin used to leave 6px).
* fix(core): a configured minimum size that would grow a tile into its
  neighbour is reported as a geometry error instead of overlapping windows.
* fix(core): learned width floors in `4column-left`/`4column-right` now reach the
  column that holds the window, and `widescreen-tall*` redistributes slack
  between its main and secondary columns instead of failing.
* fix(x11): client-side-decorated GTK windows (`_GTK_FRAME_EXTENTS`) tile by
  their visible frame, with the invisible shadow outside the tile, matching
  xfwm4's own tiling; before, each such window showed the shadow width as an
  extra gap on every side.
* fix(app): a geometry rejection that never moved the window (a drag in
  progress, a slow client) no longer teaches a bogus minimum width.

* fix(x11): the 16 ms poll no longer pays one X round trip per window and per
  property. The inventory reads every request of the tick before it reads a
  single reply, so the server answers the whole tick in one burst, and the
  window metadata the session already read is served from the snapshot instead
  of being asked again for every window. A tick of 10 windows asks the server
  151 times in 3 round trips (2 once the atom names are cached) instead of one
  round trip per request. Guarded by
  `crates/tessera-backend-x11/src/xfwm4/batch.rs` (`a_tick_costs_the_same_round_trips_for_any_number_of_windows`,
  `a_live_tick_costs_a_constant_number_of_round_trips`).
* fix(ui): the periodic backend poll now runs below GDK's input and redraw
  priorities. At the default priority a poll that outlasted its 16 ms interval
  was ready again the moment it returned, so GLib never dispatched the frame
  clock and every window (opened from the tray, after a relaunch, or with
  `--preferences`) mapped but never painted. Guarded by
  `crates/tessera-ui/tests/periodic_scheduling.rs`.
* fix(app): `--include-unmanaged` and `--redact-window-titles` are declared on
  the `debug` subtree instead of globally, so the generated completions no
  longer offer flags that the runtime parser rejects under `service` and the
  other subcommands. Every position the parser accepted keeps working
  (`tessera --include-unmanaged debug windows`, `tessera debug
  --include-unmanaged windows`, `tessera debug windows --include-unmanaged`),
  and the localized `USAGE` rejection still names the offending flag. Guarded
  by `crates/tessera-app/tests/cli_completions.rs`.

### Documentation

* docs: user guide, configuration reference (100 keys, regenerated by
  `scripts/generate_config_docs.py`), workspace assignments page, install notes
  for packagers and troubleshooting cover the architecture v2 behaviours.
* docs(compatibility): v0.24.3 reference → Tessera parity ledger
  (`docs/compatibility/parity-ledger.md`) with code owners, observable
  assertions, and `implemented`/`verified`/`platform-limited`/`blocked` statuses;
  records global XFCE workspace semantics and the approved tiling-scope adaptation.
* docs(testing): XFCE/X11 two-monitor smoke procedure
  (`docs/testing/xfce-x11-smoke.md`), including scope modes, workspace switching,
  hotplug/reorder/resize, panel work areas, exceptional windows, shortcuts, UI,
  persistence, restart, and cleanup; cross-distro acceptance stays `blocked` until a
  live session is recorded.
* docs(install): distribution-neutral prerequisites with Cargo build/install steps
  and package-name examples for the tested distributions (`docs/install.md`).

### Build and CI

* build: Rust 1.92 is required (`rust-version`, CI, release workflow, deb
  `Build-Depends`, rpm `BuildRequires`), as the locked `gtk4` 0.11 and `glib` 0.22
  declare. The internal crates are declared once in `[workspace.dependencies]` as
  `{ version, path }`; the release rewrites those versions and the workspace
  entries of `Cargo.lock` with the package version (`.releaserc`,
  `semantic-release.yaml`, `packages/release_version.py`).
* ci: `python3` is installed so the release-bump tests run, `xfwm4` and a D-Bus
  session so the semantic contract test runs, and the Arch leg uses the Arch
  package `xorg-xauth`. `deny.toml` records one exception per unmaintained-crate
  notice with no upgrade (RUSTSEC-2026-0374, -0370, -0371, -0372).
* ci: Cargo matrix for Debian/Ubuntu, Fedora, and Arch containers running
  `cargo fmt --all --check`, `cargo check`, `cargo clippy -- -D warnings`,
  `cargo test`, and `cargo build` on the workspace; live XFCE/X11 smoke stays outside
  CI.
* ci(release): semantic-release determines the next semver before building,
  synchronizes every build job to that version, uploads versioned build artifacts,
  and publishes only after all builds report the same version, committing
  `Cargo.toml` and `CHANGELOG.md` through the release plugins.
* chore(repo): team pull-request template requiring compatibility-ledger rows plus CI
  and live-smoke evidence.

### Known limitations

* Many core, configuration, custom-layout and UI-model rows are implemented and
  tested; remaining `blocked` rows are listed with reasons in the compatibility
  ledger. The Xfwm4 output/geometry/event controller and complete application
  integration are partial, and their end-to-end behavior has no proof yet.
* Layout adaptations are recorded in the compatibility ledger as `platform-limited`:
  cumulative rounding, stateless BSP, verbatim `floating` frames, and the ignored
  `4column-*` ratio.
* No live XFCE/X11 run has been performed (headless workspace), so no row is
  `verified` and cross-distribution support is not claimed.
* Release CPU architecture and package format remain an open user decision; the
  workflow publishes no binary assets yet.
* The preferences window has no compact section selector yet, in either look: a
  narrow window keeps the section list beside a cut-off section. The automatic
  look selection was checked on an isolated Xvfb + Xfwm4 session, not yet on a
  real desktop.
