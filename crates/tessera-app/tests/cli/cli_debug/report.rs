// SPDX-License-Identifier: GPL-3.0-or-later
//! Rendering of the debug report: windows, apps and `--debug-info`, in text and JSON.

use serde_json::Value;
use tessera_app::cli::debug_cli::{
    ConfigStatus, DebugInfoReport, InspectionFailure, InspectionRead, render_apps,
    render_debug_info, render_ui_error, render_windows, ui_status,
};
use tessera_backend::{
    AppDebugInfo, EnvironmentDebugInfo, FrameExtents, MonitorDebugInfo, WindowDebugInfo,
};
use tessera_core::geometry::Rect;
use tessera_core::rules::UnmanagedReason;
use tessera_core::{ArrangementMode, TilingScope};

fn window(id: u64, title: &str, class: &str, managed: bool, floating: bool) -> WindowDebugInfo {
    WindowDebugInfo {
        id,
        title: title.to_owned(),
        app_name: class.to_owned(),
        application_instance: String::new(),
        frame: Rect::new(10, 20, 800, 600).unwrap(),
        frame_extents: Some(FrameExtents::new(2, 2, 24, 2)),
        is_managed: managed,
        unmanaged_reason: None,
        placement: if floating {
            tessera_core::rules::WindowPlacementClass::Floating
        } else {
            tessera_core::rules::WindowPlacementClass::Tiled
        },
        fullscreen: tessera_core::observed::Observed::Unknown(
            tessera_core::observed::Unobserved::Unread,
        ),
        pid: None,
    }
}

#[test]
fn windows_render_as_an_aligned_table() {
    let text = render_windows(
        &[
            window(0x0120_0003, "Notes", "mousepad", true, false),
            window(0x0120_0010, "Bad\ttitle\nline", "firefox", false, true),
        ],
        false,
    );
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "one header and one line per window: {text}");
    assert!(lines[0].starts_with("ID"));
    assert!(lines[0].contains("MANAGED") && lines[0].contains("TITLE"));
    assert!(lines[1].starts_with("0x01200003"));
    assert!(lines[1].contains("mousepad") && lines[1].contains("10,20 800x600"));
    assert!(lines[1].ends_with("Notes"));
    assert!(lines[2].contains("floating"), "placement rendered: {text}");
    assert!(
        lines[2].ends_with("Bad title line"),
        "control characters collapse to spaces: {text}"
    );
}

#[test]
fn windows_render_as_json_with_stable_keys() {
    let text = render_windows(&[window(42, "Notes", "mousepad", true, false)], true);
    let value: Value = serde_json::from_str(&text).expect("valid JSON");
    assert_eq!(
        value,
        serde_json::json!([{
            "id": 42,
            "title": "Notes",
            "wm_class": "mousepad",
            "application_instance": "",
            "frame": {"x": 10, "y": 20, "width": 800, "height": 600},
            "frame_extents": {"left": 2, "right": 2, "top": 24, "bottom": 2},
            "is_managed": true,
            "unmanaged_reason": null,
            "placement": "tiled",
        }])
    );
    assert_eq!(render_windows(&[], true).trim(), "[]");
}

/// Unknown frame extents are not zero: the dump says so instead
/// of passing the client area off as a measured frame.
#[test]
fn unknown_frame_extents_are_reported_in_both_formats() {
    let mut unknown = window(42, "Notes", "mousepad", true, false);
    unknown.frame_extents = None;
    let mut bare = window(43, "Notes", "mousepad", true, false);
    bare.frame_extents = Some(FrameExtents::default());

    // JSON: the key is there, `null` when unknown and zeros when undecorated;
    // `frame` keeps its shape.
    let value: Value =
        serde_json::from_str(&render_windows(&[unknown.clone(), bare.clone()], true)).unwrap();
    assert_eq!(value[0].get("frame_extents"), Some(&Value::Null));
    assert_eq!(
        value[1]["frame_extents"],
        serde_json::json!({"left": 0, "right": 0, "top": 0, "bottom": 0})
    );
    assert_eq!(value[0]["frame"], value[1]["frame"]);

    // Text: the FRAME cell carries a `?`; the columns stay where they were.
    let text = render_windows(&[unknown, bare], false);
    let header: Vec<&str> = text.lines().next().unwrap().split_whitespace().collect();
    let position = |name: &str| header.iter().position(|cell| *cell == name).unwrap();
    let rows: Vec<Vec<&str>> = text
        .lines()
        .skip(1)
        .map(|line| line.split_whitespace().collect())
        .collect();
    assert_eq!(rows[0][position("FRAME")..], ["10,20", "800x600?", "Notes"]);
    assert_eq!(rows[1][position("FRAME")..], ["10,20", "800x600", "Notes"]);
}

#[test]
fn debug_windows_reports_the_instance_too() {
    let mut item = window(42, "Notes", "Mousepad", true, false);
    item.application_instance = "mousepad-main".to_owned();

    // JSON: the new key sits beside the existing ones, which keep their
    // spelling and values (`wm_class` still carries the class).
    let value: Value = serde_json::from_str(&render_windows(std::slice::from_ref(&item), true))
        .expect("valid JSON");
    assert_eq!(value[0]["application_instance"], "mousepad-main");
    assert_eq!(value[0]["wm_class"], "Mousepad");
    assert_eq!(value[0]["title"], "Notes");
    assert_eq!(value[0]["id"], 42);

    // Text: an INSTANCE column follows CLASS, and the other columns keep their
    // order.
    let text = render_windows(&[item], false);
    let header: Vec<&str> = text.lines().next().unwrap().split_whitespace().collect();
    let position = |name: &str| header.iter().position(|cell| *cell == name).unwrap();
    assert_eq!(position("INSTANCE"), position("CLASS") + 1, "{text}");
    assert!(position("INSTANCE") < position("FRAME"), "{text}");
    let row: Vec<&str> = text.lines().nth(1).unwrap().split_whitespace().collect();
    assert_eq!(row[position("CLASS")], "Mousepad", "{text}");
    assert_eq!(row[position("INSTANCE")], "mousepad-main", "{text}");
    assert!(text.lines().nth(1).unwrap().ends_with("Notes"), "{text}");
}

/// A client with no instance shows `-`, so the INSTANCE column keeps its
/// place and the cells after it stay under their headers.
#[test]
fn an_empty_instance_renders_as_a_dash() {
    let item = window(42, "Notes", "Mousepad", true, false);
    assert!(item.application_instance.is_empty());

    let text = render_windows(&[item], false);
    let header: Vec<&str> = text.lines().next().unwrap().split_whitespace().collect();
    let row: Vec<&str> = text.lines().nth(1).unwrap().split_whitespace().collect();
    let position = |name: &str| header.iter().position(|cell| *cell == name).unwrap();

    assert_eq!(row[position("INSTANCE")], "-", "{text}");
    assert_eq!(row[position("FRAME")], "10,20", "{text}");
}

#[test]
fn windows_render_unmanaged_reason_in_both_formats() {
    for (reason, expected) in [
        (UnmanagedReason::NonTileableType, "non_tileable_type"),
        (UnmanagedReason::Modal, "modal"),
        (UnmanagedReason::FixedSize, "fixed_size"),
    ] {
        let mut item = window(42, "Notes", "mousepad", false, false);
        item.unmanaged_reason = Some(reason);
        let text = render_windows(std::slice::from_ref(&item), false);
        assert!(text.contains("UNMANAGED_REASON"), "{text}");
        assert!(text.contains(expected), "{text}");
        let value: Value = serde_json::from_str(&render_windows(&[item], true)).unwrap();
        assert_eq!(value[0]["unmanaged_reason"], expected);
    }
    let text = render_windows(&[window(1, "Notes", "mousepad", true, false)], false);
    assert!(
        text.lines()
            .nth(1)
            .unwrap()
            .split_whitespace()
            .any(|cell| cell == "-")
    );
}

#[test]
fn redacted_titles_never_leak_into_either_format() {
    let mut secret = window(1, "Payroll 2026", "calc", true, false);
    secret.apply_redaction(true);
    for json in [false, true] {
        let text = render_windows(std::slice::from_ref(&secret), json);
        assert!(text.contains("<redacted>"), "{text}");
        assert!(!text.contains("Payroll"), "{text}");
    }
}

fn apps() -> Vec<AppDebugInfo> {
    vec![AppDebugInfo {
        id: "firefox".to_owned(),
        name: "Firefox".to_owned(),
        window_count: 2,
        windows: vec![0x10, 0x20],
    }]
}

#[test]
fn apps_render_as_table_and_json() {
    let text = render_apps(&apps(), false);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with("APP"));
    assert!(lines[1].starts_with("Firefox"));
    assert!(lines[1].contains("0x00000010,0x00000020"));

    let value: Value = serde_json::from_str(&render_apps(&apps(), true)).expect("valid JSON");
    assert_eq!(
        value,
        serde_json::json!([{
            "id": "firefox",
            "name": "Firefox",
            "window_count": 2,
            "windows": [16, 32],
        }])
    );
}

pub(super) fn report(include_apps: bool) -> DebugInfoReport {
    DebugInfoReport {
        version: "9.9.9".to_owned(),
        locale: "en".to_owned(),
        desktop: Some("XFCE".to_owned()),
        session_type: Some("x11".to_owned()),
        display: Some(":0".to_owned()),
        host: vec![],
        config_path: Some("/home/u/.config/tessera/tessera.yml".into()),
        config_status: ConfigStatus::Loaded { diagnostics: 2 },
        scope: TilingScope::AllOutputs,
        arrangement: ArrangementMode::Shared,
        environment: EnvironmentDebugInfo {
            window_manager: Some("Xfwm4".to_owned()),
            current_desktop: Some(1),
            desktop_count: 4,
            desktop_names: vec!["One".to_owned(), "Two".to_owned()],
            details: Vec::new(),
            active_window: Some(0x20),
            monitors: vec![MonitorDebugInfo {
                name: "eDP-1".to_owned(),
                primary: true,
                frame: Rect::new(0, 0, 1920, 1080).unwrap(),
            }],
        },
        capabilities: tessera_backend::CapabilityReport::from_operations(
            tessera_backend::OperationSet::empty(),
        ),
        reports_mouse_resize: false,
        backend_experimental: false,
        windows: vec![window(0x20, "<redacted>", "firefox", true, false)],
        apps: include_apps.then(apps),
        inspection_failures: vec![],
        ui: Ok(tessera_ui::UiChoice {
            id: tessera_ui::UiProviderId::GTK,
            fallback: None,
        }),
        ui_plugins: vec![],
        hidden_controls: Default::default(),
    }
}

#[test]
fn host_facts_render_as_lines_and_a_json_object() {
    let mut with_host = report(false);
    with_host.host = vec![
        tessera_app::platform::HostFact {
            key: "macos",
            value: "15.1.0".to_owned(),
            paste_safe: true,
        },
        tessera_app::platform::HostFact {
            key: "signing",
            value: "adhoc".to_owned(),
            paste_safe: true,
        },
    ];

    let text = render_debug_info(&with_host, false);
    assert!(text.lines().any(|line| line == "macos: 15.1.0"), "{text}");
    assert!(text.lines().any(|line| line == "signing: adhoc"), "{text}");
    let json: serde_json::Value =
        serde_json::from_str(&render_debug_info(&with_host, true)).unwrap();
    assert_eq!(json["host"]["macos"], "15.1.0");
    assert_eq!(json["host"]["signing"], "adhoc");

    // A host with nothing to add leaves the dump as it was.
    let json: serde_json::Value =
        serde_json::from_str(&render_debug_info(&report(false), true)).unwrap();
    assert!(json.get("host").is_none());
}

/// `--debug-info` lists each loaded UI plugin library with its path; nothing is added when
/// every provider is compiled in, so the default baseline reads as before.
#[test]
fn debug_info_lists_the_loaded_ui_plugins() {
    let mut report = report(false);
    assert!(!render_debug_info(&report, false).contains("ui-plugin:"));
    let value: Value = serde_json::from_str(&render_debug_info(&report, true)).unwrap();
    assert!(value.get("ui_plugins").is_none());

    report.ui_plugins = vec![tessera_app::cli::debug_cli::UiPluginDebugInfo {
        path: "/usr/lib/tessera/libtessera_ui_plugin_gtk.so".into(),
        providers: vec!["gtk".to_owned(), "adwaita".to_owned()],
    }];
    let text = render_debug_info(&report, false);
    assert!(
        text.lines()
            .any(|line| line
                == "ui-plugin: /usr/lib/tessera/libtessera_ui_plugin_gtk.so [gtk, adwaita]"),
        "{text}"
    );
    let value: Value = serde_json::from_str(&render_debug_info(&report, true)).unwrap();
    assert_eq!(
        value["ui_plugins"],
        serde_json::json!([{
            "path": "/usr/lib/tessera/libtessera_ui_plugin_gtk.so",
            "providers": ["gtk", "adwaita"],
        }])
    );
}

/// `--debug-info` names the UI provider the controller would draw with and,
/// when it is not the first choice, why; the keys stay unlocalized.
#[test]
fn debug_info_reports_the_ui_provider_and_why_it_fell_back() {
    let mut report = report(false);
    let text = render_debug_info(&report, false);
    assert!(text.contains("ui-provider: gtk"), "{text}");
    assert!(!text.contains("ui-provider-fallback"), "{text}");
    let value: Value = serde_json::from_str(&render_debug_info(&report, true)).unwrap();
    assert_eq!(value["ui"]["provider"], "gtk");
    assert_eq!(value["ui"]["forced"], Value::Null);
    assert_eq!(value["ui"]["fallback"], serde_json::json!([]));

    report.ui = Ok(tessera_ui::UiChoice {
        id: tessera_ui::UiProviderId::GTK,
        fallback: Some(tessera_ui::UiFallback {
            forced: Some("adwaita".to_owned()),
            reasons: vec![(
                tessera_ui::UiProviderId::ADWAITA,
                tessera_ui::UiUnavailableReason::Provider {
                    provider: tessera_ui::UiProviderId::ADWAITA,
                    reason_id: tessera_i18n::ids::ERROR_UI_PROVIDER_ADWAITA_CANNOT_LOAD,
                    args: vec![
                        ("path", "libadwaita-1.so.0".to_owned()),
                        ("error", "no such file".to_owned()),
                    ],
                },
            )],
            ..Default::default()
        }),
    });
    let text = render_debug_info(&report, false);
    let value: Value = serde_json::from_str(&render_debug_info(&report, true)).unwrap();
    let reason = value["ui"]["fallback"][0]["reason"]
        .as_str()
        .expect("the refusal has a rendered reason");
    let fallback_line = text
        .lines()
        .find(|line| line.starts_with("ui-provider-fallback: "))
        .expect("the fallback has a text line");
    assert!(fallback_line.contains("adwaita"), "{fallback_line}");
    assert!(fallback_line.ends_with(reason), "{fallback_line}");
    assert_eq!(value["ui"]["forced"], "adwaita");
    assert_eq!(value["ui"]["fallback"][0]["provider"], "adwaita");
    let ui_error = tessera_app::AppError::ui(&tessera_ui::UiError::NoAvailableProvider {
        reasons: vec![(
            tessera_ui::UiProviderId::GTK,
            tessera_ui::UiUnavailableReason::NoDisplay,
        )],
    });
    report.ui = Err(render_ui_error(&report.locale, &ui_error));
    let text = render_debug_info(&report, false);
    assert!(
        !text.contains("error-app-"),
        "raw error id must not appear in rendered ui-provider: {text}"
    );
    assert!(
        text.contains("gtk: no display"),
        "provider refusal reason must appear in rendered ui-provider: {text}"
    );
    let value: Value = serde_json::from_str(&render_debug_info(&report, true)).unwrap();
    assert_eq!(value["ui"]["provider"], Value::Null);
    assert!(
        !value["ui"]["error"]
            .as_str()
            .unwrap()
            .contains("error-app-"),
        "raw error id must not appear in json ui error: {:?}",
        value["ui"]["error"]
    );
    assert!(
        value["ui"]["error"]
            .as_str()
            .unwrap()
            .contains("gtk: no display"),
        "provider refusal reason must appear in json ui error: {:?}",
        value["ui"]["error"]
    );
}

/// The UI refusal the report carries is the rendered sentence with the
/// provider's reason, never the raw message id.
#[test]
fn ui_status_renders_a_provider_refusal_in_the_report_language() {
    let refusal = || {
        tessera_app::AppError::ui(&tessera_ui::UiError::NoAvailableProvider {
            reasons: vec![(
                tessera_ui::UiProviderId::GTK,
                tessera_ui::UiUnavailableReason::NoDisplay,
            )],
        })
    };
    let rendered = ui_status("en", Err(refusal())).expect_err("a refusal stays an error");
    assert_eq!(rendered, render_ui_error("en", &refusal()));
    let text = rendered.to_string();
    assert!(!text.contains("error-app-"), "{text}");
    assert!(text.contains("gtk: no display"), "{text}");
    let pt = ui_status("pt-BR", Err(refusal())).expect_err("a refusal stays an error");
    assert_ne!(pt, rendered, "the refusal speaks the report language");
}
#[test]
fn debug_info_text_lists_environment_monitors_and_windows() {
    let text = render_debug_info(&report(false), false);
    let english = tessera_i18n::Localizer::with_locale("en");
    let desktops = english.text_with_pairs(
        tessera_app::message_ids::DEBUG_DESKTOPS,
        &[("count", "4".to_owned()), ("current", "1".to_owned())],
    );
    for expected in [
        "tessera: 9.9.9",
        "locale: en",
        "desktop: XFCE",
        "session-type: x11",
        "display: :0",
        "window-manager: Xfwm4",
        "config: /home/u/.config/tessera/tessera.yml (loaded, 2 diagnostics)",
        "desktop-names: One, Two",
        "monitors: 1",
        "eDP-1 (primary) 0,0 1920x1080",
        "windows: 1",
        "firefox",
    ] {
        assert!(text.contains(expected), "missing {expected:?} in:\n{text}");
    }
    assert!(
        text.contains(&format!("desktops: {desktops}")),
        "missing localized desktops in:\n{text}"
    );
    let mut pt_report = report(false);
    pt_report.locale = "pt-BR".to_owned();
    let pt_text = render_debug_info(&pt_report, false);
    let pt = tessera_i18n::Localizer::with_locale("pt-BR");
    let pt_desktops = pt.text_with_pairs(
        tessera_app::message_ids::DEBUG_DESKTOPS,
        &[("count", "4".to_owned()), ("current", "1".to_owned())],
    );
    assert!(
        pt_text.contains(&format!("desktops: {pt_desktops}")),
        "missing localized desktops in:\n{pt_text}"
    );
    assert!(!text.contains("apps:"), "apps are opt-in:\n{text}");
    assert!(render_debug_info(&report(true), false).contains("apps: 1"));
}

#[test]
fn debug_info_json_has_the_documented_shape() {
    let value: Value =
        serde_json::from_str(&render_debug_info(&report(true), true)).expect("valid JSON");
    assert_eq!(value["version"], "9.9.9");
    assert_eq!(value["window_manager"], "Xfwm4");
    assert_eq!(value["config"]["status"], "loaded");
    assert_eq!(value["config"]["diagnostics"], 2);
    assert_eq!(value["desktops"]["count"], 4);
    assert_eq!(value["desktops"]["current"], 1);
    assert_eq!(value["monitors"][0]["name"], "eDP-1");
    assert_eq!(value["monitors"][0]["frame"]["width"], 1920);
    assert_eq!(value["windows"][0]["title"], "<redacted>");
    assert_eq!(value["apps"][0]["name"], "Firefox");

    let without: Value =
        serde_json::from_str(&render_debug_info(&report(false), true)).expect("valid JSON");
    assert!(without.get("apps").is_none());
}

/// Marks the child of [`under_temp_home`]: the process the test re-executes itself as.
#[test]
fn debug_info_strips_bidi_characters_from_invalid_config_error() {
    let config = std::path::PathBuf::from("/etc/tessera/\u{202E}x\u{2066}y\u{2028}z/tessera.yml");
    let mut rep = report(false);
    rep.config_path = Some(config.clone());
    rep.config_status = tessera_app::cli::debug_cli::ConfigStatus::Invalid(format!(
        "the configuration file is not valid YAML: {}: error: bad",
        config.display()
    ));
    for json in [false, true] {
        let out = render_debug_info(&rep, json);
        for bad in ['\u{202E}', '\u{2066}', '\u{2028}'] {
            assert!(!out.contains(bad), "json={json} {bad:?}: {out}");
        }
        assert!(
            out.contains("?x?y?z/tessera.yml: error: bad"),
            "json={json}: {out}"
        );
    }
}

#[test]
fn debug_info_sanitizes_bidi_and_control_characters_in_paths() {
    let mut rep = report(false);
    let malicious_config =
        std::path::PathBuf::from("/etc/tessera/\u{202E}evil\u{2066}\x00config.yml");
    rep.config_path = Some(malicious_config);

    let malicious_plugin =
        std::path::PathBuf::from("/usr/lib/tessera/\u{202A}plugin\u{2028}\x1F.so");
    rep.ui_plugins = vec![tessera_app::cli::debug_cli::UiPluginDebugInfo {
        path: malicious_plugin,
        providers: vec!["fake".to_owned()],
    }];

    let text = render_debug_info(&rep, false);
    for ch in [
        '\u{202E}', '\u{2066}', '\u{202A}', '\u{2028}', '\x00', '\x1F',
    ] {
        assert!(
            !text.contains(ch),
            "control/bidi {ch:?} must be sanitized: {text}"
        );
    }
    assert!(
        text.contains("config: /etc/tessera/?evil??config.yml"),
        "{text}"
    );
    assert!(
        text.contains("ui-plugin: /usr/lib/tessera/?plugin??.so [fake]"),
        "{text}"
    );

    let json_val: Value = serde_json::from_str(&render_debug_info(&rep, true)).unwrap();
    assert_eq!(json_val["config"]["path"], "/etc/tessera/?evil??config.yml");
    assert_eq!(
        json_val["ui_plugins"][0]["path"],
        "/usr/lib/tessera/?plugin??.so"
    );
}

#[test]
fn debug_info_reports_scope_and_arrangement() {
    let report = report(false);
    let text = render_debug_info(&report, false);
    assert!(text.contains("scope: all-outputs"), "{text}");
    assert!(text.contains("arrangement: shared"), "{text}");

    let value: Value = serde_json::from_str(&render_debug_info(&report, true)).unwrap();
    assert_eq!(value["scope"], "all-outputs");
    assert_eq!(value["arrangement"], "shared");

    let mut scoped = report;
    scoped.scope = TilingScope::Output(tessera_core::OutputId::new(2));
    scoped.arrangement = ArrangementMode::IndependentPerOutput;
    let text = render_debug_info(&scoped, false);
    assert!(text.contains("scope: output-2"), "{text}");
    assert!(
        text.contains("arrangement: independent-per-output"),
        "{text}"
    );

    let value: Value = serde_json::from_str(&render_debug_info(&scoped, true)).unwrap();
    assert_eq!(value["scope"], "output-2");
    assert_eq!(value["arrangement"], "independent-per-output");
}

#[test]
fn debug_info_marks_an_experimental_backend() {
    let mut experimental = report(false);
    assert!(!render_debug_info(&experimental, false).contains("backend-status"));
    experimental.backend_experimental = true;
    let text = render_debug_info(&experimental, false);
    let expected = tessera_i18n::Localizer::with_locale("en")
        .text(tessera_app::message_ids::BACKEND_EXPERIMENTAL);
    assert!(
        text.contains(&format!("backend-status: {expected}")),
        "{text}"
    );
    let value: Value = serde_json::from_str(&render_debug_info(&experimental, true)).unwrap();
    assert_eq!(value["backend_experimental"], true);
}

#[test]
fn debug_info_reports_missing_and_invalid_configuration() {
    let mut missing = report(false);
    missing.config_status = ConfigStatus::Missing;
    missing.config_path = None;
    missing.environment.window_manager = None;
    let text = render_debug_info(&missing, false);
    assert!(text.contains("config: - (missing)"), "{text}");
    assert!(text.contains("window-manager: -"), "{text}");

    let mut invalid = report(false);
    invalid.config_status = ConfigStatus::Invalid("bad\nyaml".to_owned());
    assert!(render_debug_info(&invalid, false).contains("(invalid: bad yaml)"));
    let value: Value = serde_json::from_str(&render_debug_info(&invalid, true)).unwrap();
    assert_eq!(value["config"]["status"], "invalid");
    assert_eq!(value["config"]["error"], "bad\nyaml");
}

/// DEL and the C1 range (U+009B is a one-character CSI) are neutralized in the configuration
/// error of both renderers, like the path next to it.
#[test]
fn debug_info_config_error_strips_del_and_c1_characters() {
    let mut invalid = report(false);
    invalid.config_status = ConfigStatus::Invalid("bad\u{9b}31m\u{7f}yaml".to_owned());
    for json in [false, true] {
        let output = render_debug_info(&invalid, json);
        assert!(!output.contains('\u{9b}'), "json={json}: {output:?}");
        assert!(!output.contains('\u{7f}'), "json={json}: {output:?}");
        assert!(
            !output.contains("\\u009b") && !output.contains("\\u007f"),
            "json={json}"
        );
    }
}

/// A failed inspection read is named in the dump: the inventory is empty, but
/// the report says which read failed and why.
#[test]
fn debug_info_names_every_failed_inspection_read() {
    let mut report = report(false);
    report.inspection_failures = vec![
        InspectionFailure {
            read: InspectionRead::Windows,
            error: "the window inventory could not be read".to_owned(),
        },
        InspectionFailure {
            read: InspectionRead::Apps,
            error: "the application inventory could not be read".to_owned(),
        },
    ];

    let text = render_debug_info(&report, false);
    assert!(
        text.contains("inspection-failure: windows: the window inventory could not be read"),
        "{text}"
    );
    assert!(
        text.contains("inspection-failure: apps: the application inventory could not be read"),
        "{text}"
    );

    let value: Value = serde_json::from_str(&render_debug_info(&report, true)).unwrap();
    assert_eq!(value["inspection_failures"][0]["read"], "windows");
    assert_eq!(
        value["inspection_failures"][0]["error"],
        "the window inventory could not be read"
    );
    assert_eq!(value["inspection_failures"][1]["read"], "apps");
}

/// The prose values of the dump speak the language it reports; the field
/// labels and the JSON stay stable technical identifiers.
#[test]
fn debug_info_prose_speaks_the_reported_language() {
    let mut report = report(false);
    report.locale = "pt-BR".to_owned();
    report.ui = Ok(tessera_ui::UiChoice {
        id: tessera_ui::UiProviderId::GTK,
        fallback: Some(tessera_ui::UiFallback {
            forced: Some("adwaita".to_owned()),
            reasons: Vec::new(),
            ..Default::default()
        }),
    });
    let loaded = render_debug_info(&report, false);
    report.ui = Err(tessera_app::cli::debug_cli::UiRefusal(
        "no display".to_owned(),
    ));
    report.config_status = ConfigStatus::Missing;
    let missing = render_debug_info(&report, false);
    report.config_status = ConfigStatus::Invalid("bad".to_owned());
    let invalid = render_debug_info(&report, false);

    for text in [&loaded, &missing, &invalid] {
        for english in [
            "diagnostics",
            "(primary)",
            "not used",
            "none (",
            "(missing)",
            "(invalid:",
            "(current ",
            "hidden-controls: none",
        ] {
            assert!(!text.contains(english), "{english:?} in:\n{text}");
        }
        for label in ["config: ", "ui-provider: ", "monitors: 1"] {
            assert!(text.contains(label), "{label:?} in:\n{text}");
        }
        assert!(!text.contains("cli-debug-info-"), "{text}");
        assert!(!text.contains(['\u{2068}', '\u{2069}']), "{text}");
    }
}

/// Adapter details render generically in text and JSON.
#[test]
fn debug_info_renders_adapter_details_generically() {
    let mut report = report(false);
    report
        .environment
        .details
        .push(("custom-fact".to_owned(), "present".to_owned()));

    let text = render_debug_info(&report, false);
    assert!(text.contains("detail-custom-fact: present"), "{text}");

    let json: serde_json::Value = serde_json::from_str(&render_debug_info(&report, true)).unwrap();
    assert_eq!(
        json["details"],
        serde_json::json!([{"key": "custom-fact", "value": "present"}])
    );
}

#[test]
fn debug_info_says_desktops_are_unavailable_instead_of_inventing_one() {
    let mut report = report(false);
    report.environment.desktop_count = 0;
    report.environment.current_desktop = None;
    report.environment.desktop_names.clear();
    let text = render_debug_info(&report, false);
    let expected = tessera_i18n::Localizer::with_locale("en")
        .text(tessera_app::message_ids::DEBUG_DESKTOPS_UNAVAILABLE);
    assert!(
        text.contains(&format!("desktops: {expected}")),
        "no desktops line: {text}"
    );
    assert!(!text.contains("desktop-names:"));
    assert!(text.contains("active-window: 32"));
}

#[test]
fn debug_info_lists_the_hidden_controls() {
    let mut none = report(false);
    let text = render_debug_info(&none, false);
    let english = tessera_i18n::Localizer::with_locale("en");
    assert!(
        text.lines().any(|line| {
            line == format!(
                "hidden-controls: {}",
                english.text(tessera_app::message_ids::DEBUG_HIDDEN_CONTROLS_NONE)
            )
        }),
        "{text}"
    );
    let mut pt_none = report(false);
    pt_none.locale = "pt-BR".to_owned();
    let pt_text = render_debug_info(&pt_none, false);
    let portuguese = tessera_i18n::Localizer::with_locale("pt-BR");
    assert!(
        pt_text.lines().any(|line| {
            line == format!(
                "hidden-controls: {}",
                portuguese.text(tessera_app::message_ids::DEBUG_HIDDEN_CONTROLS_NONE)
            )
        }),
        "{pt_text}"
    );
    none.hidden_controls.insert(
        "workspaces.assignments".to_owned(),
        "No way to move a window".to_owned(),
    );
    let text = render_debug_info(&none, false);
    assert!(
        text.lines().any(|line| line.starts_with("hidden-controls:")
            && line.contains("workspaces.assignments=No way to move a window")),
        "{text}"
    );
    let value: Value = serde_json::from_str(&render_debug_info(&none, true)).expect("valid JSON");
    assert_eq!(
        value["hidden_controls"]["workspaces.assignments"],
        "No way to move a window"
    );
}

/// `--debug-info` keeps the bare ids on `unavailable-operations:` and adds the backend's reason
/// for each one, localized, in the text (indented line) and in the JSON (`unavailable_reasons`).
#[test]
fn debug_info_names_why_each_operation_is_unavailable() {
    use tessera_backend::{BackendOperation, CapabilityReport, OperationSet, UnsupportedReason};

    let mut report = report(false);
    report.capabilities = CapabilityReport::from_operations(OperationSet::from_slice(&[
        BackendOperation::WindowEnumerate,
    ]))
    .with_unavailable_reasons(&[
        (
            BackendOperation::WindowMove,
            UnsupportedReason::PermissionRequired,
        ),
        (
            BackendOperation::WorkspaceActivate,
            UnsupportedReason::NoPublicWorkspaceApi,
        ),
        (
            BackendOperation::WindowMaximize,
            UnsupportedReason::NoPublicMaximizeApi,
        ),
    ]);

    let text = render_debug_info(&report, false);
    let ids = text
        .lines()
        .find(|line| line.starts_with("unavailable-operations: "))
        .expect("ids line stays");
    assert!(
        ids.contains("window_move") && !ids.contains("window_enumerate"),
        "{ids}"
    );
    let line = |prefix: &str| {
        text.lines()
            .find(|line| line.starts_with(prefix))
            .unwrap_or("")
    };
    let english = tessera_i18n::Localizer::with_locale("en");
    for (op, msg_id) in [
        (
            "window_move",
            tessera_app::message_ids::UNSUPPORTED_PERMISSION_REQUIRED,
        ),
        (
            "workspace_activate",
            tessera_app::message_ids::UNSUPPORTED_NO_PUBLIC_WORKSPACE_API,
        ),
        (
            "window_maximize",
            tessera_app::message_ids::UNSUPPORTED_NO_PUBLIC_MAXIMIZE_API,
        ),
        (
            "window_resize",
            tessera_app::message_ids::DEBUG_NOT_IMPLEMENTED,
        ),
    ] {
        assert_eq!(
            line(&format!("  {op}: ")),
            format!("  {op}: {}", english.text(msg_id))
        );
    }
    assert_eq!(
        line("  window_enumerate: "),
        "",
        "an available operation has no reason"
    );

    let value: Value = serde_json::from_str(&render_debug_info(&report, true)).unwrap();
    assert!(
        value["unavailable_operations"]
            .as_array()
            .unwrap()
            .contains(&Value::from("window_move"))
    );
    assert_eq!(
        value["unavailable_reasons"]["window_move"],
        english.text(tessera_app::message_ids::UNSUPPORTED_PERMISSION_REQUIRED)
    );
    assert!(
        value["unavailable_reasons"]
            .get("window_enumerate")
            .is_none()
    );

    report.locale = "pt-BR".to_owned();
    let text = render_debug_info(&report, false);
    let portuguese = tessera_i18n::Localizer::with_locale("pt-BR");
    assert!(
        text.lines().any(|line| {
            line == format!(
                "  window_move: {}",
                portuguese.text(tessera_app::message_ids::UNSUPPORTED_PERMISSION_REQUIRED)
            )
        }),
        "{text}"
    );
}

#[test]
fn debug_info_names_mouse_resize_in_both_formats() {
    let mut dump = report(false);
    dump.reports_mouse_resize = true;
    assert!(render_debug_info(&dump, false).contains("mouse_resize=native"));
    let json: Value = serde_json::from_str(&render_debug_info(&dump, true)).unwrap();
    assert_eq!(json["capabilities"]["mouse_resize"], "native");
}
