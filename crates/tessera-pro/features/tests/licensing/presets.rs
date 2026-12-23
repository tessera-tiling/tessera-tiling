// SPDX-License-Identifier: Elastic-2.0
//! Named layout presets are Pro: saving and applying one needs access, losing
//! Pro keeps the saved presets, and deleting one stays free.

use tessera_app::wiring::{App, Input};
use tessera_app_test_support::assert_eq;
use tessera_app_test_support::harness::{free, pro};
use tessera_control::Request;
use tessera_core::commands::Command;
use tessera_i18n::{Message, ids as message_ids};

use crate::session::session_with_access;

fn act(app: &mut App, id: &str) -> Result<(), Message> {
    app.handle(Input::Action(id.into()))
        .result
        .map(drop)
        .map_err(|error| error.message_id())
}

#[test]
fn a_pro_session_saves_applies_and_deletes_a_preset() {
    let (_dir, mut app) = session_with_access("", pro());
    act(&mut app, "save-preset-desk").unwrap();
    assert!(app.state().presets.get("desk").is_some());
    act(&mut app, "apply-preset-desk").unwrap();
    assert_eq!(
        act(&mut app, "apply-preset-missing"),
        Err(message_ids::ERROR_APP_COMMAND_INVALID_VALUE)
    );
    act(&mut app, "delete-preset-desk").unwrap();
    assert!(app.state().presets.is_empty());
}

#[test]
fn a_free_session_refuses_saving_and_applying_presets_but_deletes_them() {
    let (_dir, mut app) = session_with_access("", pro());
    act(&mut app, "save-preset-desk").unwrap();
    assert!(app.state().presets.get("desk").is_some());

    app.with_feature_access(free());
    for id in ["save-preset-other", "apply-preset-desk"] {
        assert_eq!(
            act(&mut app, id),
            Err(message_ids::ERROR_PRO_REQUIRED),
            "{id}"
        );
    }
    assert!(app.state().presets.get("other").is_none());
    // Losing Pro keeps the saved presets; deleting one stays free.
    assert!(app.state().presets.get("desk").is_some());
    act(&mut app, "delete-preset-desk").unwrap();
    assert!(app.state().presets.is_empty());
}

#[test]
fn an_unknown_platform_refuses_saving_a_preset_as_unavailable() {
    let (_dir, mut app) = session_with_access(
        "",
        tessera_app::uniform_state(tessera_ui::extension::FeatureGate::Unsupported),
    );
    assert_eq!(
        act(&mut app, "save-preset-desk"),
        Err(message_ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE)
    );
    assert!(app.state().presets.is_empty());
}

/// What `submit` answers at once to an agent that sends `request`.
fn ask(app: &mut App, request: Request) -> Option<tessera_control::Response> {
    use tessera_app::control::{ControlJob, PendingOps};
    let (reply, mut answer) = tokio::sync::oneshot::channel();
    PendingOps::default().submit(
        app,
        &|_| true,
        ControlJob {
            number: None,
            request,
            deadline: tessera_control::CONFIRM_DEADLINE,
            reply,
        },
        std::time::Instant::now(),
    );
    answer.try_recv().ok()
}

/// An agent saves and applies a preset by the same commands as a key.
#[test]
fn an_agent_saves_and_applies_a_preset() {
    let (_dir, mut app) = session_with_access("", pro());
    let answer = ask(
        &mut app,
        Request::Agent(tessera_control::AgentRequest::Mutate {
            tool: "save_preset",
            command: Command::SavePreset("desk".to_owned()),
        }),
    );
    let saved = app.state().presets.get("desk").cloned();
    assert!(saved.is_some(), "{answer:?}");

    let before = app.state().effective(None).options.main_pane_count;
    app.handle(Input::Command(Command::SetMainPaneCount(before + 1)))
        .result
        .map(drop)
        .unwrap();
    let answer = ask(
        &mut app,
        Request::Agent(tessera_control::AgentRequest::Mutate {
            tool: "apply_preset",
            command: Command::ApplyPreset("desk".to_owned()),
        }),
    );
    assert_eq!(
        app.state().effective(None).options.main_pane_count,
        before,
        "{answer:?}"
    );
}

/// Without a licence the agent reads why, and nothing is saved.
#[test]
fn an_agent_without_a_licence_is_told_that_pro_is_required() {
    use tessera_core::mcp::{Outcome, RejectCode};
    let (_dir, mut app) = session_with_access("", free());
    let answer = ask(
        &mut app,
        Request::Agent(tessera_control::AgentRequest::Mutate {
            tool: "save_preset",
            command: Command::SavePreset("desk".to_owned()),
        }),
    );
    assert!(
        matches!(
            &answer,
            Some(tessera_control::Response::Mutation(
                Outcome::Rejected { code: RejectCode::Unavailable, detail: Some(reason) },
                _
            )) if reason.contains("Pro")
        ),
        "{answer:?}"
    );
    assert!(app.state().presets.is_empty());
}

#[path = "../../../mcp/tests/common/sample_arguments.rs"]
mod sample_arguments;

/// A tool can be refused for its target, never because no part of the build runs it.
#[test]
fn every_changing_tool_is_run_by_this_build() {
    use tessera_core::mcp::{Outcome, RejectCode, ToolClass};
    let changing = tessera_mcp::tools::registry()
        .iter()
        .filter(|spec| spec.class == ToolClass::Mutate);
    let unavailable: Vec<&str> = changing
        .filter(|spec| {
            let (_dir, mut app) = session_with_access("", pro());
            let arguments = sample_arguments::sample_arguments(spec.name);
            let request = spec
                .build(&arguments)
                .expect("the sample arguments are valid");
            matches!(
                ask(&mut app, request),
                Some(tessera_control::Response::Mutation(
                    Outcome::Rejected {
                        code: RejectCode::Unavailable,
                        ..
                    },
                    _
                ))
            )
        })
        .map(|spec| spec.name)
        .collect();
    assert_eq!(unavailable, Vec::<&str>::new());
}

/// A preset and the layout it applies are there after a restart.
#[rstest::rstest]
fn an_applied_preset_survives_a_restart(
    #[values(true, false)] areas: bool,
    #[values(true, false)] independent: bool,
) {
    use std::sync::Arc;
    use tessera_app_test_support::harness::{Factory, Shared, snapshot};
    use tessera_core::layout::LayoutId;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        format!("layouts: [tall, wide]\nfloat-small-windows: false\nper-workspace-layouts: {areas}\nindependent-layouts-per-output: {independent}\n"),
    )
    .unwrap();
    let shared = Arc::new(Shared::default());
    *shared.inventory.lock().unwrap() = Some(snapshot());
    *shared.apply_frames.lock().unwrap() = true;
    let open = || {
        let factory: &'static Factory = Box::leak(Box::new(Factory(Arc::clone(&shared))));
        let mut app = App::load_with_registry_and_env(
            path.clone(),
            "en",
            &tessera_backend::BackendRegistry::new().register(factory),
            Box::new(tessera_app::wiring::SystemClock),
            tessera_app::wiring::StartupEnv {
                extensions: tessera_app::Extensions::none()
                    .with_handler(tessera_pro::presets::PresetHandler)
                    .with_license(tessera_app_test_support::extension::FakeLicense(pro())),
                ..tessera_app::wiring::StartupEnv::hermetic()
            },
        )
        .unwrap()
        .0;
        app.handle(Input::Start).result.map(drop).unwrap();
        app
    };
    let seen = |app: &App| {
        (
            app.state().presets.clone(),
            format!("{:?}", tessera_control::StateView::new(app.state()).outputs),
        )
    };
    let mut app = open();
    for command in [
        Command::SelectLayout(LayoutId::Wide),
        Command::SetMainPaneRatio(0.62),
        Command::SetMainPaneCount(2),
        Command::SavePreset("desk".into()),
        Command::SelectLayout(LayoutId::Tall),
        Command::SetMainPaneRatio(0.8),
        Command::ApplyPreset("desk".into()),
    ] {
        app.handle(Input::Command(command))
            .result
            .map(drop)
            .unwrap();
    }
    let before = seen(&app);
    app.handle(Input::Shutdown).result.map(drop).unwrap();
    drop(app);
    assert_eq!(seen(&open()), before);
}
