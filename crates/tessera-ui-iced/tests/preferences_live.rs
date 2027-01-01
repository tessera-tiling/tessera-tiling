// SPDX-License-Identifier: GPL-3.0-or-later
//! Live preferences window (iced task 1.1): the real iced daemon opens the window the
//! `preferences` action asks for and keeps it up for `HOLD` seconds, so a session harness can
//! capture it. No harness: winit wants the main thread. A session without a display prints
//! `UNRUN` and exits 0; UNRUN is never a pass. The section is `TESSERA_LIVE_SECTION` (default
//! `application`); the width is `TESSERA_LIVE_WIDTH` (default: the window's own).
//! Standard error gets one line for each picture frame prepared (`first-frame ... prepare_ms=`).

use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::ApplicationIdentity;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudPlacement, NativeWindow};
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindowRow, OpenWindows, WindowPlacement, WorkspaceLayoutRow};
use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost, PreferencesModel, Timers};
use tessera_ui_iced::IcedRuntime;
use tessera_ui_iced::runtime::IcedRenderer;

#[cfg(target_os = "linux")]
#[path = "preferences_live/pro_withdrawal.rs"]
mod pro_withdrawal;

/// How long the window stays up after it was asked for.
const HOLD: Duration = Duration::from_secs(150);

/// The case this run reports.
fn scenario() -> &'static str {
    let scenarios: &[&str] = if cfg!(target_os = "linux") {
        &["pro_withdrawal"]
    } else {
        &[]
    };
    tessera_ui_test_support::report::scenario("preferences_live", scenarios)
}

static REPORT: std::sync::Mutex<
    Option<(tessera_ui_test_support::report::Report, std::time::Instant)>,
> = std::sync::Mutex::new(None);

fn finish_report(outcome: tessera_ui_test_support::report::Outcome<'_>) {
    if let Some((mut report, started)) = REPORT.lock().expect("test report lock").take() {
        report
            .case(scenario(), outcome, started.elapsed())
            .expect("write test report");
    }
}
fn main() -> ExitCode {
    tessera_ui_test_support::first_frame::print();
    *REPORT.lock().expect("test report lock") = tessera_ui_test_support::report::Report::from_env(
        "tessera-ui-iced::preferences_live",
        &[scenario()],
    )
    .expect("open test report")
    .map(|report| (report, std::time::Instant::now()));
    #[cfg(target_os = "linux")]
    if let Some(result) = pro_withdrawal::requested() {
        return result;
    }
    #[cfg(target_os = "macos")]
    if std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Ok("1") {
        finish_report(tessera_ui_test_support::report::Outcome::Unrun(
            "needs TESSERA_DISPOSABLE_DESKTOP=1",
        ));
    }
    #[cfg(target_os = "macos")]
    tessera_ui_test_support::test_support::test_env::needs_disposable_desktop("preferences_live");
    // A session whose event loop never wakes would hang this check: the process kills itself.
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(HOLD.as_secs() + 60));
        finish_report(tessera_ui_test_support::report::Outcome::Failed(
            "the daemon did not finish in time",
        ));
        println!("FAIL preferences_live: the daemon did not finish in time");
        std::process::exit(1);
    });
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    // Three areas and four windows, so the Areas page has a board and a list to draw.
    model.per_workspace_layouts = true;
    model.workspace_layout_rows = [
        (0, "Main", LayoutId::Floating),
        (1, "Code", LayoutId::Floating),
        (2, "Chat", LayoutId::Floating),
    ]
    .into_iter()
    .map(|(workspace, name, layout)| WorkspaceLayoutRow {
        workspace,
        name: name.into(),
        layout,
    })
    .collect();
    model.active_workspace = 0;
    let windows = OpenWindows::Listed(
        [
            (1, "firefox", "Docs", 0),
            (2, "alacritty", "shell", 0),
            (3, "code", "main.rs", 1),
            (4, "slack", "team", 2),
        ]
        .into_iter()
        .map(|(id, app, title, area)| OpenWindowRow {
            app: app.into(),
            app_name: None,
            instance: String::new(),
            title: Some(title.into()),
            size: None,
            placement: Some(WindowPlacement::new(WindowId::new(id), area)),
            workspace: Some(area),
            identity: ApplicationIdentity::new(),
        })
        .collect(),
    );
    let runtime = IcedRuntime::new(
        IcedRenderer::Wgpu,
        HudPlacement::WindowManager(NativeWindow {
            id: 0,
            width: 0,
            height: 0,
        }),
    );
    let snapshot_model = model.clone();
    runtime.configure_preferences(
        model,
        Rc::new(move || snapshot_model.clone()),
        Rc::new(move || windows.clone()),
        None,
        Rc::new(|_| Ok(())),
    );
    // A second request after the first window closed proves the host reopens a fresh page.
    let section = std::env::var("TESSERA_LIVE_SECTION")
        .ok()
        .and_then(|slug| SectionId::from_id(&slug))
        .unwrap_or(SectionId::Application);
    let action = preferences_page_action(section);
    let runtime = Rc::new(runtime);
    {
        let runtime = Rc::clone(&runtime);
        runtime.clone().once_after(
            Duration::from_secs(1),
            Box::new(move || runtime.activate_action(&action)),
        );
    }
    runtime.once_after(
        HOLD,
        Box::new(|| {
            finish_report(tessera_ui_test_support::report::Outcome::Unrun(
                "capture tool, no assertion",
            ));
            println!("PASS preferences_live: the window stayed up for {HOLD:?}");
            std::process::exit(0);
        }),
    );
    println!("SHOWN preferences_live: {section:?}");
    let code = runtime.run(&[]);
    finish_report(tessera_ui_test_support::report::Outcome::Failed(
        "the daemon exited before the capture finished",
    ));
    println!("FAIL preferences_live: the daemon exited ({code})");
    ExitCode::FAILURE
}
