// SPDX-License-Identifier: GPL-3.0-or-later
//! The list of open windows the preferences window offers as rule targets.
//!
//! It comes from the same inspection facet as `tessera debug windows`, so a
//! backend that cannot inspect says so instead of offering an empty list that
//! reads like an empty desktop, and the titles follow the facet's redaction.

#[allow(unused_imports)]
use crate::commands_and_focus::common;

use std::sync::{Arc, Mutex};

use tessera_app::wiring::{App, open_windows_model, preferences_model};
use tessera_backend::{
    AppDebugInfo, BackendError, BackendFactory, BackendOperation, BackendRegistry,
    EnvironmentDebugInfo, InspectionFacet, Probe, SessionDriver, WindowDebugInfo,
};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_core::geometry::Rect;
use tessera_core::rules::WindowRuleSet;
use tessera_core::text::WINDOW_LABEL_MAX_CHARS;
use tessera_ui::preferences::{OpenWindowRow, OpenWindows};

/// What the scripted inspection was asked, and what it answers.
#[derive(Default)]
struct Script {
    windows: Mutex<Vec<WindowDebugInfo>>,
    failure: Mutex<Option<String>>,
    calls: Mutex<Vec<Call>>,
}

/// One `InspectionFacet::windows` call, as the session made it.
#[derive(Clone, Debug, PartialEq)]
struct Call {
    request: InspectionRequest,
    rules: WindowRuleSet,
}

fn debug_window(id: u64, title: &str, class: &str, instance: &str) -> WindowDebugInfo {
    WindowDebugInfo {
        id,
        title: title.to_owned(),
        app_name: if class.is_empty() { instance } else { class }.to_owned(),
        application_instance: instance.to_owned(),
        frame: Rect::new(0, 0, 800, 600).unwrap(),
        frame_extents: None,
        is_managed: true,
        unmanaged_reason: None,
        placement: tessera_core::rules::WindowPlacementClass::Tiled,
        fullscreen: tessera_core::observed::Observed::Unknown(
            tessera_core::observed::Unobserved::Unread,
        ),
        pid: None,
    }
}

/// The inspection facet the test scripts over the common fake driver.
struct Inspecting {
    script: Arc<Script>,
}

impl InspectionFacet for Inspecting {
    fn windows(
        &self,
        request: InspectionRequest,
        rules: &WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError> {
        self.script.calls.lock().unwrap().push(Call {
            request,
            rules: rules.clone(),
        });
        if let Some(detail) = self.script.failure.lock().unwrap().clone() {
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowInspect,
                detail,
            ));
        }
        // Like the real adapter, redaction happens inside the facet.
        let mut windows = self.script.windows.lock().unwrap().clone();
        for window in &mut windows {
            window.apply_redaction(request.titles.is_redacted());
        }
        Ok(windows)
    }

    fn apps(
        &self,
        _scope: InspectionScope,
        _rules: &WindowRuleSet,
    ) -> Result<Vec<AppDebugInfo>, BackendError> {
        Ok(Vec::new())
    }

    fn environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        Err(BackendError::malformed("environment", "not scripted"))
    }
}

struct InspectingFactory {
    shared: Arc<common::Shared>,
    script: Arc<Script>,
}

impl BackendFactory for InspectingFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }

    fn probe(&self) -> Probe {
        Probe::available(common::FULL_X11_OPERATIONS.with(BackendOperation::WindowInspect))
    }
    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(
            common::Decorated::new(common::Factory(Arc::clone(&self.shared)).open(probe)?)
                .with_inspection(Arc::new(Inspecting {
                    script: Arc::clone(&self.script),
                })),
        ))
    }
}

/// A session over a backend that inspects, with the scripted windows.
fn inspecting_session(windows: Vec<WindowDebugInfo>) -> (App, Arc<Script>, tempfile::TempDir) {
    inspecting_session_in("en", windows)
}

/// [`inspecting_session`] speaking `locale`.
fn inspecting_session_in(
    locale: &str,
    windows: Vec<WindowDebugInfo>,
) -> (App, Arc<Script>, tempfile::TempDir) {
    let script = Arc::new(Script {
        windows: Mutex::new(windows),
        ..Script::default()
    });
    // Registries hold `'static` factories; leaking one tiny fake per test is
    // the documented shape of the compiled-in registry.
    let factory: &'static InspectingFactory = Box::leak(Box::new(InspectingFactory {
        shared: Arc::new(common::Shared::default()),
        script: Arc::clone(&script),
    }));
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("tessera.yml");
    std::fs::write(&config, common::CONFIG).unwrap();
    let registry = BackendRegistry::new().register(factory);
    let (session, _) = App::load_with_registry(config, locale, &registry).unwrap();
    (session, script, dir)
}

fn row(app: &str, instance: &str, title: Option<&str>) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: instance.to_owned(),
        title: title.map(str::to_owned),
        placement: None,
        workspace: None,
    }
}

/// [`row`] for a window the session also tracks, on area `workspace`, with the
/// 500x800 client size the common fake measures for windows 1 and 2.
fn on_area(row: OpenWindowRow, workspace: u32) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: Some((500, 800)),
        workspace: Some(workspace),
        ..row
    }
}

/// `row` as the session observes it: window `window` of the common fake
/// sits on workspace 0 of output 0, tiled, and window 1 (the first tiled) holds the main pane
/// of the default layout. A window the fake does not hold has none.
fn seen(mut row: OpenWindowRow, window: u64) -> OpenWindowRow {
    row.placement = Some(tessera_ui::preferences::WindowPlacement {
        output: Some(0),
        main_pane: window == 1,
        ..tessera_ui::preferences::WindowPlacement::new(
            tessera_core::layout::WindowId::new(window),
            0,
        )
    });
    row
}

fn two_windows() -> Vec<WindowDebugInfo> {
    vec![
        debug_window(1, "Inbox - Mail", "Thunderbird", "Mail"),
        debug_window(2, "notes.txt", "Mousepad", "mousepad"),
    ]
}

/// The fake backend over `shared` that also inspects its windows 1 and 2.
pub(super) fn inspecting_two_windows(shared: Arc<common::Shared>) -> &'static dyn BackendFactory {
    // Leaked for the same reason as in `inspecting_session_in`.
    Box::leak(Box::new(InspectingFactory {
        shared,
        script: Arc::new(Script {
            windows: Mutex::new(two_windows()),
            ..Script::default()
        }),
    }))
}

#[test]
fn the_open_window_list_comes_from_the_inspection_facet() {
    let mut windows = two_windows();
    // A window with no `WM_CLASS` at all has nothing a rule could name.
    windows.push(debug_window(3, "Mystery", "", ""));
    // A window with an empty title has nothing to match on.
    windows.push(debug_window(4, "", "Calc", "calc"));
    let (session, script, _dir) = inspecting_session(windows);

    let open_windows = open_windows_model(&session, false);

    // Windows 1 and 2 are also in the session's state, on the first area; the
    // card names that area. Window 4 is unknown to the state, so it has none.
    assert_eq!(
        open_windows,
        OpenWindows::Listed(vec![
            on_area(seen(row("Thunderbird", "Mail", Some("Inbox - Mail")), 1), 0),
            on_area(seen(row("Mousepad", "mousepad", Some("notes.txt")), 2), 0),
            row("Calc", "calc", None),
        ]),
        "the rows keep the inspection order, one per window that names an application"
    );
    // The facet is asked the way `debug windows` asks by default, with the
    // user's own rules, and titles are not redacted unless the user chose so.
    let calls = script.calls.lock().unwrap().clone();
    assert_eq!(
        calls,
        vec![Call {
            request: InspectionRequest {
                scope: InspectionScope::ManagedOnly,
                titles: TitleVisibility::Visible,
            },
            rules: session.config().rule_set(),
        }]
    );
}

/// The preferences snapshot is built at startup, on every opening, on a
/// language switch and on a Debug refresh, and the daemon keeps the first
/// one for its whole life. The open windows are read only when a picker
/// opens, so no window title is kept in it.
#[test]
fn the_preferences_model_does_not_read_the_open_windows() {
    let (session, script, _dir) = inspecting_session(two_windows());

    let _model = preferences_model(&session);

    assert!(
        script.calls.lock().unwrap().is_empty(),
        "building the preferences snapshot asks the inspection facet nothing"
    );
}

/// A title is cut to its first [`WINDOW_LABEL_MAX_CHARS`] characters. The prefix is still a valid
/// pattern, because title rules are unanchored, and the list never hands GTK
/// a label long enough to break it.
#[test]
fn a_long_title_is_capped_in_the_open_window_list() {
    let long = "é".repeat(300);
    let (session, _script, _dir) =
        inspecting_session(vec![debug_window(1, &long, "Editor", "editor")]);

    let OpenWindows::Listed(rows) = open_windows_model(&session, false) else {
        panic!("the scripted desktop is listed");
    };
    let title = rows[0].title.clone().expect("the title is kept");

    assert_eq!(
        title.chars().count(),
        WINDOW_LABEL_MAX_CHARS,
        "the title is capped in characters"
    );
    assert!(
        long.starts_with(&title),
        "the cap keeps the start of the title"
    );
}

#[test]
fn the_open_window_list_follows_title_redaction() {
    let (session, script, _dir) = inspecting_session(two_windows());

    let redacted = open_windows_model(&session, true);

    assert_eq!(
        redacted,
        OpenWindows::Listed(vec![
            on_area(seen(row("Thunderbird", "Mail", None), 1), 0),
            on_area(seen(row("Mousepad", "mousepad", None), 2), 0),
        ]),
        "a redacted title is never offered, neither to read nor to fill"
    );
    assert!(
        script.calls.lock().unwrap()[0].request.titles.is_redacted(),
        "the redaction is requested from the facet, which owns `apply_redaction`"
    );

    let plain = open_windows_model(&session, false);
    assert_eq!(
        plain,
        OpenWindows::Listed(vec![
            on_area(seen(row("Thunderbird", "Mail", Some("Inbox - Mail")), 1), 0),
            on_area(seen(row("Mousepad", "mousepad", Some("notes.txt")), 2), 0),
        ])
    );
}

#[test]
fn a_backend_without_inspection_yields_an_explicit_unsupported_state() {
    let fx = common::fixture(common::CONFIG);

    assert_eq!(
        open_windows_model(&fx.session, false),
        OpenWindows::Unsupported,
        "no facet is not an empty desktop"
    );
}

#[test]
fn a_failed_inspection_is_reported_instead_of_listed_as_empty() {
    let (session, script, _dir) = inspecting_session(two_windows());
    *script.failure.lock().unwrap() = Some("connection lost".to_owned());

    match open_windows_model(&session, false) {
        OpenWindows::Failed(detail) => {
            assert!(detail.contains("connection lost"), "{detail}");
        }
        other => panic!("a failed read must not look like a list: {other:?}"),
    }
}

#[test]
fn a_healthy_empty_desktop_is_an_empty_list_not_an_error() {
    let (session, _script, _dir) = inspecting_session(Vec::new());

    assert_eq!(
        open_windows_model(&session, false),
        OpenWindows::Listed(Vec::new())
    );
}

/// Tessera's own windows (the Preferences window, say) are no rule target:
/// the list leaves out every window whose `_NET_WM_PID` is this process.
/// A window that published no pid, or another one, stays.
#[test]
fn tessera_s_own_windows_are_not_candidates() {
    let mut own = debug_window(5, "Tessera Preferences", "tessera", "tessera");
    own.pid = Some(std::process::id());
    let mut other = debug_window(6, "notes.txt", "Mousepad", "mousepad");
    other.pid = Some(std::process::id().wrapping_add(1));
    let unknown = debug_window(7, "Inbox - Mail", "Thunderbird", "Mail");
    let (session, _script, _dir) = inspecting_session(vec![own, other, unknown]);

    assert_eq!(
        open_windows_model(&session, false),
        OpenWindows::Listed(vec![
            row("Mousepad", "mousepad", Some("notes.txt")),
            row("Thunderbird", "Mail", Some("Inbox - Mail")),
        ]),
        "the Preferences window is not offered as a rule target"
    );
}

/// The reason a read failed is a sentence in the session's language, with the
/// technical part (the request, the server's words) as its placeables, not
/// the backend's English error text.
#[test]
fn a_failed_inspection_is_explained_in_the_session_language() {
    use tessera_i18n::Localizer;

    let raw = BackendError::protocol(
        tessera_backend::BackendOperation::WindowInspect,
        "connection lost",
    )
    .to_string();
    let mut reasons = Vec::new();
    for locale in ["en", "pt-BR"] {
        let (session, script, _dir) = inspecting_session_in(locale, two_windows());
        *script.failure.lock().unwrap() = Some("connection lost".to_owned());

        let OpenWindows::Failed(reason) = open_windows_model(&session, false) else {
            panic!("a failed read must not look like a list");
        };
        let expected = Localizer::with_locale(locale).text_with(
            "ui-window-list-error-protocol",
            &tessera_i18n::fluent_args!["operation" => tessera_backend::BackendOperation::WindowInspect.as_str(), "detail" => "connection lost"],
        );
        assert_eq!(reason, expected, "{locale}");
        assert_ne!(reason, raw, "{locale}: not the backend's English text");
        reasons.push(reason);
    }
    assert_ne!(reasons[0], reasons[1], "each language words it");
}

#[test]
fn the_open_window_list_carries_the_sticky_state_the_session_holds() {
    let (mut session, _script, _dir) = inspecting_session(two_windows());
    let active = session.state().active_window().unwrap();
    session
        .handle(tessera_app::wiring::Input::Command(
            tessera_core::Command::ToggleSticky,
        ))
        .result
        .map(drop)
        .unwrap();

    let OpenWindows::Listed(rows) = open_windows_model(&session, false) else {
        panic!("the inspecting session lists its windows");
    };
    let sticky: Vec<u64> = rows
        .iter()
        .filter_map(|row| row.placement.filter(|placement| placement.sticky))
        .map(|placement| placement.window.raw())
        .collect();
    assert_eq!(sticky, [active.raw()], "only the pinned window is sticky");
}
