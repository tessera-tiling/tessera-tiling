// SPDX-License-Identifier: GPL-3.0-or-later
//! Platform provider seams: the session facts select the compiled backend.

use tessera_app::AppError;
use tessera_app::platform::{SessionFacts, backend_registry_for};
use tessera_backend::BackendSlug;
use tessera_i18n::Localizer;

const XFWM4: BackendSlug = BackendSlug::new("xfwm4");
const GNOME_WAYLAND: BackendSlug = BackendSlug::new("gnome_wayland");
const KWIN_WAYLAND: BackendSlug = BackendSlug::new("kwin_wayland");

fn facts<'a>(
    desktop: Option<&'a str>,
    session_type: Option<&'a str>,
    display: Option<&'a str>,
) -> SessionFacts<'a> {
    SessionFacts::default()
        .with_desktop(desktop)
        .with_session_type(session_type)
        .with_display(display)
}

fn selected(facts: SessionFacts<'_>) -> Vec<BackendSlug> {
    match backend_registry_for(facts) {
        Ok(registry) => registry.ids(),
        Err(error) => panic!("expected a backend registry, got {error:?}"),
    }
}

fn unsupported(facts: SessionFacts<'_>) -> AppError {
    match backend_registry_for(facts) {
        Ok(registry) => panic!("expected unsupported, got {:?}", registry.ids()),
        Err(error) => error,
    }
}

#[test]
fn an_xfce_x11_session_selects_the_xfwm4_backend() {
    assert_eq!(
        selected(facts(Some("XFCE"), Some("x11"), Some(":0"))),
        [XFWM4]
    );
}

#[test]
fn xfce_listed_among_desktops_selects_the_xfwm4_backend() {
    assert_eq!(
        selected(facts(Some("ubuntu:xfce"), None, Some(":0"))),
        [XFWM4]
    );
}

#[test]
fn a_bare_x_display_without_session_facts_selects_the_xfwm4_backend() {
    // xvfb-run in CI and the tests: no desktop, no session type, only DISPLAY.
    assert_eq!(selected(facts(None, None, Some(":99"))), [XFWM4]);
    assert_eq!(selected(facts(None, Some("tty"), Some(":99"))), [XFWM4]);
}

/// A Plasma Wayland session is served by the KWin Wayland backend,
/// and a Wayland session of another desktop is still refused.
#[cfg(target_os = "linux")]
#[test]
fn a_kde_wayland_session_selects_the_kwin_backend() {
    assert_eq!(
        selected(facts(Some("KDE"), Some("wayland"), Some(":1"))),
        [KWIN_WAYLAND]
    );
}

/// A GNOME Wayland session selects the GNOME adapter, but with no extension connected the
/// probe is `Unavailable` and selection fails with `UnavailableBackend`; support is never
/// reported. The adapter reads `$XDG_DATA_HOME` once per process, so the test runs again as a
/// child with an empty one: an extension installed on this machine does not count.
#[cfg(target_os = "linux")]
#[test]
fn a_gnome_wayland_session_selects_the_gnome_adapter_but_never_reports_support() {
    use tessera_backend::{BackendError, UnavailableReason};
    use tessera_ui_test_support::test_support::test_env::{is_rerun, rerun_with_env};

    if !is_rerun() {
        let data = tempfile::tempdir().expect("tempdir");
        let test = "platform_backend_selection::a_gnome_wayland_session_selects_the_gnome_adapter_but_never_reports_support";
        let args = [test, "--exact", "--nocapture", "--test-threads=1"];
        let envs = [("XDG_DATA_HOME", data.path().as_os_str())];
        let status = rerun_with_env(&args, &envs, &[]);
        assert!(status.success(), "the child run failed: {status}");
        return;
    }
    for display in [None, Some(":0")] {
        let session = facts(Some("GNOME"), Some("wayland"), display);
        let registry = backend_registry_for(session).expect("GNOME/wayland is served");
        assert_eq!(registry.ids(), [GNOME_WAYLAND]);
        match registry.select(None) {
            Err(BackendError::UnavailableBackend { id, reason }) => {
                assert_eq!(id, GNOME_WAYLAND);
                assert_eq!(
                    reason,
                    UnavailableReason::IntegrationAbsent {
                        kind: tessera_backend::IntegrationKind::ShellExtension
                    }
                );
            }
            Err(other) => panic!("expected UnavailableBackend, got {other:?}"),
            Ok(_) => panic!("a GNOME session without the extension must not select"),
        }
        assert!(
            matches!(
                registry.select(Some(GNOME_WAYLAND)),
                Err(BackendError::UnavailableBackend { .. })
            ),
            "an explicit request is refused the same way"
        );
    }
    assert_eq!(
        selected(facts(Some("ubuntu:GNOME"), Some("wayland"), None)),
        [GNOME_WAYLAND]
    );
}

/// GNOME 51 and Plasma 6.8 ship no X11 session, so no
/// compiled backend serves GNOME or KDE on X11: the session is refused with the
/// unsupported-backend message of each shipped locale, naming what was detected.
#[test]
fn gnome_and_kde_on_x11_are_unsupported_in_every_locale() {
    for (desktop, session_type) in [
        ("GNOME", Some("x11")),
        ("ubuntu:GNOME", None),
        ("KDE", Some("x11")),
        ("plasma:KDE", None),
    ] {
        let error = unsupported(facts(Some(desktop), session_type, Some(":0")));
        assert_eq!(
            error.message_id(),
            tessera_app::message_ids::PLATFORM_UNSUPPORTED_BACKEND
        );
        let detail = facts(Some(desktop), session_type, Some(":0")).unsupported_detail();
        assert_eq!(error.detail(), Some(detail.as_str()));
        let rendered: Vec<String> = ["en", "pt-BR"]
            .into_iter()
            .map(|locale| {
                let localizer = Localizer::with_locale(locale);
                let message = localizer.text(error.message_id());
                assert_ne!(message, error.message_id().as_str(), "{locale} catalog");
                let text = error.render(&localizer);
                assert_eq!(text, format!("{message}: {detail}"));
                text
            })
            .collect();
        assert_ne!(rendered[0], rendered[1], "pt-BR must not fall back to en");
    }
}

#[test]
fn another_desktop_on_x11_is_unsupported() {
    let error = unsupported(facts(Some("LXDE"), Some("x11"), Some(":0")));
    assert_eq!(
        error.message_id(),
        tessera_app::message_ids::PLATFORM_UNSUPPORTED_BACKEND
    );
    let detail = facts(Some("LXDE"), Some("x11"), Some(":0")).unsupported_detail();
    assert_eq!(error.detail(), Some(detail.as_str()));
}

#[test]
fn the_registry_refuses_an_ambiguous_session() {
    // Conflicting / unsupported desktop names on X11
    let error = unsupported(facts(Some("Sway"), Some("x11"), Some(":0")));
    assert_eq!(
        error.message_id(),
        tessera_app::message_ids::PLATFORM_UNSUPPORTED_BACKEND
    );

    // Wayland sessions without desktop or with unsupported desktop are refused
    let error = unsupported(facts(Some("Sway"), Some("wayland"), None));
    assert_eq!(
        error.message_id(),
        tessera_app::message_ids::PLATFORM_UNSUPPORTED_BACKEND
    );
}

#[test]
fn xfce_on_wayland_is_unsupported() {
    let error = unsupported(facts(Some("XFCE"), Some("wayland"), Some(":0")));
    let detail = facts(Some("XFCE"), Some("wayland"), Some(":0")).unsupported_detail();
    assert_eq!(error.detail(), Some(detail.as_str()));
}

#[test]
fn no_x_display_is_unsupported() {
    let error = unsupported(facts(None, None, None));
    assert_eq!(
        error.message_id(),
        tessera_app::message_ids::PLATFORM_UNSUPPORTED_BACKEND
    );
    let detail = facts(None, None, None).unsupported_detail();
    assert_eq!(error.detail(), Some(detail.as_str()));
}

/// Windows serves every session of its own platform: no desktop or session type is consulted.
#[cfg(windows)]
#[test]
fn windows_session_selects_windows_backend() {
    assert_eq!(
        selected(SessionFacts::default()),
        [BackendSlug::new("windows")]
    );
}
