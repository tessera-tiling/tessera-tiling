# tessera-core

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Responsibility

`tessera-core` decides where windows go. It is the pure domain engine: the `Session` state (observed, intent, model, policy), the tiling layouts and their geometry, window rules, window limits, natural sizes, overflow handling, and the conciliation that converges observed windows toward the wanted placements. The reducer `apply_command` takes a `&mut Session` and a `Command` and returns `Result<Vec<Effect>, CoreError>`. An error leaves the session unchanged. It does not talk to a window manager, read configuration, render UI, or touch the OS, the clock, or the environment, except for the process files under Known deviations.

## Main files

| File | Responsibility |
|---|---|
| `src/lib.rs` | Module list, crate lints, and the public re-exports. |
| `src/commands.rs` | `Command`, `Effect`, the pure reducer `apply_command`, and `apply_layout_preset`, which applies a captured `LayoutPreset` (`Session::layout_preset`). The reducer refuses a named save or apply of a preset with `CoreError::Unhandled`: an extension runs those, and `runs_in_extension` names them. |
| `src/commands/` | Reducer arms: `layouts.rs`, `navigation.rs`, `session.rs`, `transfer.rs`, `windows.rs`. |
| `src/error.rs` | `CoreError`, the command-layer failure enum. |
| `src/actions.rs` | Parameterless application actions, `ShortcutAction`, and `ConfigurableAction`. |
| `src/actions/ids.rs`, `shortcut.rs`, `table.rs` | Canonical action IDs, the shortcut action type, and the action table. |
| `src/model.rs` | `Session` and its core accessors; `model/` holds `ids.rs`, `policy.rs`, `slots.rs`, `presets.rs`, `focus.rs`, `membership.rs`, `limits.rs`, `layouts.rs`, `arrangement.rs`, `renumber.rs`, `scope.rs` and `topology.rs`. |
| `src/profiles.rs` | Context profiles: `ProfileName` and the condition grammar (`Condition`, `OutputsCondition`, `TimeCondition`, `Weekday`, `LocalMinute`, `NetworkCondition`). |
| `src/profiles/select.rs` | Context facts (`Fact`, `UnknownReason`, `ContextFacts`), the `NetworkSource` port, condition evaluation (unknown is false) and the pure `select` with precedence, settle times per `Trigger`, `FOCUSED_APP_HOLD` and `next_check`. |
| `src/profiles/clock.rs` | `WallClock` port (local weekday and minute) and `next_change_after`, the minutes until a `time` condition next changes value. |
| `src/model/identity.rs` | `ApplicationIdentity` and rule selectors. |
| `src/model/placement.rs` | Tiled frames of an output and the layout inputs. |
| `src/model/resize.rs` | Pointer resizes of a split, line weight, or main-pane ratio. |
| `src/observed.rs` | The observed half of the session: `ObservedChange`, `ObservedWindow`, `Output`, `Workspace`, `ObsSeq`, intents, and the fact knowledge `Observed`, `Unobserved`, `ParentRelation` (`observed/knowledge.rs`). |
| `src/layout.rs` | Layout module root; `layout/id.rs` has `LayoutId`, `layout/compute.rs` has `compute_layout_with_floors`, and `layout.rs` itself holds `LayoutError`; the floating and maximized layouts live in `layout/compute.rs`. |
| `src/layout/` | One file per layout algorithm (`tall.rs`, `wide.rs`, `grid.rs`, `bsp.rs`, `column.rs`, ...) and the shared `split.rs`, `margins.rs`, and `weights.rs`. |
| `src/capabilities.rs` | `FullscreenSupport` gate: whether the `open-fullscreen` window rule may use the real OS mode, or is refused and names the fallback. |
| `src/geometry.rs` | `Rect`, `Insets` and directions; `geometry/` holds `scale.rs` (`RationalScale`, `Rotation`, `Point`), `space.rs` (`CoordinateSpace`), `edges.rs`, `frames.rs` and `monitors.rs`. |
| `src/conciliation.rs` | Conciliation module root; `conciliation/` holds `conciliator.rs`, `frame_ledger.rs`, `gate.rs`, `ledger.rs`, `order.rs`, `report.rs`, `settle.rs`, and `verdict.rs`. |
| `src/resync.rs` | `SessionValidity`: whether the session may act on its last snapshot. |
| `src/saved_session.rs` | Saved window sessions: `SavedSession`, `SessionEntry`, `AppKey`, `SessionName`, `RelativeRect`, capture from a `Session`, `match_windows` (`saved_session/matcher.rs`), `plan_entry` (`saved_session/planner.rs`), the `Launcher` port with `UnsupportedLauncher` (`saved_session/launcher.rs`), the `RestoreRun` progress of one restore with its 20 s per application and 60 s total timeouts (`saved_session/run.rs`), and `RestoreOutcome`/`RestoreReport`. |
| `src/rules.rs` | Window rules and rule sets; `rules/` holds `evaluator.rs` (placement verdict, managed verdict, inventory eligibility), `float.rs` (float verdicts), `kind.rs` (window kinds, managed verdicts), `pattern.rs` and `workspace.rs`. |
| `src/overflow.rs` | `OverflowPolicy`, `LearnedMinimum`, and the overflow functions. |
| `src/natural_size.rs` | `NaturalSizes`: the natural client size a window keeps. |
| `src/window_limit.rs` | Window-limit range and the windows to minimize. |
| `src/timing.rs` | Shared runtime durations and pure retry-backoff policy. |
| `src/mcp.rs` | MCP admission policy as pure values: modes, tool classes, token buckets, `RejectCode`. |
| `src/handle.rs` | `SessionEpoch`: tokens that prevent recycled window-handle races. |
| `src/text.rs` | `sanitize_text`: filters untrusted text. |
| `src/workspace.rs` | `WorkspaceRef` and `WorkspaceScope`. |
| `src/sync.rs` | Configuration folder sync as pure values: `ConfigKey`, `SyncClass`, the exhaustive `class_of`, and `is_synced` (pinning). `src/sync/snapshot.rs`: `Manifest`, `FileDigest`, `next_generation` and the completeness check. `src/sync/merge.rs`: `Clock`, `Entries`, `merge`, `Conflict`. |
| `src/sync/folder.rs` | The `SyncFolder` port (`machines`, `read`, `publish`, `clean_stale`), `SyncFolderError`, `MANIFEST_FILE`, `is_machine_id` and the folder path check. The mechanism lives in `tessera-app` (`platform/sync_folder.rs`); the fake in `tessera-app-test-support`. |
| `tests/*.rs` | Modules by area of the test binaries `core_behavior` and `core_geometry` (`model.rs`, `layout.rs`, `layouts.rs`, `native_commands.rs`, `native_layout.rs`, `conciliation.rs`, `geometry.rs`, `overflow.rs`, `resize.rs`, `rules.rs`), with fixtures in `tests/support/`. `profiles.rs` is a binary of its own. |

## Subdirectories

| Directory | Purpose |
|---|---|
| `src/` | Crate source: model, reducer, layouts, conciliation, rules (see `src/AGENTS.md`) |
| `tests/` | Integration tests grouped into three test binaries (see `tests/AGENTS.md`) |

## 2. Owns

- **Key modules:**
  - `capabilities`: `FullscreenSupport`, `supports_real_fullscreen` (pure gate, no backend dependency).
  - `actions`: action IDs, `ShortcutAction`, `ConfigurableAction`, `MainPaneCommand`, and `CustomCommand`.
  - `backoff`: `BackoffPolicy` and `FailureStreak` state machine with time passed as a value.
  - `commands`: reducer `Command` variants, `Effect` outputs, and `apply_command`.
  - `conciliation`: `LayoutConciliator`, `Ledger`, `Gate`, and `Reconciliation` state machines that converge observed window state toward desired placements.
  - `error`: `CoreError` command-layer failure enum.
  - `geometry`: `Rect`, `Point`, `Direction`, `CoordinateSpace`, `RationalScale`, and `Rotation`.
  - `handle`: `SessionEpoch` tokens that prevent recycled window-handle races.
  - `layout`: `LayoutId`, `BspTree`, `Placement`, `compute_layout_with_floors`, `apply_floors`, and `LayoutError`.
  - `mcp`: pure MCP admission, `Mode`, `ToolClass`, `TokenBucket` rate limiter, `Outcome`, `RejectCode`, `permits`, and `allows`.
  - `model`: `Session`, `Policy`, `LayoutSlot`, `SlotLayout`, `Area`, `ApplicationIdentity`, `IdentityField`, `RuleSelector`, `OutputId`, `WorkspaceId`, `OutputLayout`, `ArrangementMode`, `TilingScope`, and `WindowRole`.
  - `observed`: `ObservedChange`, `ObservedDelta`, `ObservedSnapshot`, `ObservedWindow`, `Window`, `WindowIntent`, `SessionIntent`, `Intent`, `ObsSeq`, `WindowModel`, `WindowMembership`, `Output`, and `Workspace`.
  - `natural_size`: `NaturalSizes`, the sizes that windows had before tiling.
  - `overflow`: `OverflowPolicy`, `LearnedMinimum`, `floors_fit`, and `holds_another`.
  - `resync`: `SessionValidity`.
  - `rules`: `WindowRule`, `WindowRuleSet`, `WorkspaceRule`, `FloatReason`, `should_float`, `unmanaged_reason`, `WindowKind`, `WindowVerdict`, `workspace_ref_for`, `placement_verdict`, `PlacementVerdict`, `UntiledReason`, `ManageabilityFacts`, `TitleKnowledge`, `Eligibility`, and `IneligibleReason`.
  - `timing`: shared runtime durations (wake-loop `HEARTBEAT`, `POLL_INTERVAL`, decoration and relaunch settle) and pure decoration retry backoff; backend-semantic durations live in `tessera_backend::timing`.
  - `window`: window state rules over raw platform facts (application hiding, decoration restoration).
  - `shell`: the panel-plugin window check and the controller install locations.
  - `sync`: `ConfigKey`, `SyncClass`, `class_of` (exhaustive, no wildcard) and `is_synced`; `sync::snapshot` (`Manifest`, `FileDigest`, `next_generation`); `sync::merge` (`merge`: the value that includes the edits of the other one wins).
  - `text`: `sanitize_text` and `WINDOW_LABEL_MAX_CHARS`.
  - `window_limit`: `window_limit_range`, `windows_to_minimize`, and `windows_to_minimize_for_output` (0 means unlimited).
  - `workspace`: `WorkspaceRef` and `WorkspaceScope`.
- **Invariants:**
  - Enforces `#![forbid(unsafe_code)]` and `#![cfg_attr(not(test), deny(clippy::disallowed_methods))]`.
  - Represents all geometry in screen-root logical coordinates. Never assume output origin `(0, 0)`.
  - Takes time as an explicit input (`Duration` or `Tick`). State machines are deterministic and pure.
  - Rejects invalid ratios, non-positive sizes, and empty output lists with typed errors.
- **Session halves:** `Session` has five halves. Each half has one owner and one rule for writes.
  - Observed: what the window system reports (`ObservedWindow`, `Output`, `Workspace`). Only `Session::observe` writes it. Its only input is an `ObservedChange`. `ObservedChange::Rebuild` replaces all observed state and increments `ObsSeq`. `ObservedChange::Invalidate` marks the session for resync.
  - Intent: what Tessera asked the window system to do and still waits to see (`SessionIntent`, `WindowIntent`, `Intent`). Each entry stores `issued_after: ObsSeq`. `observe` confirms an intent only when the observed value equals the request and the new `ObsSeq` is later than `issued_after`. Commands write intent, never observed state.
  - Model: Tessera's own choices and memories, such as layouts per `LayoutSlot`, `Area` order and weights, the user's floating choice, learned minimums, and `NaturalSizes`. It needs no confirmation and survives a `Rebuild`.
  - Policy: `Policy` is an immutable value from configuration. `Session` holds it in an `Arc` and replaces it whole.
  - Computed: values that `Session` derives on demand and never stores, such as `Window::is_visible_on` and `Window::placement` (the placement projection of `rules::placement_verdict`).
- **Sticky windows:** A sticky window has `WindowMembership::All`. It floats and leaves tiling, so it takes no tiling slot on any workspace. It stays visible on every workspace for focus and stacking.
- **Allowed dependencies:**
  - Workspace: none.
  - External: `glob-match`, `regex`, `serde`, `sha2` (SHA-256 of sync snapshot files), `strum`, `thiserror`, `unicode-segmentation` (UAX #29 grapheme clusters, so the `sanitize_text` cut never splits a composed emoji, a flag or a base letter with its combining mark).
  - Dev-dependencies: `proptest`, `serde_json`, `tempfile`.

## 3. Must not

- Depend on any `tessera-*` crate, GUI toolkit (`gtk4`, `cxx-qt`), display or OS library (`x11rb`, `zbus`, `windows`, `objc2`), YAML parser (`serde-saphyr`), i18n crate (`i18n-embed`), JS engine (`rquickjs`), or async runtime (`tokio`).
- Use any platform `cfg` attribute (`target_os`, `target_arch`, `target_env`, `target_abi`, `target_vendor`, `target_family`, `unix`, `windows`). The one exception is the `unix` gate on the folder-owner check in `process_folders.rs`; the reviewer checks this in the diff.
- Read process environment variables (`std::env::var`, `var_os`, `vars`, `vars_os`, `home_dir`), or the system clock (`Instant::now`), or read the filesystem outside `src/process_folders.rs` and `src/own_processes.rs`.
- Hold user-facing localized text or UI presentation state (widget tokens, section rows, or view models). The core keeps no presentation text. The shell builds all text from core values.

## 4. Error Model

- **Error types (all derive `thiserror::Error`):**
  - `CoreError` (`src/error.rs`)
  - `LayoutError` (`src/layout.rs`)
  - `CoordinateError`, `DpiError` (`src/geometry/scale.rs`), `FrameError` (`src/geometry/frames.rs`)
  - `ParseCustomCommandError` (`src/actions/shortcut.rs`), `ChordError`, `UnknownModifierGroup`, `InvalidAccelerator` (`src/actions/chord.rs`), `InvalidProfileName` (`src/profiles.rs`), `SessionNameError` (`src/saved_session.rs`), `LaunchError` (`src/saved_session/launcher.rs`), `LayoutError` (`src/geometry/monitors.rs`)
  - `SnapshotError` (`src/sync/snapshot.rs`), `SyncFolderError` (`src/sync/folder.rs`)
- **Conversion rules:**
  - `CoreError` wraps `LayoutError` through `#[from]`.
  - `tessera-app` converts `CoreError` into `AppError` at the composition root and maps variants to `tessera-i18n` catalog keys (`error-*`).
- **Bans:** Never define or return `AppError`, never return `Result<_, String>`, and never hand-write `Display` or `std::error::Error` for an error type; the reviewer checks this in the diff.

## 5. Where new code goes

| Change | Target location |
|---|---|
| Tiling algorithm, floor sizing, or split math | `crates/tessera-core/src/layout/` |
| Reducer command, focus/swap navigation, or `Effect` | `crates/tessera-core/src/commands/` |
| Window float/unmanaged rule or workspace matching | `crates/tessera-core/src/rules/` |
| Reconciliation ledger, settle gate, or convergence | `crates/tessera-core/src/conciliation/` |
| Saved-session model, matching or restore planning | `crates/tessera-core/src/saved_session.rs` |
| Pure MCP rate-limit, admission, or `RejectCode` rule | `crates/tessera-core/src/mcp.rs` |
| Preferences schema or default bounds | `crates/tessera-settings` |
| Key names, chord and accelerator grammar | `crates/tessera-core/src/actions/` (`keys`, `chord`) |
| Window-manager protocol call or capability facet | `crates/tessera-backend` or `crates/tessera-backend-<name>` |

## 6. Testing & Focal Command

- Write deterministic unit tests and `proptest` property tests in `crates/tessera-core/tests/` or inline `#[cfg(test)]` modules.
- Pass `Session` or geometry inputs into pure functions. Assert the resulting `Session`, `Placement` rectangles, `Effect` values, or `CoreError` variant. To test observation, call `Session::observe` with an `ObservedChange`.
- Never open a display server, spawn a child process, touch the network, or write temporary files.
- Test only Tessera application behaviour. Never write tests that inspect source text, comments, `Cargo.toml`, shell scripts, CI workflows, documentation text, or the host OS.
- **Focal command:** `cargo nextest run --locked -p tessera-core` (or `cargo nextest run --locked -p tessera-core --test <target>` for a single test binary).

## 7. Known deviations

- `src/process_folders.rs` and `src/own_processes.rs` read files and processes of the system.
- Action definitions (`ACTION_DEFINITIONS`, ID constants, `ShortcutAction`, `ConfigurableAction`) and layout tables (`LayoutId`, `ALL`, `LAYOUT_META`) repeat entries across parallel lists.
- Upstream/backend doc citations are still missing in places.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
