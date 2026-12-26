// SPDX-License-Identifier: Elastic-2.0
//! Custom-layout failures as the user reads them, and the worker's problems
//! carried as a command detail.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tessera_app::control::{ControlJob, PendingOps};
use tessera_app::wiring::Input;
use tessera_app::{AppError, fatal_message_in, message_ids};
use tessera_app_test_support::harness::*;
use tessera_backend::{BackendEvent, WindowId};
use tessera_control::{AgentRequest, CONFIRM_DEADLINE, Request, Response};
use tessera_core::mcp::{Basis, Outcome, UnconfirmedReason};
use tessera_i18n::{Localizer, shipped_locales};
use tessera_pro::custom_layout::{
    CustomLayoutErrorCode, LayoutEvaluator, custom_layout_error_message,
};
use tessera_protocol::PROTOCOL_VERSION;
use tessera_protocol::request::{LayoutChange, LayoutOperation, LayoutRequest};
use tessera_protocol::response::{JsFrame, LayoutErrorCode, LayoutProblem, LayoutResponse};
use tessera_worker::CustomLayoutError;

use super::dispatch::FakeEvaluator;
use super::install_sidecar;

#[test]
fn test_native_custom_layout_error_formatting() {
    let test_codes = [
        CustomLayoutErrorCode::ProtocolVersion,
        CustomLayoutErrorCode::InvalidRequest,
        CustomLayoutErrorCode::DeadlineExceeded,
        CustomLayoutErrorCode::JavaScript,
        CustomLayoutErrorCode::InvalidGeometry,
        CustomLayoutErrorCode::UnsupportedOperation,
        CustomLayoutErrorCode::Internal,
        CustomLayoutErrorCode::SandboxUnavailable,
    ];

    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);

        for code in test_codes {
            // Without diagnostic context: returns plain message
            let plain = custom_layout_error_message(&localizer, code, "");
            assert!(
                !plain.is_empty(),
                "custom layout error {code:?} in {locale} must not be empty"
            );
            assert!(
                !plain.contains("()"),
                "empty diagnostic must not format empty parens"
            );

            // With diagnostic context: appends formatted parenthetical detail
            let diagnostic_info = "syntax error at line 42";
            let with_diag = custom_layout_error_message(&localizer, code, diagnostic_info);
            assert!(
                with_diag.starts_with(&plain),
                "formatted error must begin with base error message"
            );
            assert!(
                with_diag.ends_with(&format!("({diagnostic_info})")),
                "formatted error must end with parenthetical diagnostic info"
            );
        }
    }
}

#[test]
fn custom_layout_errors_use_typed_localized_prose_and_keep_diagnostics() {
    let diagnostic = "ReferenceError: privateThing is not defined";

    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let message =
            custom_layout_error_message(&localizer, CustomLayoutErrorCode::JavaScript, diagnostic);
        let expected = localizer.text("error-custom-layout-js-exception");

        assert!(message.starts_with(&expected));
        assert!(message.contains(diagnostic));
        assert_ne!(message, diagnostic, "raw worker error became user prose");
    }

    let localizer = Localizer::with_locale("en");
    assert_eq!(
        custom_layout_error_message(&localizer, CustomLayoutErrorCode::Internal, ""),
        localizer.text("error-custom-layout-internal")
    );
}

#[test]
fn custom_layout_messages_keep_their_diagnostic_in_every_language() {
    let en_localizer = Localizer::with_locale("en");
    let pt_localizer = Localizer::with_locale("pt-BR");

    // Custom layout error message parity
    let layout_codes = [
        CustomLayoutErrorCode::InvalidRequest,
        CustomLayoutErrorCode::ProtocolVersion,
        CustomLayoutErrorCode::JavaScript,
        CustomLayoutErrorCode::InvalidGeometry,
        CustomLayoutErrorCode::DeadlineExceeded,
        CustomLayoutErrorCode::UnsupportedOperation,
        CustomLayoutErrorCode::Internal,
        CustomLayoutErrorCode::SandboxUnavailable,
    ];

    for code in layout_codes {
        let text_en = custom_layout_error_message(&en_localizer, code, "worker failed");
        let text_pt = custom_layout_error_message(&pt_localizer, code, "worker failed");

        assert!(
            !text_en.trim().is_empty(),
            "en custom layout message must not be empty for {code:?}"
        );
        assert!(
            !text_pt.trim().is_empty(),
            "pt-BR custom layout message must not be empty for {code:?}"
        );
        assert!(
            text_en.ends_with(" (worker failed)"),
            "en custom layout message must retain diagnostic suffix: {text_en}"
        );
        assert!(
            text_pt.ends_with(" (worker failed)"),
            "pt-BR custom layout message must retain diagnostic suffix: {text_pt}"
        );

        // Without diagnostic
        let text_en_bare = custom_layout_error_message(&en_localizer, code, "");
        let text_pt_bare = custom_layout_error_message(&pt_localizer, code, "");
        assert!(!text_en_bare.contains('('));
        assert!(!text_pt_bare.contains('('));
    }
}

#[test]
fn a_worker_problem_renders_as_the_command_detail() {
    // 4. Protocol / Wire error sources
    let protocol_codes = [
        LayoutErrorCode::InvalidRequest,
        LayoutErrorCode::ProtocolVersion,
        LayoutErrorCode::JsException,
        LayoutErrorCode::InvalidGeometry,
        LayoutErrorCode::DeadlineExceeded,
        LayoutErrorCode::UnsupportedOperation,
        LayoutErrorCode::Internal,
        LayoutErrorCode::SandboxUnavailable,
    ];

    for code in protocol_codes {
        let problem = LayoutProblem {
            code,
            message: format!("protocol failure: {code:?}"),
        };
        let serialized = serde_json::to_string(&problem).expect("serialize LayoutProblem");
        let err = AppError::with_detail(message_ids::COMMAND, &serialized);

        for locale in [Some("en"), Some("pt-BR"), None] {
            let rendered = fatal_message_in(&err, locale);
            assert!(!rendered.trim().is_empty());
            assert!(rendered.contains(&serialized));
        }
    }
}

/// What an agent reads after it selected a custom layout whose script answers `problem`.
fn answer_to_select(problem: Option<LayoutProblem>) -> Outcome {
    let dir = tempfile::tempdir().unwrap();
    let layouts = dir.path().join("layouts");
    std::fs::create_dir(&layouts).unwrap();
    std::fs::write(layouts.join("spiral.js"), "function layout() {}").unwrap();
    // The evaluator answers with frames of the first monitor only.
    let mut inventory = snapshot();
    inventory
        .windows
        .retain(|window| window.output == Some(SCREEN_A));
    let mut fx = fixture_in(dir, CONFIG, Some(inventory));
    *fx.shared.apply_frames.lock().unwrap() = true;
    install_sidecar(
        &mut fx.session,
        Arc::new(FakeEvaluator {
            seen: Arc::new(Mutex::new(Vec::new())),
            problem,
        }),
        None,
    );

    let mut ops = PendingOps::default();
    let (reply, mut receiver) = tokio::sync::oneshot::channel();
    let asked = Instant::now();
    ops.submit(
        &mut fx.session,
        &|_| true,
        ControlJob {
            number: None,
            request: Request::Agent(AgentRequest::SelectCustomLayout("spiral".into())),
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        asked,
    );
    for _ in 0..50 {
        fx.session.handle(Input::Tick).result.unwrap();
        ops.evaluate(&fx.session, asked);
        match receiver.try_recv() {
            Ok(Response::Mutation(outcome, _)) => return outcome,
            Ok(other) => panic!("{other:?}"),
            // The script runs beside the loop: nothing is answered before it does.
            Err(_) => assert!(
                fx.session.pending_custom_layouts() == 0
                    || fx.session.wait_for_custom_layout(Duration::from_secs(10)),
                "the script never answered"
            ),
        }
    }
    panic!("no answer: {:?}", fx.session.divergences());
}

/// The layout is active and its script arranged nothing: the agent reads why, at once.
#[test]
fn a_custom_layout_whose_script_throws_is_not_answered_as_confirmed() {
    let answer = answer_to_select(Some(LayoutProblem {
        code: LayoutErrorCode::JsException,
        message: "ReferenceError: spiral is not defined".into(),
    }));
    let Outcome::Unconfirmed {
        reason: UnconfirmedReason::Divergence,
        detail: Some(detail),
        ..
    } = answer
    else {
        panic!("{answer:?}");
    };
    assert!(
        detail.contains("ReferenceError: spiral is not defined"),
        "{detail}"
    );
}

#[test]
fn a_custom_layout_whose_script_arranges_the_windows_is_confirmed() {
    assert_eq!(
        answer_to_select(None),
        Outcome::Confirmed {
            basis: Basis::Backend
        }
    );
}

/// Fails the next `failures` geometry evaluations of window 4, else gives each window a 100 px square.
#[derive(Default)]
struct Flaky {
    failures: AtomicUsize,
    heard: Mutex<Vec<LayoutOperation>>,
}

impl LayoutEvaluator for Flaky {
    fn evaluate(
        &self,
        request: LayoutRequest,
        deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        self.heard.lock().unwrap().push(request.operation.clone());
        if request.operation == LayoutOperation::Evaluate
            && request.windows.iter().any(|window| window.id == "4")
            && self
                .failures
                .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                    left.checked_sub(1)
                })
                .is_ok()
        {
            return Err(CustomLayoutError::DeadlineExceeded { deadline });
        }
        let square = JsFrame {
            x: request.screen_frame.x,
            y: request.screen_frame.y,
            width: 100.0,
            height: 100.0,
            is_main: None,
            unconstrained_dimension: None,
        };
        Ok(LayoutResponse {
            protocol_version: PROTOCOL_VERSION,
            assignments: Some(
                request
                    .windows
                    .iter()
                    .map(|window| (window.id.clone(), square))
                    .collect(),
            ),
            state: None,
            commands: Vec::new(),
            extends: None,
            error: None,
        })
    }
}

/// A session at rest under a custom layout, after which window 4 opens and `failures`
/// evaluations in a row fail. Gives what the user was told.
fn window_four_opens(failures: usize) -> (Fixture, Arc<Flaky>, Vec<String>) {
    let mut fx = fixture(CONFIG);
    *fx.shared.apply_frames.lock().unwrap() = true;
    let flaky = Arc::new(Flaky::default());
    install_sidecar(&mut fx.session, Arc::clone(&flaky) as _, None);
    fx.session
        .adopt_custom_layout(tessera_app::ActiveCustomLayout::new("square", "x"))
        .unwrap();
    fx.push_event(BackendEvent::OutputsChanged);
    settle(&mut fx.session);
    fx.shared.take();
    flaky.heard.lock().unwrap().clear();

    flaky.failures.store(failures, Ordering::SeqCst);
    *fx.shared.inventory.lock().unwrap() = Some(inventory_with_window_four());
    fx.push_event(BackendEvent::WindowAppeared(WindowId::new(4)));
    let told = settle(&mut fx.session);
    (fx, flaky, told)
}

fn count(flaky: &Flaky, operation: &LayoutOperation) -> usize {
    let heard = flaky.heard.lock().unwrap();
    heard.iter().filter(|heard| *heard == operation).count()
}

fn window_four_added() -> LayoutOperation {
    LayoutOperation::Change {
        change: LayoutChange::Add {
            window_id: Some("4".into()),
        },
    }
}

#[test]
fn a_window_is_tiled_when_the_first_evaluation_after_it_opens_fails() {
    let (fx, flaky, told) = window_four_opens(1);

    let placed = requested_frames(&fx.shared.take());
    assert!(
        placed.contains(&(4, 0, 0, 100, 100)),
        "window 4 has no frame: {placed:?}"
    );
    assert_eq!(told, Vec::<String>::new(), "the failure healed by itself");
    assert_eq!(count(&flaky, &window_four_added()), 2, "each try sends it");
}

#[test]
fn a_second_failure_is_told_once_and_waits_for_the_next_event() {
    let (mut fx, flaky, told) = window_four_opens(2);

    assert_eq!(told.len(), 1, "{told:?}");
    let evaluations = count(&flaky, &LayoutOperation::Evaluate);
    fx.session.handle(Input::Tick).result.unwrap();
    assert_eq!(fx.session.pending_custom_layouts(), 0);
    assert_eq!(count(&flaky, &LayoutOperation::Evaluate), evaluations);
    let placed = requested_frames(&fx.shared.take());
    assert!(placed.iter().all(|frame| frame.0 != 4), "{placed:?}");

    // The script still hears of window 4 once after the two tries: from the other monitor it
    // arranges, or with the event that follows.
    fx.push_event(BackendEvent::OutputsChanged);
    settle(&mut fx.session);
    assert_eq!(count(&flaky, &window_four_added()), 3);
    assert!(requested_frames(&fx.shared.take()).contains(&(4, 0, 0, 100, 100)));
}
