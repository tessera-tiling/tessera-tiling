// SPDX-License-Identifier: Elastic-2.0
//! A lease that ends by the clock while the session runs: what needs Pro stops, as on every other
//! loss of Pro, once the issuer refused to renew it. Without a refusal nothing stops.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;
use tessera_app::wiring::{App, Input, StartupEnv, preferences_model};
use tessera_app_test_support::harness::{Factory, Shared, settle};
use tessera_app_test_support::launcher::FakeLauncher;
use tessera_app_test_support::{FakeContextProfiles, FakeWallClock, assert_eq};
use tessera_backend::BackendRegistry;
use tessera_backend_test_support::FakeClock;
use tessera_core::commands::Command;
use tessera_core::model::{ArrangementMode, IdentityField, OutputKey};
use tessera_core::profiles::{Fact, LocalMinute, LocalTime, Weekday};
use tessera_core::saved_session::{
    AppKey, LaunchHandle, RestoreOutcome, SavedSession, SessionEntry, SessionName, SlotPlacement,
};
use tessera_i18n::ids;
use tessera_pro::LicenseSource;
use tessera_pro::custom_layout::{CustomLayoutHost, LayoutEvaluator};
use tessera_pro::seat::IssuerError;
use tessera_protocol::request::LayoutRequest;
use tessera_protocol::response::{JsFrame, LayoutResponse};
use tessera_ui::preferences::CustomLayoutStatus;
use tessera_worker::CustomLayoutError;

use crate::seat_fakes::{IAT, LICENSE, LIFETIME, Rig, Script, rig};
use crate::wiring_license::{TEST_TRUST, VALID};

const LAYOUTS: &str = "layouts:\n  - tall\n";

/// [`LAYOUTS`] with a profile that is active on the evening of [`session`].
const EVENING: &str = "\
layouts:
  - tall
profiles:
  - name: evening
    when:
      time: { days: [mon], from: \"18:00\", to: \"23:00\" }
    set:
      window-margin-size: 12
";

/// A custom layout that puts each window in a square of its monitor no built-in layout gives.
struct Squares;

impl LayoutEvaluator for Squares {
    fn evaluate(
        &self,
        request: LayoutRequest,
        _deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        let square = |id: &String| {
            let frame = JsFrame {
                x: request.screen_frame.x,
                y: request.screen_frame.y,
                width: 100.0,
                height: 100.0,
                is_main: None,
                unconstrained_dimension: None,
            };
            (id.clone(), frame)
        };
        Ok(LayoutResponse {
            protocol_version: tessera_protocol::PROTOCOL_VERSION,
            assignments: Some(request.windows.iter().map(|w| square(&w.id)).collect()),
            state: None,
            commands: Vec::new(),
            extends: None,
            error: None,
        })
    }
}

/// A session on `config` with the seat of `rig`, on a Monday evening: the custom layout `spiral`
/// arranges the windows and a restore waits for Gimp.
fn session(dir: &Path, rig: &Rig, config: &str) -> (App, Arc<Shared>) {
    let file = dir.join("tessera.yml");
    std::fs::write(&file, config).unwrap();
    std::fs::create_dir(dir.join("layouts")).unwrap();
    std::fs::write(dir.join("layouts/spiral.js"), "function layout() {}").unwrap();
    let key = dir.join("license.key");
    std::fs::write(&key, VALID).unwrap();
    let shared = Arc::new(Shared::default());
    *shared.apply_frames.lock().unwrap() = true;
    let factory: &'static Factory = Box::leak(Box::new(Factory(Arc::clone(&shared))));
    let license = tessera_pro::ProLicense::new(LicenseSource {
        path: Some(key),
        trusted: &TEST_TRUST,
        seats: Some(rig.seats.clone()),
    });
    let (mut app, _) = App::load_with_registry_and_env(
        file,
        "en",
        &BackendRegistry::new().register(factory),
        Box::new(FakeClock::new()),
        StartupEnv {
            extensions: tessera_app::Extensions::none().with_license(license),
            ..StartupEnv::hermetic()
        },
    )
    .unwrap();

    app.install_custom_layouts(Box::new(CustomLayoutHost::new(Arc::new(Squares), None)));
    let evening = Arc::new(FakeWallClock::default());
    evening.set(Fact::Known(LocalTime {
        day: Weekday::Mon,
        minute: LocalMinute::from_hm(19, 0).unwrap(),
    }));
    app.install_context_profiles(Box::new(FakeContextProfiles::new(evening)));
    app.handle(Input::Action("select-custom-spiral".into()))
        .result
        .unwrap();
    let gimp = AppKey {
        field: IdentityField::WmClass,
        value: "Gimp".into(),
    };
    let work = SavedSession {
        version: 1,
        name: SessionName::new("work").unwrap(),
        saved_at_unix: 0,
        entries: vec![SessionEntry {
            app: gimp.clone(),
            title_pattern: None,
            output: OutputKey::new("A"),
            workspace: None,
            slot: SlotPlacement::Floating { frame: None },
            state: Default::default(),
        }],
    };
    let launcher =
        FakeLauncher::default().with_app(gimp, LaunchHandle::Command(vec!["gimp".into()]));
    app.start_restore(work, std::rc::Rc::new(launcher), true)
        .unwrap();
    settle(&mut app);
    app.drain_feedback();
    shared.take();
    assert_eq!(layout_in_force(&app), Some("spiral"));
    assert!(app.restore_in_progress());
    (app, shared)
}

fn layout_in_force(app: &App) -> Option<&str> {
    app.custom_layout_of(app.state().command_output())
        .map(|layout| layout.key.as_str())
}

fn profile(app: &App) -> Option<&str> {
    app.active_profile().map(|name| name.as_str())
}

/// A session on `config` one tick after its lease ended with a renewal the issuer refused, the notices of
/// that tick and what it asked of the backend.
fn refused_and_ended(config: &str) -> (tempfile::TempDir, App, Vec<String>, Vec<String>) {
    tessera_pro::i18n::register();
    let refusal = || Script::Answer(json!({ "outcome": "update_required" }));
    let rig = rig().activated();
    rig.issuer.then(refusal());
    rig.seats.refresh(LICENSE).unwrap_err();
    let dir = tempfile::tempdir().unwrap();
    let (mut app, shared) = session(dir.path(), &rig, config);
    let (notices, asked) = end_the_lease(&mut app, &shared, &rig, refusal());
    (dir, app, notices, asked)
}

/// One tick after the lease ended, while the issuer gives `answer` to the next renewal: the
/// notices of the tick and what it asked of the backend.
fn end_the_lease(
    app: &mut App,
    shared: &Shared,
    rig: &Rig,
    answer: Script,
) -> (Vec<String>, Vec<String>) {
    rig.issuer.then(answer);
    rig.clock.set(IAT + LIFETIME);
    let handled = app.handle(Input::Tick);
    handled.result.unwrap();
    let notices = handled.feedback.into_iter().map(|notice| notice.text);
    (notices.collect(), shared.take())
}

/// Without a profile: leaving one arranges the windows too, and would hide a layout that stays.
#[test]
fn the_end_of_a_refused_lease_suspends_the_custom_layout_and_says_so() {
    let (_dir, app, notices, asked) = refused_and_ended(LAYOUTS);
    assert_eq!(layout_in_force(&app), None);
    let native = ["geometry:1:0,0,500x800", "geometry:2:500,0,500x800"];
    assert!(
        native
            .iter()
            .all(|frame| asked.iter().any(|did| did == frame)),
        "the windows stay where the custom layout put them: {asked:?}"
    );
    let suspended = app
        .localizer()
        .text(ids::UI_FEATURE_GATE_CUSTOM_LAYOUT_SUSPENDED);
    assert_eq!(
        notices.iter().filter(|text| **text == suspended).count(),
        1,
        "{notices:?}"
    );
}

#[test]
fn the_end_of_a_refused_lease_cancels_the_restore() {
    let (_dir, app, _, _) = refused_and_ended(LAYOUTS);
    assert!(!app.restore_in_progress());
    assert_eq!(
        app.last_restore_report().unwrap().outcomes,
        [RestoreOutcome::Failed {
            error: ids::ERROR_PRO_REQUIRED.as_str().to_owned()
        }]
    );
}

#[test]
fn the_end_of_a_refused_lease_leaves_the_profile() {
    let (_dir, app, _, _) = refused_and_ended(EVENING);
    assert_eq!(profile(&app), None);
}

#[test]
fn the_end_of_a_lease_nobody_refused_stops_nothing() {
    let rig = rig().activated();
    let dir = tempfile::tempdir().unwrap();
    let (mut app, shared) = session(dir.path(), &rig, EVENING);
    let unreachable = Script::Fail(IssuerError::Unreachable);
    assert_eq!(profile(&app), Some("evening"));

    let (notices, asked) = end_the_lease(&mut app, &shared, &rig, unreachable);

    assert_eq!(layout_in_force(&app), Some("spiral"));
    assert_eq!(profile(&app), Some("evening"));
    assert!(app.restore_in_progress());
    assert_eq!((notices, asked), (Vec::new(), Vec::new()));
}

/// From the end of the lease to the next tick the license refuses, so a layout in between is native.
#[test]
fn a_swap_before_the_lease_is_read_again_does_not_leave_the_native_layout() {
    let rig = rig().activated();
    let dir = tempfile::tempdir().unwrap();
    let (mut app, shared) = session(dir.path(), &rig, LAYOUTS);
    rig.issuer.then(Script::Fail(IssuerError::Unreachable));
    rig.clock.set(IAT + LIFETIME);
    app.handle(Input::Action("swap-right".into()))
        .result
        .unwrap();
    let swapped = shared.take();
    assert!(
        swapped.iter().any(|did| did.ends_with("500x800")),
        "the swap did not use the native layout: {swapped:?}"
    );

    let read_again = app.handle(Input::Tick);
    read_again.result.unwrap();
    let notices: Vec<_> = read_again.feedback.iter().map(|told| &told.text).collect();
    assert!(notices.is_empty(), "{notices:?}");
    settle(&mut app);

    assert_eq!(layout_in_force(&app), Some("spiral"));
    let asked = shared.take();
    let squares = ["geometry:1:0,0,100x100", "geometry:2:0,0,100x100"];
    assert!(
        squares
            .iter()
            .all(|frame| asked.iter().any(|did| did == frame)),
        "the windows stay in the native layout: {asked:?}"
    );
}

/// Whether the Layouts page says that the script `spiral` loads, once the check of the scripts had
/// time to answer.
fn spiral_loads(app: &mut App) -> bool {
    let limit = Instant::now() + Duration::from_secs(2);
    loop {
        app.handle(Input::Tick).result.unwrap();
        let rows = preferences_model(app).layouts.custom_layouts;
        let spiral = rows.iter().find(|row| row.id == "spiral").unwrap();
        let loads = matches!(spiral.status, CustomLayoutStatus::Loads);
        if loads || Instant::now() > limit {
            return loads;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The tick that ends the lease follows the profiles before it reads the lease again, and a change
/// of profile checks the scripts.
#[test]
fn a_script_checked_before_the_lease_is_read_again_still_loads() {
    let rig = rig().activated();
    let dir = tempfile::tempdir().unwrap();
    let (mut app, shared) = session(dir.path(), &rig, EVENING);
    assert!(spiral_loads(&mut app));
    let morning = Arc::new(FakeWallClock::default());
    morning.set(Fact::Known(LocalTime {
        day: Weekday::Tue,
        minute: LocalMinute::from_hm(9, 0).unwrap(),
    }));
    app.install_context_profiles(Box::new(FakeContextProfiles::new(morning)));

    let unreachable = Script::Fail(IssuerError::Unreachable);
    end_the_lease(&mut app, &shared, &rig, unreachable);

    assert_eq!(profile(&app), None);
    assert_eq!(layout_in_force(&app), Some("spiral"));
    assert!(spiral_loads(&mut app));
}

#[test]
fn a_layout_of_a_monitor_asked_before_the_lease_is_read_again_loads() {
    let config = "\
per-workspace-layouts: false
layouts:
  - tall
tessera-output-layouts:
  B:
    custom-layout: second
    layout: tall
";
    let rig = rig().activated();
    let dir = tempfile::tempdir().unwrap();
    let (mut app, _shared) = session(dir.path(), &rig, config);
    std::fs::write(dir.path().join("layouts/second.js"), "function layout() {}").unwrap();
    app.handle(Input::Reload).result.unwrap();
    settle(&mut app);
    rig.issuer.then(Script::Fail(IssuerError::Unreachable));
    rig.clock.set(IAT + LIFETIME);
    let each_its_own = Command::SelectArrangement(ArrangementMode::IndependentPerOutput);
    app.handle(Input::Command(each_its_own)).result.unwrap();
    app.drain_feedback();

    let read_again = app.handle(Input::Tick);
    read_again.result.unwrap();
    let notices: Vec<_> = read_again.feedback.iter().map(|told| &told.text).collect();
    assert!(notices.is_empty(), "{notices:?}");
    settle(&mut app);

    let monitors = app.state().tiled_outputs().into_iter();
    let in_force: Vec<_> = monitors
        .map(|monitor| app.custom_layout_of(Some(monitor)))
        .map(|layout| layout.map(|layout| layout.key.clone()))
        .collect();
    assert!(
        in_force.contains(&Some("second".to_owned())),
        "the monitor B keeps the built-in layout: {in_force:?}"
    );
}
