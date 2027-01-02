// SPDX-License-Identifier: Elastic-2.0
//! The licence: resolution per platform and file, and the activate and remove rules.

use rstest::rstest;
use serde_json::json;
use std::path::Path;
use tessera_app::wiring::{App, StartupEnv, SystemClock};
use tessera_app_test_support::{ISOLATED_FACTORY, assert_eq};
use tessera_backend::BackendRegistry;
use tessera_backend::operation::Clock;
use tessera_i18n::ids;
use tessera_pro::access::{Access, FeatureAccess, FreeReason, ProFeature, ProStatus};
use tessera_pro::i18n::ids as pro_ids;
use tessera_pro::license_file::LicenseFile;
use tessera_pro::seat::Seats;
use tessera_pro::{LicenseSource, activate, deactivate, remove, resolve};
use tessera_ui::Platform;

use crate::seat_fakes::{IAT, LIFETIME, Script, TEST_TRUST, VALID, granting, rig, seated};

fn licensed() -> ProStatus {
    ProStatus::Licensed {
        holder: Some("Vector Name".into()),
    }
}

/// The access a key gives with the seat of [`seated`].
fn pro(access: fn(ProStatus) -> FeatureAccess) -> FeatureAccess {
    access(licensed()).with_valid_until(IAT + LIFETIME)
}

fn read(path: &Path) -> LicenseFile {
    tessera_pro::license_file::read_license_file(path)
}

#[rstest]
#[case::linux_absent(
    Platform::Linux,
    LicenseFile::Absent,
    ProStatus::Free(FreeReason::Absent)
)]
#[case::macos_absent(
    Platform::MacOs,
    LicenseFile::Absent,
    ProStatus::Free(FreeReason::Absent)
)]
#[case::linux_unreadable(
    Platform::Linux,
    LicenseFile::Unreadable(std::io::ErrorKind::InvalidData),
    ProStatus::Free(FreeReason::Unreadable)
)]
#[case::macos_refused(
    Platform::MacOs,
    LicenseFile::Text("tessera.garbage".into()),
    ProStatus::Free(FreeReason::Refused(pro_ids::ERROR_LICENSE_MALFORMED.as_str().to_owned()))
)]
fn pro_is_offered_on_linux_and_macos(
    #[case] platform: Platform,
    #[case] file: LicenseFile,
    #[case] status: ProStatus,
) {
    assert_eq!(
        resolve(Some(platform), file, &TEST_TRUST, Some(&seated())),
        FeatureAccess::offered(status)
    );
}

#[rstest]
#[case::linux(Platform::Linux)]
#[case::macos(Platform::MacOs)]
fn a_key_with_a_lease_grants_pro_until_the_lease_ends(#[case] platform: Platform) {
    assert_eq!(
        resolve(
            Some(platform),
            LicenseFile::Text(VALID.into()),
            &TEST_TRUST,
            Some(&seated())
        ),
        pro(FeatureAccess::offered)
    );
}

#[rstest]
#[case::no_seats(None)]
#[case::no_lease(Some(rig().seats))]
fn a_key_without_a_lease_waits_for_activation(#[case] seats: Option<Seats>) {
    assert_eq!(
        resolve(
            Some(Platform::Linux),
            LicenseFile::Text(VALID.into()),
            &TEST_TRUST,
            seats.as_ref()
        ),
        FeatureAccess::offered(ProStatus::Free(FreeReason::Refused(
            pro_ids::ERROR_LEASE_PENDING.as_str().to_owned()
        )))
    );
}

#[test]
fn a_key_signed_by_an_untrusted_key_is_refused() {
    assert_eq!(
        resolve(
            Some(Platform::Linux),
            LicenseFile::Text(VALID.into()),
            &[],
            Some(&seated())
        ),
        FeatureAccess::offered(ProStatus::Free(FreeReason::Refused(
            pro_ids::ERROR_LICENSE_UNKNOWN_KEY_ID.as_str().to_owned()
        )))
    );
}

#[rstest]
#[case::absent(LicenseFile::Absent, Access::Locked)]
#[case::valid(LicenseFile::Text(VALID.into()), Access::Available)]
fn windows_gates_mcp_on_the_same_licence(#[case] file: LicenseFile, #[case] expected: Access) {
    let access = resolve(Some(Platform::Windows), file, &TEST_TRUST, Some(&seated()));
    for feature in [
        ProFeature::CustomLayouts,
        ProFeature::LayoutPresets,
        ProFeature::ConfigSync,
        ProFeature::ContextProfiles,
        ProFeature::WindowSessions,
    ] {
        assert_eq!(access.access(feature), expected, "{feature:?}");
    }
    assert_eq!(access.access(ProFeature::Mcp), expected);
}

#[rstest]
#[case::absent(LicenseFile::Absent)]
#[case::valid(LicenseFile::Text(VALID.into()))]
fn an_unknown_platform_fails_closed(#[case] file: LicenseFile) {
    let access = resolve(None, file, &TEST_TRUST, Some(&seated()));
    assert_eq!(access, FeatureAccess::unknown_platform());
    assert_eq!(
        access.access(ProFeature::LayoutPresets),
        Access::Unsupported
    );
}

#[test]
fn activation_writes_a_key_that_verifies() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    let seats = granting();
    activate(&path, &format!("  {VALID}\n"), &TEST_TRUST, Some(&seats)).unwrap();
    assert_eq!(read(&path), LicenseFile::Text(VALID.into()));
    assert_eq!(seats.lease("lic-test"), Ok(Some(IAT + LIFETIME)));
}

#[test]
fn activation_refused_by_the_issuer_writes_no_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    let rig = rig();
    rig.issuer
        .then(Script::Answer(json!({ "outcome": "invalid_key" })));
    let error = activate(&path, VALID, &TEST_TRUST, Some(&rig.seats)).unwrap_err();
    assert_eq!(error.message_id(), pro_ids::ERROR_SEAT_INVALID_KEY);
    assert_eq!(read(&path), LicenseFile::Absent);
}

#[test]
fn deactivation_releases_the_seat_and_keeps_the_key() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, VALID).unwrap();
    let rig = rig().activated();
    rig.issuer.then(Script::Answer(json!({ "outcome": "ok" })));
    deactivate(&path, &TEST_TRUST, Some(&rig.seats)).unwrap();
    assert_eq!(rig.issuer.routes(), ["activate", "deactivate"]);
    assert_eq!(read(&path), LicenseFile::Text(VALID.into()));
    assert_eq!(
        resolve(
            Some(Platform::Linux),
            read(&path),
            &TEST_TRUST,
            Some(&rig.seats)
        ),
        FeatureAccess::offered(ProStatus::Free(FreeReason::Refused(
            pro_ids::ERROR_LEASE_PENDING.as_str().to_owned()
        )))
    );
}

#[test]
fn activation_refuses_a_key_that_does_not_verify_and_keeps_the_current_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, VALID).unwrap();
    let rig = rig();
    let error = activate(&path, "tessera.garbage", &TEST_TRUST, Some(&rig.seats)).unwrap_err();
    assert_eq!(rig.issuer.routes(), Vec::<String>::new());
    assert_eq!(error.message_id(), pro_ids::ERROR_LICENSE_MALFORMED);
    assert_eq!(read(&path), LicenseFile::Text(VALID.into()));
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[rstest]
#[case::refused(b"not a key".as_slice())]
#[case::unreadable(&[0xff, 0xfe, 0xfd])]
fn activation_moves_a_bad_current_file_aside(#[case] current: &[u8]) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, current).unwrap();
    activate(&path, VALID, &TEST_TRUST, Some(&granting())).unwrap();
    assert_eq!(read(&path), LicenseFile::Text(VALID.into()));
    let backups: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|entry| entry != &path)
        .collect();
    assert_eq!(backups.len(), 1);
    assert_eq!(std::fs::read(&backups[0]).unwrap(), current);
}

#[test]
fn removal_deletes_a_key_that_verifies() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, VALID).unwrap();
    remove(&path, &TEST_TRUST).unwrap();
    assert_eq!(read(&path), LicenseFile::Absent);
    remove(&path, &TEST_TRUST).unwrap();
}

#[rstest]
#[case::refused(b"not a key".as_slice())]
#[case::unreadable(&[0xff, 0xfe, 0xfd])]
fn removal_refuses_a_file_that_does_not_verify_and_keeps_it(#[case] current: &[u8]) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, current).unwrap();
    let error = remove(&path, &TEST_TRUST).unwrap_err();
    assert_eq!(error.message_id(), pro_ids::ERROR_LICENSE_FILE_UNREADABLE);
    assert_eq!(std::fs::read(&path).unwrap(), current);
}

pub(crate) fn session(dir: &Path, license: LicenseSource) -> App {
    session_at(dir, license, Box::new(SystemClock))
}

fn session_at(dir: &Path, license: LicenseSource, clock: Box<dyn Clock>) -> App {
    tessera_pro::i18n::register();
    let config = dir.join("tessera.yml");
    std::fs::write(&config, "layouts:\n  - tall\n").unwrap();
    let registry = BackendRegistry::new().register(&ISOLATED_FACTORY);
    App::load_with_registry_and_env(
        config,
        "en",
        &registry,
        clock,
        StartupEnv {
            extensions: tessera_app::Extensions::none()
                .with_license(tessera_pro::ProLicense::new(license)),
            ..StartupEnv::hermetic()
        },
    )
    .expect("session loads")
    .0
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_hermetic_session_runs_free() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").unwrap();
    let registry = BackendRegistry::new().register(&ISOLATED_FACTORY);
    let (app, _) = App::load_with_registry(path, "en", &registry).unwrap();
    assert_eq!(
        app.feature_gate(tessera_app::Feature::CUSTOM_LAYOUTS),
        tessera_app::FeatureGate::Locked
    );
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn the_session_resolves_at_startup_and_after_activation_and_removal() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    std::fs::write(&path, VALID).unwrap();
    let mut app = session(
        dir.path(),
        LicenseSource {
            path: Some(path.clone()),
            trusted: &TEST_TRUST,
            seats: Some(seated()),
        },
    );
    assert_eq!(&granted(&app), &pro(FeatureAccess::offered));
    app.remove_license().unwrap();
    assert_eq!(
        &granted(&app),
        &FeatureAccess::offered(ProStatus::Free(FreeReason::Absent))
    );
    app.activate_license(VALID).unwrap();
    for _ in 0..1_000_000 {
        app.handle(tessera_app::wiring::Input::Tick).result.unwrap();
        if granted(&app).request().is_none() {
            break;
        }
        std::thread::yield_now();
    }
    assert_eq!(&granted(&app), &pro(FeatureAccess::offered));
    assert!(
        path.is_file(),
        "the key is stored where the session reads it"
    );
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_file_placed_by_hand_counts_after_a_licence_reload() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    let mut app = session(
        dir.path(),
        LicenseSource {
            path: Some(path.clone()),
            trusted: &TEST_TRUST,
            seats: Some(seated()),
        },
    );
    std::fs::write(&path, VALID).unwrap();
    assert_eq!(
        &granted(&app),
        &FeatureAccess::offered(ProStatus::Free(FreeReason::Absent))
    );
    app.reload_license();
    assert_eq!(&granted(&app), &pro(FeatureAccess::offered));
}

#[test]
fn activation_without_a_licence_path_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = session(
        dir.path(),
        LicenseSource {
            path: None,
            trusted: &TEST_TRUST,
            seats: None,
        },
    );
    let before = granted(&app);
    let error = app.activate_license(VALID).unwrap_err();
    assert_eq!(error.message_id(), ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE);
    assert_eq!(&granted(&app), &before);
}

#[test]
fn the_licence_report_names_status_features_and_path_but_never_the_holder() {
    use tessera_pro::license_report;
    let path = Path::new("/state/tessera/license.key");
    let report = license_report(&pro(FeatureAccess::offered), Some(path));
    assert_eq!(
        report,
        json!({
            "status": "licensed",
            "features": {
                "custom_layouts": "available",
                "mcp": "available",
                "layout_presets": "available",
                "context_profiles": "available",
            "config_sync": "available",
            "window_sessions": "available",
            },
            "path": "/state/tessera/license.key",
            "lease_expires": IAT + LIFETIME,
        })
    );
    assert!(!report.to_string().contains("Vector Name"));

    let refused = ProStatus::Free(FreeReason::Refused(
        pro_ids::ERROR_LICENSE_MALFORMED.as_str().to_owned(),
    ));
    assert_eq!(
        license_report(&FeatureAccess::offered(refused), None),
        json!({
            "status": "free",
            "reason": "error-license-malformed",
            "features": {
                "custom_layouts": "locked",
                "mcp": "locked",
                "layout_presets": "locked",
                "context_profiles": "locked",
            "config_sync": "locked",
            "window_sessions": "locked",
            },
            "path": null,
        })
    );
    assert_eq!(
        license_report(
            &FeatureAccess::offered(ProStatus::Free(FreeReason::Absent)),
            None
        )["features"],
        json!({
            "custom_layouts": "locked",
            "mcp": "locked",
            "layout_presets": "locked",
            "context_profiles": "locked",
            "config_sync": "locked",
            "window_sessions": "locked",
        })
    );
    assert_eq!(
        license_report(&FeatureAccess::unknown_platform(), None)["reason"],
        "not_read"
    );
}

/// The control request `ReloadAccess` re-reads the file and answers what the daemon now uses.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_licence_reload_request_rereads_the_file_and_reports_it() {
    use tessera_app::control::ControlJob;
    use tessera_app::control::PendingOps;
    use tessera_control::{Request, Response};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("license.key");
    let mut app = session(
        dir.path(),
        LicenseSource {
            path: Some(path.clone()),
            trusted: &TEST_TRUST,
            seats: Some(seated()),
        },
    );
    std::fs::write(&path, VALID).unwrap();
    let (reply, mut answer) = tokio::sync::oneshot::channel();
    PendingOps::default().submit(
        &mut app,
        &|_| false,
        ControlJob {
            number: None,
            request: Request::Local(tessera_control::LocalRequest::ReloadAccess),
            deadline: std::time::Duration::from_secs(5),
            reply,
        },
        std::time::Instant::now(),
    );
    let Ok(Response::Json(value)) = answer.try_recv() else {
        panic!("the reload answers at once");
    };
    assert_eq!(value["ok"], true, "{value}");
    assert_eq!(
        value["license"],
        tessera_pro::license_report(&granted(&app), Some(&path))
    );
    assert_eq!(&granted(&app), &pro(FeatureAccess::offered));
}

/// A failed control request carries the catalog id beside its text, so the
/// CLI can pick the exit status.
#[test]
fn a_failed_action_request_carries_its_error_id() {
    use tessera_app::control::ControlJob;
    use tessera_app::control::PendingOps;
    use tessera_control::{Request, Response};

    let dir = tempfile::tempdir().unwrap();
    let mut app = session(
        dir.path(),
        LicenseSource {
            path: None,
            trusted: &TEST_TRUST,
            seats: None,
        },
    );
    let (reply, mut answer) = tokio::sync::oneshot::channel();
    PendingOps::default().submit(
        &mut app,
        &|_| false,
        ControlJob {
            number: None,
            request: Request::Local(tessera_control::LocalRequest::RunAction(
                "no-such-action".into(),
            )),
            deadline: std::time::Duration::from_secs(5),
            reply,
        },
        std::time::Instant::now(),
    );
    let Ok(Response::Json(value)) = answer.try_recv() else {
        panic!("the action answers at once");
    };
    assert_eq!(value["ok"], false, "{value}");
    let id = value["error_id"].as_str().expect("an error id");
    assert!(id.starts_with("error-"), "{value}");
    assert!(
        value["error"]
            .as_str()
            .is_some_and(|text| text.starts_with(id)),
        "the text is the id and its data: {value}"
    );
}

/// The daemon's renewal of the held seat.
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod renewal {
    use super::*;
    use crate::seat_fakes::Rig;
    use std::sync::atomic::Ordering;
    use std::time::Duration;
    use tessera_app::wiring::Input;
    use tessera_app_test_support::assert_eq;
    use tessera_backend_test_support::FakeClock;
    use tessera_pro::access::SeatRequest;
    use tessera_pro::seat::{IssuerError, REFRESH_AFTER};

    /// A session on a manual clock whose key holds the seat of `rig`.
    fn renewing(dir: &Path, rig: &Rig, clock: &FakeClock) -> App {
        let path = dir.join("license.key");
        std::fs::write(&path, VALID).unwrap();
        let mut app = session_at(
            dir,
            LicenseSource {
                path: Some(path),
                trusted: &TEST_TRUST,
                seats: Some(rig.seats.clone()),
            },
            Box::new(clock.clone()),
        );
        app.handle(Input::Tick).result.unwrap();
        app
    }

    /// Polls `app` until `done`; the renewal runs on its own thread.
    fn ticked_until(app: &mut App, done: impl Fn(&App) -> bool) {
        for _ in 0..1_000_000 {
            app.handle(Input::Tick).result.unwrap();
            if done(app) {
                return;
            }
            std::thread::yield_now();
        }
        panic!("the renewal never finished");
    }

    const RETRY: Duration = Duration::from_secs(15 * 60);

    #[test]
    fn a_locked_store_is_retried_with_a_doubling_pause() {
        let dir = tempfile::tempdir().unwrap();
        let rig = rig().activated();
        let clock = FakeClock::new();
        *rig.store.failure.lock().unwrap() = Some(tessera_pro::seat::SeatStoreError::Locked);
        let mut app = renewing(dir.path(), &rig, &clock);
        let mut reads = rig.store.reads.load(Ordering::SeqCst);
        for pause in [RETRY, RETRY * 2, RETRY * 4] {
            clock.advance(pause - Duration::from_secs(1));
            app.handle(Input::Tick).result.unwrap();
            assert_eq!(rig.store.reads.load(Ordering::SeqCst), reads);
            clock.advance(Duration::from_secs(1));
            app.handle(Input::Tick).result.unwrap();
            reads += 1;
            assert_eq!(rig.store.reads.load(Ordering::SeqCst), reads);
        }
    }

    #[rstest]
    #[case::locked(tessera_pro::seat::SeatStoreError::Locked, "error-seat-store-locked")]
    #[case::waiting(tessera_pro::seat::SeatStoreError::Waiting, "error-seat-store-waiting")]
    #[case::denied(tessera_pro::seat::SeatStoreError::Denied, "error-seat-store-denied")]
    fn an_unreadable_store_at_startup_is_read_again(
        #[case] failure: tessera_pro::seat::SeatStoreError,
        #[case] reason: &str,
    ) {
        tessera_pro::i18n::register();
        let dir = tempfile::tempdir().unwrap();
        let rig = rig().activated();
        let clock = FakeClock::new();
        let original = rig.store.bytes.lock().unwrap().clone();
        *rig.store.failure.lock().unwrap() = Some(failure);
        let mut app = renewing(dir.path(), &rig, &clock);
        assert_eq!(app.license_report().unwrap()["reason"], reason);
        *rig.store.failure.lock().unwrap() = None;
        clock.advance(RETRY);
        app.handle(Input::Tick).result.unwrap();
        assert_eq!(granted(&app).valid_until(), Some(IAT + LIFETIME));
        assert_eq!(*rig.store.bytes.lock().unwrap(), original);
        assert_eq!(rig.issuer.routes(), ["activate"]);
    }

    #[test]
    fn a_completed_prompt_restores_pro_without_the_retry_delay() {
        tessera_pro::i18n::register();
        let dir = tempfile::tempdir().unwrap();
        let rig = rig().activated();
        let clock = FakeClock::new();
        *rig.store.failure.lock().unwrap() = Some(tessera_pro::seat::SeatStoreError::Waiting);
        let mut app = renewing(dir.path(), &rig, &clock);
        *rig.store.failure.lock().unwrap() = None;
        app.handle(Input::Tick).result.unwrap();
        assert_eq!(granted(&app).valid_until(), Some(IAT + LIFETIME));
    }

    #[test]
    fn unlocking_the_store_resumes_the_held_lease() {
        tessera_pro::i18n::register();
        let dir = tempfile::tempdir().unwrap();
        let rig = rig().activated();
        let clock = FakeClock::new();
        let mut app = renewing(dir.path(), &rig, &clock);
        let original = rig.store.bytes.lock().unwrap().clone();
        *rig.store.failure.lock().unwrap() = Some(tessera_pro::seat::SeatStoreError::Locked);
        app.reload_license();
        assert_eq!(granted(&app).valid_until(), Some(IAT + LIFETIME));
        app.handle(Input::Tick).result.unwrap();
        assert_eq!(*rig.store.bytes.lock().unwrap(), original);
        assert_eq!(rig.issuer.routes(), ["activate"]);
        *rig.store.failure.lock().unwrap() = None;
        rig.clock.set(IAT + REFRESH_AFTER);
        rig.issuer.then(Script::Grant);
        clock.advance(RETRY);
        ticked_until(&mut app, |app| {
            granted(app).valid_until() == Some(IAT + REFRESH_AFTER + LIFETIME)
        });
        assert_eq!(rig.issuer.routes(), ["activate", "refresh"]);
    }

    #[test]
    fn the_daemon_renews_the_seat_a_week_after_issue() {
        let dir = tempfile::tempdir().unwrap();
        let rig = rig().activated();
        let clock = FakeClock::new();
        let mut app = renewing(dir.path(), &rig, &clock);
        assert_eq!(rig.issuer.routes(), ["activate"]);
        rig.clock.set(IAT + REFRESH_AFTER);
        rig.issuer.then(Script::Grant);
        ticked_until(&mut app, |app| {
            granted(app).valid_until() == Some(IAT + REFRESH_AFTER + LIFETIME)
        });
        assert_eq!(rig.issuer.routes(), ["activate", "refresh"]);
    }

    #[test]
    fn a_failed_renewal_keeps_pro_and_retries_after_a_doubling_pause() {
        let dir = tempfile::tempdir().unwrap();
        let rig = rig().activated();
        let clock = FakeClock::new();
        let mut app = renewing(dir.path(), &rig, &clock);
        rig.clock.set(IAT + REFRESH_AFTER);
        for pause in [RETRY, RETRY * 2] {
            rig.issuer.then(Script::Fail(IssuerError::Unreachable));
            ticked_until(&mut app, |app| {
                app.next_deadline() == Some(clock.now() + pause)
            });
            clock.advance(pause);
        }
        assert_eq!(rig.issuer.routes(), ["activate", "refresh", "refresh"]);
        assert_eq!(granted(&app).valid_until(), Some(IAT + LIFETIME));
    }

    #[test]
    fn pro_outlives_the_lease_while_renewal_fails_and_the_next_renewal_extends_it() {
        let dir = tempfile::tempdir().unwrap();
        let rig = rig().activated();
        let clock = FakeClock::new();
        let mut app = renewing(dir.path(), &rig, &clock);
        rig.clock.set(IAT + LIFETIME);
        rig.issuer.then(Script::Fail(IssuerError::Unreachable));
        ticked_until(&mut app, |app| {
            app.next_deadline() == Some(clock.now() + RETRY)
        });
        assert_eq!(granted(&app).valid_until(), None);
        assert_eq!(
            granted(&app).access(ProFeature::CustomLayouts),
            Access::Available
        );
        clock.advance(RETRY);
        rig.issuer.then(Script::Grant);
        ticked_until(&mut app, |app| {
            granted(app).valid_until() == Some(IAT + LIFETIME + LIFETIME)
        });
    }

    /// A session without a key whose issuer answers `step` when the test sends the signal.
    fn asking(dir: &Path, rig: &Rig, step: Script) -> (App, std::sync::mpsc::Sender<()>) {
        let (answer, signal) = std::sync::mpsc::channel();
        rig.issuer.then(Script::Late(signal, Box::new(step)));
        let app = session(
            dir,
            LicenseSource {
                path: Some(dir.join("license.key")),
                trusted: &TEST_TRUST,
                seats: Some(rig.seats.clone()),
            },
        );
        (app, answer)
    }

    #[test]
    fn the_session_runs_on_while_an_activation_waits_for_the_issuer() {
        let dir = tempfile::tempdir().unwrap();
        let (mut app, answer) = asking(dir.path(), &rig(), Script::Grant);
        app.activate_license(VALID).unwrap();
        assert!(
            !dir.path().join("license.key").exists(),
            "the session waited for the answer of the issuer"
        );
        app.handle(Input::Tick).result.unwrap();
        assert_eq!(granted(&app).request(), Some(&SeatRequest::Waiting));
        app.take_preferences_changes();
        answer.send(()).unwrap();
        ticked_until(&mut app, |app| {
            granted(app).valid_until() == Some(IAT + LIFETIME)
        });
        assert_eq!(granted(&app).request(), None);
        assert!(dir.path().join("license.key").exists());
        assert!(
            !app.take_preferences_changes().is_empty(),
            "an open window hears the answer"
        );
    }

    #[test]
    fn the_session_runs_on_while_an_activation_waits_for_the_unlock_prompt() {
        let dir = tempfile::tempdir().unwrap();
        let rig = rig();
        let (mut app, answer) = asking(dir.path(), &rig, Script::Grant);
        answer.send(()).unwrap();
        rig.store.waiting.store(u64::MAX, Ordering::SeqCst);
        app.activate_license(VALID).unwrap();
        app.handle(Input::Tick).result.unwrap();
        assert_eq!(granted(&app).request(), Some(&SeatRequest::Waiting));
        rig.store.waiting.store(0, Ordering::SeqCst);
        ticked_until(&mut app, |app| {
            granted(app).valid_until() == Some(IAT + LIFETIME)
        });
    }

    #[test]
    fn a_closed_window_ends_the_wait_for_the_unlock_prompt() {
        use tessera_ui::preferences::PreferencesChange;
        let dir = tempfile::tempdir().unwrap();
        let rig = rig();
        let (mut app, _answer) = asking(dir.path(), &rig, Script::Grant);
        rig.store.waiting.store(u64::MAX, Ordering::SeqCst);
        app.activate_license(VALID).unwrap();
        let stop = Input::Preferences(PreferencesChange::StopLicenseWait);
        app.handle(stop).result.unwrap();
        ticked_until(&mut app, |app| {
            granted(app).request() != Some(&SeatRequest::Waiting)
        });
        assert_eq!(rig.issuer.routes(), [""; 0]);
        assert!(!dir.path().join("license.key").exists());
    }

    #[test]
    fn a_late_refusal_tells_why_and_leaves_the_access_as_it_was() {
        tessera_pro::i18n::register();
        let dir = tempfile::tempdir().unwrap();
        let limit = json!({ "outcome": "seat_limit_reached", "retry_at": IAT + 3_600 });
        let (mut app, answer) = asking(dir.path(), &rig(), Script::Answer(limit));
        let before = granted(&app);
        app.activate_license(VALID).unwrap();
        app.take_preferences_changes();
        answer.send(()).unwrap();
        ticked_until(&mut app, |app| {
            granted(app).request() != Some(&SeatRequest::Waiting)
        });
        let after = granted(&app);
        let Some(SeatRequest::Refused(reason)) = after.request() else {
            panic!("the refusal reaches the access: {after:?}");
        };
        assert!(reason.contains("2027-01-03 19:13 UTC"), "{reason}");
        assert_eq!(after.status(), before.status());
        assert!(!dir.path().join("license.key").exists());
        assert!(
            !app.take_preferences_changes().is_empty(),
            "an open window hears the refusal"
        );
        app.reload_license();
        assert_eq!(granted(&app), before);
    }

    /// `tessera license remove` runs in its own process and does not wait for the issuer.
    #[test]
    fn a_license_removed_during_an_activation_stays_removed() {
        tessera_pro::i18n::register();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("license.key");
        std::fs::write(&path, VALID).unwrap();
        let (mut app, answer) = asking(dir.path(), &rig(), Script::Grant);
        app.activate_license(VALID).unwrap();
        remove(&path, &TEST_TRUST).unwrap();
        answer.send(()).unwrap();
        ticked_until(&mut app, |app| {
            granted(app).request() != Some(&SeatRequest::Waiting)
        });
        assert_eq!(read(&path), LicenseFile::Absent);
        let access = granted(&app);
        assert_eq!(access.status(), &ProStatus::Free(FreeReason::Absent));
        let Some(SeatRequest::Refused(reason)) = access.request() else {
            panic!("the page learns why the key was not stored: {access:?}");
        };
        assert!(reason.contains("removed"), "{reason}");
    }

    #[test]
    fn a_release_asked_for_during_a_renewal_runs_after_it() {
        let dir = tempfile::tempdir().unwrap();
        let rig = rig().activated();
        let mut app = renewing(dir.path(), &rig, &FakeClock::new());
        let (answer, signal) = std::sync::mpsc::channel();
        rig.issuer
            .then(Script::Late(signal, Box::new(Script::Grant)));
        rig.issuer.then(Script::Answer(json!({ "outcome": "ok" })));
        rig.clock.set(IAT + REFRESH_AFTER);
        app.handle(Input::Tick).result.unwrap();
        app.deactivate_seat().unwrap();
        answer.send(()).unwrap();
        ticked_until(&mut app, |app| granted(app).request().is_none());
        assert_eq!(rig.issuer.routes(), ["activate", "refresh", "deactivate"]);
        assert_eq!(rig.issuer.last()["secret"], "secret-2");
        assert_eq!(
            granted(&app).access(ProFeature::CustomLayouts),
            Access::Locked
        );
    }

    #[test]
    fn a_corrected_clock_renews_at_once_and_gets_pro_back() {
        let dir = tempfile::tempdir().unwrap();
        let rig = rig().activated();
        rig.clock.set(IAT + 2 * REFRESH_AFTER);
        rig.seats.advance_floor().unwrap();
        rig.clock.set(IAT + 3_600);
        rig.issuer.then(Script::Grant);
        let mut app = renewing(dir.path(), &rig, &FakeClock::new());
        ticked_until(&mut app, |app| {
            granted(app).valid_until() == Some(IAT + 3_600 + LIFETIME)
        });
        assert_eq!(rig.issuer.routes(), ["activate", "refresh"]);
    }

    /// The issuer grants at the true time, but the system clock is still wrong: the next
    /// request waits for the pause.
    #[rstest]
    #[case::behind(IAT - 86_400)]
    #[case::ahead(IAT + 2 * REFRESH_AFTER)]
    fn a_granted_renewal_under_a_wrong_clock_does_not_ask_again_at_once(#[case] wall: u64) {
        let dir = tempfile::tempdir().unwrap();
        let rig = rig().activated();
        rig.clock.set(wall);
        rig.issuer.then(Script::GrantAt(IAT));
        let clock = FakeClock::new();
        let mut app = renewing(dir.path(), &rig, &clock);
        ticked_until(&mut app, |app| {
            app.next_deadline() == Some(clock.now() + RETRY)
        });
        assert_eq!(rig.issuer.routes(), ["activate", "refresh"]);
    }
}

/// The access the session's licence state holds.
pub(crate) fn granted(app: &App) -> FeatureAccess {
    FeatureAccess::read(app.license_access())
}
