# crates/tessera-pro/features/src/custom_layout

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The custom-layout engine of the official build, behind the `tessera-app` custom-layout port: discovery of the user's layout scripts, the inputs the worker is asked about, the sidecar seam and the typed failure of one evaluation. Free of GTK and X11; `default_evaluator` reads the program override, `PATH` and the log folder from the environment.

## Key Files
| File | Description |
|---|---|
| `../custom_layout.rs` | Module wiring and `CUSTOM_LAYOUT_DEADLINE` (250 ms). |
| `script.rs` | `CustomLayoutScript`, `ScriptLoadError`, `discover_layout_scripts`. |
| `inputs.rs` | `LayoutInputs`, `layout_inputs`, `WindowFrameError`: what a layout is evaluated against and the native layouts a script may extend. |
| `host.rs` | `CustomLayoutHost`: the `CustomLayoutPort` implementation `tessera_pro::extensions` installs. |
| `evaluator.rs` | The sidecar seam: `default_evaluator`, `WakingEvaluator`. |
| `evaluation.rs` | `PendingEvaluation` (its `EvaluationOutcome` comes from `tessera-app`): one evaluation in flight (describe, extend, evaluate). |
| `failure.rs` | `CustomLayoutErrorCode`, `CustomLayoutFailure`, `DiagnosticMessage`, `custom_layout_error_message`: typed failure, its localizable category and its prose. |

## For AI Agents

### Working In This Directory
- The evaluation state machine in `evaluation.rs` is a known deviation to move to a pure state machine; do not add further policy here.
- Scripts run only in the `tessera-worker` sidecar; this directory never evaluates JavaScript itself.

### Testing Requirements
`cargo nextest run --locked -p tessera-pro` (unit tests and the `custom_layouts` integration target).

## Dependencies

### Internal
`tessera_app`, `tessera_core`, `tessera_backend`, `tessera_protocol`, `tessera_worker`, `tessera_i18n`, `tessera_config`.

### External
`serde_json`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
