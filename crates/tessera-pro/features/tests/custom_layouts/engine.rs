// SPDX-License-Identifier: Elastic-2.0
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;
use tessera_pro::custom_layout::*;

use serde_json::json;
use tessera_core::geometry::Rect;
use tessera_core::observed::Output;
use tessera_core::{Window, WorkspaceId};
use tessera_protocol::response::{JsFrame, LayoutProblem};

use std::sync::Arc;
use std::thread;

use tessera_core::layout::{LayoutId, LayoutOptions, WindowId};
use tessera_core::{OutputId, Session};
use tessera_i18n::Localizer;
use tessera_pro::custom_layout::CustomLayoutErrorCode;
use tessera_protocol::PROTOCOL_VERSION;
use tessera_protocol::request::{Frame, JsWindow, LayoutChange, LayoutOperation, LayoutRequest};
use tessera_protocol::response::{LayoutErrorCode, LayoutResponse};
use tessera_worker::CustomLayoutError;

use tessera_app::ActiveCustomLayout;
use tessera_pro::custom_layout::{native_frames, resolve_extension};

/// An output the state does not know is its own message; the detail
/// is only the output id.
#[test]
fn layout_inputs_for_an_unknown_output_name_the_output() {
    let error = layout_inputs(&Session::default(), OutputId::new(99)).unwrap_err();
    assert_eq!(
        error.message_id(),
        tessera_i18n::ids::ERROR_APP_COMMAND_UNKNOWN_OUTPUT
    );
    assert_eq!(error.detail(), Some("99"));
}

#[test]
fn layout_scripts_are_keyed_by_stem_and_a_missing_directory_is_empty() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("spiral.js"), "x").unwrap();
    std::fs::write(directory.path().join("readme.txt"), "x").unwrap();

    let found = discover_layout_scripts(directory.path()).unwrap();
    assert_eq!(
        found
            .iter()
            .map(|script| script.key.as_str())
            .collect::<Vec<_>>(),
        vec!["spiral"]
    );
    assert_eq!(found[0].load().unwrap().source, "x");
    assert!(
        discover_layout_scripts(&directory.path().join("missing"))
            .unwrap()
            .is_empty()
    );
}

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).unwrap()
}

#[derive(Default)]
struct Fake {
    commands: Vec<String>,
    extends: Option<String>,
    error: Option<LayoutProblem>,
    seen: Mutex<Vec<LayoutRequest>>,
}

impl LayoutEvaluator for Fake {
    fn evaluate(
        &self,
        request: LayoutRequest,
        _deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        self.seen.lock().unwrap().push(request.clone());
        let assignments = request
            .windows
            .iter()
            .map(|window| {
                (
                    window.id.clone(),
                    JsFrame {
                        x: 0.0,
                        y: 0.0,
                        width: 100.0,
                        height: 100.0,
                        is_main: None,
                        unconstrained_dimension: None,
                    },
                )
            })
            .collect::<BTreeMap<_, _>>();
        Ok(LayoutResponse {
            protocol_version: PROTOCOL_VERSION,
            assignments: Some(assignments),
            state: Some(json!({ "n": 1 })),
            commands: self.commands.clone(),
            extends: self.extends.clone(),
            error: self.error.clone(),
        })
    }
}

fn state_with_window() -> (Session, OutputId) {
    let mut state = Session::default();
    let output = OutputId::new(0);
    let area = rect(0, 0, 800, 600);
    state.outputs.push(Output {
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::Unsupported,
        ),
        id: output,
        key: tessera_core::OutputKey::new("out-0"),
        name: "out-0".into(),
        connector: None,
        frame: Some(area),
        reported_work_area: Some(area),
        work_area_provenance: Some(tessera_core::OutputProvenance::Fresh),
        scale: Some(tessera_core::geometry::RationalScale::default()),
        rotation: None,
        primary: true,
        builtin: false,
    });
    let mut window = Window::new(WindowId::new(7), output, WorkspaceId::new(0));
    window.observed.frame = Some(rect(10, 10, 300, 200));
    state.windows.insert(window.id(), window);
    state
        .record_focus(Some(WindowId::new(7)))
        .expect("focus a known window");
    (state, output)
}

/// A backend that reports `app_id` (KWin/GNOME) keeps feeding layout scripts their `app_id`.
#[test]
fn layout_inputs_carry_the_app_id_of_an_app_id_backend() {
    let (mut state, output) = state_with_window();
    state
        .window_mut(WindowId::new(7))
        .unwrap()
        .observed
        .identity
        .class = "org.kde.konsole".into();
    state
        .window_mut(WindowId::new(7))
        .unwrap()
        .observed
        .identity
        .class_field = tessera_core::IdentityField::AppId;
    let inputs = layout_inputs(&state, output).unwrap();
    let identity = inputs.windows[0].application_identity.as_ref().unwrap();
    assert_eq!(identity.app_id.as_deref(), Some("org.kde.konsole"));
}

#[test]
fn layout_inputs_carry_application_identity_app_id_and_wm_class_parity() {
    let (mut state, output) = state_with_window();
    // 1. AppId snapshot => applicationIdentity.app_id present and wm_class absent
    state
        .window_mut(WindowId::new(7))
        .unwrap()
        .observed
        .identity
        .class = "org.kde.konsole".into();
    state
        .window_mut(WindowId::new(7))
        .unwrap()
        .observed
        .identity
        .class_field = tessera_core::IdentityField::AppId;
    let inputs = layout_inputs(&state, output).unwrap();
    let app_id_ident = inputs.windows[0]
        .application_identity
        .as_ref()
        .expect("application_identity present");
    assert_eq!(app_id_ident.app_id.as_deref(), Some("org.kde.konsole"));
    assert_eq!(app_id_ident.wm_class, None);

    // 2. BundleId => bundle_id
    state
        .window_mut(WindowId::new(7))
        .unwrap()
        .observed
        .identity
        .class = "com.apple.Safari".into();
    state
        .window_mut(WindowId::new(7))
        .unwrap()
        .observed
        .identity
        .class_field = tessera_core::IdentityField::BundleId;
    let inputs = layout_inputs(&state, output).unwrap();
    let bundle_ident = inputs.windows[0]
        .application_identity
        .as_ref()
        .expect("application_identity present");
    assert_eq!(bundle_ident.bundle_id.as_deref(), Some("com.apple.Safari"));
    assert_eq!(bundle_ident.wm_class, None);
    assert_eq!(bundle_ident.app_id, None);

    // 3. WmClass => wm_class (unchanged)
    state
        .window_mut(WindowId::new(7))
        .unwrap()
        .observed
        .identity
        .class = "Alacritty".into();
    state
        .window_mut(WindowId::new(7))
        .unwrap()
        .observed
        .identity
        .class_field = tessera_core::IdentityField::WmClass;
    let inputs = layout_inputs(&state, output).unwrap();
    let wm_ident = inputs.windows[0]
        .application_identity
        .as_ref()
        .expect("application_identity present");
    assert_eq!(wm_ident.wm_class.as_deref(), Some("Alacritty"));
    assert_eq!(wm_ident.app_id, None);
}

/// The custom layout is handed the windows the native path keeps tiled: the
/// ones `windows_to_minimize_for_output` spares, not the first `limit`.
#[test]
fn layout_inputs_skip_the_windows_the_native_limit_minimizes() {
    let mut state = Session::default();
    let output = OutputId::new(0);
    let area = rect(0, 0, 1000, 800);
    state.outputs.push(Output {
        physical_size: tessera_core::PhysicalSize::Unknown(
            tessera_core::PhysicalUnknown::Unsupported,
        ),
        id: output,
        key: tessera_core::OutputKey::new("out-0"),
        name: "out-0".into(),
        connector: None,
        frame: Some(area),
        reported_work_area: Some(area),
        work_area_provenance: Some(tessera_core::OutputProvenance::Fresh),
        scale: Some(tessera_core::geometry::RationalScale::default()),
        rotation: None,
        primary: true,
        builtin: false,
    });
    state.set_output_layout(output, LayoutId::Tall);
    let slot = state.layout_slot(None);
    {
        let mut options = state
            .layouts()
            .get(&slot)
            .cloned()
            .unwrap_or_default()
            .options;
        options.main_pane_count = 1;
        tessera_core::commands::apply_command(
            &mut state,
            tessera_core::commands::Command::RestoreSlotOptions {
                workspace: slot.workspace,
                output: slot.output,
                options,
            },
        )
        .unwrap();
    }
    state.update_policy(|policy| policy.window_max_count = 2);
    state.update_policy(|policy| policy.new_windows_to_main = false);
    state.windows = (1..=3)
        .map(|id| {
            let w = Window::new(WindowId::new(id), output, WorkspaceId::new(0));
            (w.id(), w)
        })
        .collect();
    assert_eq!(
        tessera_core::windows_to_minimize_for_output(&state, output),
        vec![WindowId::new(2)]
    );

    let ids: Vec<_> = layout_inputs(&state, output)
        .unwrap()
        .windows
        .into_iter()
        .map(|window| window.id)
        .collect();
    assert_eq!(ids, ["1", "3"]);
}

/// The built-in display drops its screen padding for a custom layout too.
#[test]
fn layout_inputs_honour_disable_padding_on_the_builtin_output() {
    let (mut state, output) = state_with_window();
    state.outputs[0].builtin = true;
    state.update_policy(|policy| {
        policy.screen_padding.insets = tessera_core::geometry::Insets {
            top: 20,
            right: 20,
            bottom: 20,
            left: 20,
        };
        policy.screen_padding.disabled_on_builtin = true;
    });

    let inputs = layout_inputs(&state, output).unwrap();
    assert_eq!(inputs.screen, Frame::new(0.0, 0.0, 800.0, 600.0));
}

#[test]
fn custom_command_updates_state_then_reevaluates_geometry() {
    let (state, output) = state_with_window();
    let inputs = layout_inputs(&state, output).unwrap();
    assert_eq!(inputs.windows[0].id, "7");
    assert!(inputs.windows[0].is_focused);

    let fake = Arc::new(Fake {
        commands: vec!["command1".into()],
        ..Fake::default()
    });
    let mut pending = PendingEvaluation::command(
        fake.clone(),
        ActiveCustomLayout::new("spiral", "function layout() {}"),
        "command1",
        state.active_window(),
        inputs,
    );
    let outcome = pending.wait().unwrap();
    let placed = outcome.placements;

    assert_eq!(outcome.state, Some(json!({ "n": 1 })));
    assert_eq!(pending.layout().state, Some(json!({ "n": 1 })));
    assert_eq!(placed.len(), 1);
    assert_eq!(placed[0].window, WindowId::new(7));
    assert_eq!(
        fake.seen
            .lock()
            .unwrap()
            .iter()
            .map(|request| request.operation.clone())
            .collect::<Vec<_>>()
            .as_slice(),
        [
            LayoutOperation::Command {
                command: "command1".into(),
                focused_window: Some("7".into()),
            },
            LayoutOperation::Describe,
            LayoutOperation::Evaluate,
        ]
    );
}

#[test]
fn describes_resolves_native_frames_and_evaluates_with_transactional_state() {
    let (state, output) = state_with_window();
    let inputs = layout_inputs(&state, output).unwrap();
    let fake = Arc::new(Fake {
        extends: Some("maximized".into()),
        ..Fake::default()
    });
    let mut layout = ActiveCustomLayout::new("custom", "source");
    layout.state = Some(json!({"before": true}));
    let mut pending = PendingEvaluation::geometry(fake.clone(), layout, inputs.clone());
    pending.wait().unwrap();
    let seen = fake.seen.lock().unwrap();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[0].operation, LayoutOperation::Describe);
    assert_eq!(seen[1].operation, LayoutOperation::Evaluate);
    assert_eq!(seen[1].state, Some(json!({"before": true})));
    let frames = seen[1].extended_frames.as_ref().unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].id, "7");
    assert_eq!(frames[0].frame, inputs.screen);
}

#[test]
fn unknown_extension_fails_before_evaluate_without_mutating_state() {
    let (state, output) = state_with_window();
    let inputs = layout_inputs(&state, output).unwrap();
    let fake = Arc::new(Fake {
        extends: Some("not-a-layout".into()),
        ..Fake::default()
    });
    let mut layout = ActiveCustomLayout::new("custom", "source");
    layout.state = Some(json!({"before": true}));
    let mut pending = PendingEvaluation::geometry(fake.clone(), layout, inputs);
    let failure = pending.wait().unwrap_err();
    assert_eq!(failure.code, CustomLayoutErrorCode::UnsupportedOperation);
    assert_eq!(pending.layout().state, Some(json!({"before": true})));
    assert_eq!(fake.seen.lock().unwrap().len(), 1);
}

#[test]
fn every_layout_key_resolves_an_extension() {
    // The extension names a layout by the key the user writes in the YAML
    // and sees in the tray, so every key of the core must resolve.
    for layout in LayoutId::ALL {
        assert_eq!(
            resolve_extension(layout.key()),
            Some(layout),
            "the layout key `{}` must resolve to its layout",
            layout.key()
        );
    }
}

#[test]
fn the_spelled_out_variant_name_still_resolves_an_extension() {
    // The spelled-out names are frozen: scripts written with them keep
    // working, whatever the layout keys become.
    let spelled_out = [
        ("Tall", LayoutId::Tall),
        ("TallRight", LayoutId::TallRight),
        ("Wide", LayoutId::Wide),
        ("TwoPane", LayoutId::TwoPane),
        ("TwoPaneRight", LayoutId::TwoPaneRight),
        ("ThreeColumnLeft", LayoutId::ThreeColumnLeft),
        ("MiddleWide", LayoutId::MiddleWide),
        ("ThreeColumnRight", LayoutId::ThreeColumnRight),
        ("FourColumnLeft", LayoutId::FourColumnLeft),
        ("FourColumnRight", LayoutId::FourColumnRight),
        ("Fullscreen", LayoutId::Maximized),
        ("Column", LayoutId::Column),
        ("Row", LayoutId::Row),
        ("Floating", LayoutId::Floating),
        ("WidescreenTall", LayoutId::WidescreenTall),
        ("WidescreenTallRight", LayoutId::WidescreenTallRight),
        ("Bsp", LayoutId::Bsp),
        ("Grid", LayoutId::Grid),
    ];
    for (name, layout) in spelled_out {
        assert_eq!(
            resolve_extension(name),
            Some(layout),
            "the spelled-out name `{name}` must resolve to its layout"
        );
    }
}

#[test]
fn an_extension_is_resolved_case_insensitively() {
    for layout in LayoutId::ALL {
        let key = layout.key();
        assert_eq!(
            resolve_extension(&key.to_ascii_uppercase()),
            Some(layout),
            "the layout key `{key}` must resolve regardless of its case"
        );
    }
}

#[test]
fn an_unknown_extension_resolves_to_nothing() {
    // An extension that names no layout resolves to nothing, so the
    // caller refuses it instead of falling back to a native layout.
    for extension in [
        "not-a-layout",
        "",
        "3column",
        "tall-ish",
        "three column left",
    ] {
        assert_eq!(
            resolve_extension(extension),
            None,
            "`{extension}` must not resolve to a layout"
        );
    }
}

#[test]
fn unexposed_commands_are_refused_not_ignored() {
    let (state, output) = state_with_window();
    let inputs = layout_inputs(&state, output).unwrap();
    let fake = Arc::new(Fake::default());
    let layout = ActiveCustomLayout::new("spiral", "function layout() {}");
    let mut pending = PendingEvaluation::command(fake, layout, "command2", None, inputs);
    let failure = pending.wait().unwrap_err();
    assert_eq!(failure.code, CustomLayoutErrorCode::UnsupportedOperation);
    assert_eq!(pending.layout().state, None);
}

#[test]
fn worker_problems_map_to_localizable_categories() {
    let (state, output) = state_with_window();
    let inputs = layout_inputs(&state, output).unwrap();
    let fake = Arc::new(Fake {
        error: Some(LayoutProblem::new(LayoutErrorCode::JsException, "boom")),
        ..Fake::default()
    });
    let layout = ActiveCustomLayout::new("spiral", "x");
    let mut pending =
        PendingEvaluation::command(fake, layout.clone(), "command1", None, inputs.clone());
    let failure = pending.wait().unwrap_err();
    assert_eq!(failure.code, CustomLayoutErrorCode::JavaScript);
    for locale in tessera_i18n::shipped_locales() {
        let text = failure.render(&Localizer::with_locale(locale));
        assert!(text.contains("boom"), "{locale}: {text}");
    }

    let unavailable = Arc::new(UnavailableEvaluator("no sidecar".into()));
    let mut pending = PendingEvaluation::geometry(unavailable, layout, inputs);
    let failure = pending.wait().unwrap_err();
    assert_eq!(failure.code, CustomLayoutErrorCode::Internal);
}

/// An operating system that refuses the evaluation thread.
struct NoThreads;

impl LayoutEvaluator for NoThreads {
    fn evaluate(
        &self,
        _request: LayoutRequest,
        _deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        unreachable!("no thread ever runs it")
    }

    fn evaluate_async(
        self: Arc<Self>,
        _request: LayoutRequest,
        _deadline: Duration,
    ) -> std::io::Result<
        thread::JoinHandle<Result<tessera_worker::ValidatedResponse, CustomLayoutError>>,
    > {
        Err(std::io::Error::other("EAGAIN"))
    }
}

#[test]
fn a_refused_evaluation_thread_fails_the_evaluation_instead_of_panicking() {
    let (state, output) = state_with_window();
    let layout = ActiveCustomLayout::new("spiral", "function layout() {}");
    for mut pending in [
        PendingEvaluation::geometry(
            Arc::new(NoThreads),
            layout.clone(),
            layout_inputs(&state, output).unwrap(),
        ),
        PendingEvaluation::geometry_after(
            Arc::new(NoThreads),
            layout.clone(),
            layout_inputs(&state, output).unwrap(),
            vec![LayoutChange::LayoutChange],
        ),
        PendingEvaluation::command(
            Arc::new(NoThreads),
            layout.clone(),
            "command1",
            state.active_window(),
            layout_inputs(&state, output).unwrap(),
        ),
    ] {
        let failure = pending.wait().unwrap_err();
        assert_eq!(failure.code, CustomLayoutErrorCode::Internal);
        assert!(failure.diagnostic.contains("EAGAIN"), "{failure:?}");
    }
}

#[test]
fn pending_evaluation_reports_failures_and_needs_no_worker_without_windows() {
    let (mut state, output) = state_with_window();
    let inputs = layout_inputs(&state, output).unwrap();
    let unavailable: Arc<dyn LayoutEvaluator> = Arc::new(UnavailableEvaluator("down".into()));
    let layout = ActiveCustomLayout::new("spiral", "x");

    let mut failing = PendingEvaluation::geometry(Arc::clone(&unavailable), layout.clone(), inputs);
    let failure = failing.wait().unwrap_err();
    assert_eq!(failure.code, CustomLayoutErrorCode::Internal);

    state.windows.clear();
    let empty = layout_inputs(&state, output).unwrap();
    let mut idle = PendingEvaluation::geometry(unavailable, layout, empty);
    let outcome = idle.poll().expect("nothing to wait for").unwrap();
    assert!(outcome.placements.is_empty());
}

#[test]
fn queued_changes_reach_the_layout_in_order_before_the_geometry() {
    let (state, output) = state_with_window();
    let inputs = layout_inputs(&state, output).unwrap();
    let fake = Arc::new(Fake::default());
    let changes = vec![
        LayoutChange::Add {
            window_id: Some("7".into()),
        },
        LayoutChange::FocusChanged {
            window_id: Some("7".into()),
        },
    ];
    let mut pending = PendingEvaluation::geometry_after(
        fake.clone(),
        ActiveCustomLayout::new("spiral", "x"),
        inputs.clone(),
        changes.clone(),
    );

    let outcome = pending.wait().unwrap();

    assert_eq!(outcome.state, Some(json!({ "n": 1 })));
    assert_eq!(outcome.placements.len(), 1);
    let seen = fake.seen.lock().unwrap();
    assert_eq!(
        seen.iter()
            .map(|request| request.operation.clone())
            .collect::<Vec<_>>(),
        vec![
            LayoutOperation::Change {
                change: changes[0].clone()
            },
            LayoutOperation::Change {
                change: changes[1].clone()
            },
            LayoutOperation::Describe,
            LayoutOperation::Evaluate,
        ]
    );
    // The state a change produced is threaded into the next request.
    assert_eq!(seen[1].state, Some(json!({ "n": 1 })));
    drop(seen);

    let mut space_change = PendingEvaluation::geometry_after(
        fake,
        ActiveCustomLayout::new("spiral", "x"),
        inputs,
        vec![LayoutChange::SpaceChange],
    );
    let outcome = space_change.wait().unwrap();
    assert_eq!(outcome.state, Some(json!({ "n": 1 })));
}

/// A fractional screen origin is rounded to the nearest pixel, the same way
/// the worker rounds a JavaScript frame. `as` used to truncate it (10.6 -> 10).
#[test]
fn native_frames_round_a_fractional_screen_origin() {
    let inputs = LayoutInputs {
        windows: vec![JsWindow::new(
            "7",
            Frame::new(0.0, 0.0, 300.0, 200.0),
            false,
        )],
        screen: Frame::new(10.6, 20.4, 1000.0, 600.0),
        native_options: LayoutOptions::default(),
    };

    let frames = native_frames("tall", &inputs).expect("a valid screen is placed");

    assert_eq!((frames[0].frame.x, frames[0].frame.y), (11.0, 20.0));
}

/// A frame that cannot be rounded is refused as invalid geometry. `as` used
/// to turn NaN into 0 and saturate an out-of-range value instead.
#[test]
fn native_frames_refuse_a_frame_that_cannot_be_rounded() {
    let screen = Frame::new(0.0, 0.0, 1000.0, 600.0);
    let window = |frame: Frame| JsWindow::new("7", frame, false);
    let inputs = |window_frame: Frame, screen: Frame| LayoutInputs {
        windows: vec![window(window_frame)],
        screen,
        native_options: LayoutOptions::default(),
    };

    for refused in [
        Frame::new(f64::NAN, 0.0, 300.0, 200.0),
        Frame::new(1e12, 0.0, 300.0, 200.0),
        Frame::new(0.0, 0.0, 0.2, 200.0),
    ] {
        let failure = native_frames("tall", &inputs(refused, screen))
            .expect_err("a window frame that cannot be rounded is refused");
        assert!(matches!(
            failure.code,
            CustomLayoutErrorCode::InvalidGeometry
        ));
    }

    let failure = native_frames(
        "tall",
        &inputs(
            Frame::new(0.0, 0.0, 300.0, 200.0),
            Frame::new(f64::NAN, 0.0, 1000.0, 600.0),
        ),
    )
    .expect_err("a screen frame that cannot be rounded is refused");
    assert!(matches!(
        failure.code,
        CustomLayoutErrorCode::InvalidGeometry
    ));
}

/// What every custom-layout engine answers before a script is selected: the
/// port contract the core build's Null Object and the evaluating engine share.
fn assert_idle_engine(mut engine: Box<dyn tessera_app::CustomLayoutPort>) {
    let localizer = Localizer::with_locale("en-US");
    let missing = tempfile::tempdir().unwrap().path().join("layouts");
    assert_eq!(engine.discover(&missing, &localizer), None);
    assert_eq!(engine.keys(), Vec::<String>::new());
    assert!(!engine.has_script("absent"));
    assert!(engine.load("absent", &localizer).is_err());
    assert!(engine.layout("absent").is_none());
    assert_eq!(engine.pending_jobs(), 0);
    assert!(!engine.job_in_flight(OutputId::new(0)));
    assert!(!engine.has_stateful_job("absent"));
    assert!(!engine.has_changes("absent"));
    assert!(engine.next_finished(&mut 0, &localizer).is_none());
}

#[test]
fn the_evaluating_engine_is_idle_until_a_script_is_selected() {
    assert_idle_engine(Box::new(CustomLayoutHost::new(default_evaluator(), None)));
}

#[test]
fn the_core_build_engine_refuses_every_layout() {
    assert_idle_engine(Box::new(tessera_app::NoCustomLayouts));
    let mut engine = tessera_app::NoCustomLayouts;
    let refusal = tessera_app::CustomLayoutPort::start_geometry(
        &mut engine,
        ActiveCustomLayout::new("x", "x"),
        OutputId::new(0),
        &Session::default(),
        false,
    )
    .unwrap_err();
    assert_eq!(
        refusal.message_id(),
        tessera_app::message_ids::COMMAND_UNAVAILABLE
    );
}

#[test]
fn swap_offer_trial_evaluates_without_changing_the_live_layout() {
    use tessera_app::CustomLayoutPort;

    struct Isolated;
    impl LayoutEvaluator for Isolated {
        fn isolated(&self) -> Option<Arc<dyn LayoutEvaluator>> {
            Some(Arc::new(MainFake))
        }
        fn evaluate(
            &self,
            _request: LayoutRequest,
            _deadline: Duration,
        ) -> Result<LayoutResponse, CustomLayoutError> {
            panic!("a trial must not run on the live evaluator")
        }
    }

    struct MainFake;
    impl LayoutEvaluator for MainFake {
        fn evaluate(
            &self,
            request: LayoutRequest,
            deadline: Duration,
        ) -> Result<LayoutResponse, CustomLayoutError> {
            let mut response = Fake::default().evaluate(request, deadline)?;
            if let Some(frame) = response
                .assignments
                .as_mut()
                .and_then(|frames| frames.get_mut("7"))
            {
                frame.is_main = Some(true);
            }
            Ok(response)
        }
    }

    let (state, output) = state_with_window();
    let mut host = CustomLayoutHost::new(Arc::new(Isolated), None);
    let mut live = ActiveCustomLayout::new("spiral", "x");
    live.state = Some(json!({ "n": 9 }));
    host.activate(live.clone());
    host.start_swap_trial(42, live.clone(), output, &state)
        .unwrap();
    assert_eq!(
        host.pending_jobs(),
        1,
        "trial must keep the poll loop awake"
    );
    let localizer = Localizer::with_locale("en-US");
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    let (generation, answer) = loop {
        if let Some(answer) = host.next_swap_trial(&localizer) {
            break answer;
        }
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        assert!(
            !remaining.is_zero() && host.wait_finished(remaining),
            "trial answer timed out"
        );
    };
    assert_eq!(generation, 42);
    assert_eq!(answer.output, output);
    let tessera_app::LayoutResult::Done(done) = answer.result else {
        panic!("trial failed")
    };
    assert_eq!(done.main_window, Some(WindowId::new(7)));
    assert_eq!(host.layout("spiral"), Some(&live));
    assert_eq!(host.pending_jobs(), 0);
}

#[test]
fn swap_offer_trial_refuses_a_shared_worker_without_disturbing_live_jobs() {
    use tessera_app::CustomLayoutPort;
    let (state, output) = state_with_window();
    let mut host = CustomLayoutHost::new(Arc::new(Fake::default()), None);
    let layout = ActiveCustomLayout::new("spiral", "x");
    host.start_geometry(layout.clone(), output, &state, false)
        .unwrap();
    let error = host
        .start_swap_trial(43, layout, output, &state)
        .unwrap_err();
    assert_eq!(
        error.message_id(),
        tessera_app::message_ids::COMMAND_UNAVAILABLE
    );
    assert!(host.job_in_flight(output));
    assert_eq!(host.pending_jobs(), 1);
}
