// SPDX-License-Identifier: GPL-3.0-or-later
//! With no window manager reached (the GNOME extension is absent) the mouse controls stay
//! visible but disabled, each with the localized reason; resize also needs mouse events.

use tessera_i18n::Localizer;
use tessera_ui::MouseControlAvailability;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::sections::describe_mouse_controls_for;
use tessera_ui::preferences::{BackendFacts, DebugPaneModel};

fn backend(codes: &[&'static str]) -> Option<BackendFacts> {
    Some(BackendFacts {
        id: "gnome_wayland".to_owned(),
        experimental: true,
        capabilities: codes
            .iter()
            .enumerate()
            .map(|(index, code)| (format!("operation-{index}"), *code))
            .collect(),
    })
}

#[test]
fn an_unreachable_session_disables_every_mouse_control_with_its_reason() {
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        let groups = describe_mouse_controls_for(&localizer, false);
        assert_eq!(groups.len(), 2);
        for control in groups.iter().flat_map(|group| &group.controls) {
            let MouseControlAvailability::Unavailable { reason } = &control.availability else {
                panic!("{locale}: {} stays available", control.key.id());
            };
            assert_eq!(reason, &control.unavailable_reason);
            assert!(
                !reason.is_empty() && !reason.contains("ui-control-"),
                "{locale}: {reason}"
            );
        }
    }
}

#[test]
fn a_reachable_session_keeps_the_controls_available() {
    let localizer = Localizer::with_locale("en");
    assert_eq!(
        describe_mouse_controls_for(&localizer, true),
        describe_mouse_controls_for(&localizer, true)
    );
    assert!(
        describe_mouse_controls_for(&localizer, true)
            .iter()
            .flat_map(|group| &group.controls)
            .all(|control| control.availability == MouseControlAvailability::Available)
    );
}

#[test]
fn only_a_backend_that_claims_nothing_is_unreachable() {
    let mut debug = DebugPaneModel::default();
    assert!(
        debug.window_manager_reachable(),
        "a session that reports no backend is not judged"
    );
    debug.backend = backend(&["unavailable", "unavailable"]);
    assert!(!debug.window_manager_reachable());
    debug.backend = backend(&["unavailable", "integration"]);
    assert!(debug.window_manager_reachable());
    debug.backend = backend(&["degraded"]);
    assert!(debug.window_manager_reachable());
}

/// The neutral page every provider without its own Mouse tab (Qt, macOS, Windows) draws.
#[test]
fn the_shared_mouse_page_disables_its_controls_when_no_window_manager_is_reached() {
    use tessera_ui::SectionId;
    use tessera_ui::view_model::{PreferencesDraft, UiModel};

    let localizer = Localizer::with_locale("en");
    let reason = localizer.text("ui-control-unavailable-unreachable");
    let page_controls = |codes: Option<&[&'static str]>| {
        let mut ui = UiModel::for_locale("en");
        ui.preferences.debug.backend = codes.and_then(backend);
        PreferencesDraft::from_model(ui)
            .pages(&localizer)
            .into_iter()
            .find(|page| page.section == SectionId::Mouse)
            .expect("the Mouse page")
            .controls
    };

    let unreachable = page_controls(Some(&["unavailable"]));
    // The four switches act through the window manager.
    assert_eq!(unreachable.len(), 4);
    for control in &unreachable {
        assert!(!control.enabled, "{} stays enabled", control.id);
        assert_eq!(control.description, reason);
    }
    for control in page_controls(None) {
        assert!(
            control.enabled,
            "{} must stay enabled in previews",
            control.id
        );
    }
}

#[test]
fn mouse_resize_follows_the_event_capability_and_keeps_the_saved_value() {
    use tessera_ui::SectionId;
    use tessera_ui::view_model::{PreferencesDraft, UiModel};

    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for (id, support) in [
            ("kwin", None),
            ("gnome_wayland", Some("unavailable")),
            ("windows", None),
            ("xfwm4", Some("native")),
            ("macos", Some("native")),
            ("unknown", Some("native")),
        ] {
            for saved in [false, true] {
                let mut ui = UiModel::for_locale(locale);
                ui.preferences.mouse.mouse_resizes_windows = saved;
                let mut facts = backend(&["native"]).unwrap();
                facts.id = id.to_owned();
                if let Some(code) = support {
                    facts.capabilities.push(("mouse_resize".to_owned(), code));
                }
                ui.preferences.debug.backend = Some(facts);
                let rows = PreferencesDraft::from_model(ui)
                    .pages(&localizer)
                    .into_iter()
                    .find(|page| page.section == SectionId::Mouse)
                    .unwrap()
                    .controls;
                assert_eq!(rows.len(), 4);
                let resize = rows
                    .iter()
                    .find(|row| row.id == "mouse.resizes-windows")
                    .unwrap();
                assert_eq!(resize.value, saved.to_string());
                assert!(
                    rows.iter()
                        .filter(|row| row.id != resize.id)
                        .all(|row| row.enabled)
                );
                assert_eq!(resize.enabled, support == Some("native"), "{id}");
                assert_eq!(resize.disabled_reason.is_some(), !resize.enabled);
                if !resize.enabled {
                    let reason = localizer.text("ui-control-unavailable-mouse-resize");
                    assert!(!reason.is_empty() && !reason.contains("ui-control-"));
                    assert_eq!(resize.description, reason);
                }
            }
        }
    }
}

#[test]
fn mouse_resize_events_alone_do_not_prove_a_reachable_window_manager() {
    let mut debug = DebugPaneModel {
        backend: backend(&["unavailable"]),
        ..DebugPaneModel::default()
    };
    debug
        .backend
        .as_mut()
        .unwrap()
        .capabilities
        .push(("mouse_resize".to_owned(), "native"));
    assert!(!debug.window_manager_reachable());
}

/// The page lists the pointer moving to the
/// focused window before the window under the pointer taking focus; the shared page and the
/// GTK tab (`describe_mouse_controls_for`) must agree.
#[test]
fn the_mouse_rows_come_in_their_order() {
    use tessera_ui::SectionId;
    use tessera_ui::view_model::{PreferencesDraft, UiModel};

    let localizer = Localizer::with_locale("en");
    let shared: Vec<String> = PreferencesDraft::from_model(UiModel::for_locale("en"))
        .pages(&localizer)
        .into_iter()
        .find(|page| page.section == SectionId::Mouse)
        .expect("the Mouse page")
        .controls
        .into_iter()
        .map(|control| control.id)
        .collect();
    assert_eq!(
        shared,
        [
            "general.pointer-warp",
            "general.focus-follows-mouse",
            "mouse.swaps-windows",
            "mouse.resizes-windows",
        ]
    );
    let described: Vec<ControlId> = describe_mouse_controls_for(&localizer, true)
        .into_iter()
        .flat_map(|group| group.controls)
        .map(|control| control.key)
        .collect();
    assert_eq!(
        described,
        [
            ControlId::PointerWarp,
            ControlId::FocusFollowsMouse,
            ControlId::MouseSwapsWindows,
            ControlId::MouseResizesWindows,
        ]
    );
}

#[test]
fn the_mouse_page_warns_about_native_tiling_only_for_a_backend_that_has_it() {
    use tessera_ui::SectionId;
    use tessera_ui::view_model::{PreferencesDraft, UiModel};

    let notes = |id: Option<(&str, &str)>| {
        let mut ui = UiModel::for_locale("en");
        ui.preferences.debug.backend = id.map(|(id, capability)| BackendFacts {
            id: id.to_owned(),
            experimental: false,
            capabilities: vec![(capability.to_owned(), "native")],
        });
        PreferencesDraft::from_model(ui)
            .pages(&Localizer::with_locale("en"))
            .into_iter()
            .find(|page| page.section == SectionId::Mouse)
            .expect("the Mouse page")
            .controls
            .into_iter()
            .filter(|control| control.id == "mouse.native-tiling-warning")
            .count()
    };
    assert_eq!(
        notes(Some((
            "any-backend",
            tessera_ui::preferences::NATIVE_DRAG_TILING
        ))),
        1
    );
    assert_eq!(notes(Some(("macos", "window_move"))), 0);
    assert_eq!(notes(None), 0);
}

/// The macOS warning sits between the drag rows and the link to Shortcuts, and shows its
/// catalog text in every locale.
#[test]
fn the_native_tiling_warning_sits_after_the_drag_rows_with_its_translated_text() {
    use tessera_i18n::shipped_locales;
    use tessera_ui::SectionId;
    use tessera_ui::view_model::{PreferencesDraft, UiModel};

    const ID: tessera_i18n::Message = tessera_i18n::ids::UI_MOUSE_NATIVE_TILING_WARNING;
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let mut ui = UiModel::for_locale(locale);
        ui.preferences.debug.backend = Some(BackendFacts {
            id: "macos".to_owned(),
            experimental: false,
            capabilities: vec![(
                tessera_ui::preferences::NATIVE_DRAG_TILING.to_owned(),
                "native",
            )],
        });
        let controls = PreferencesDraft::from_model(ui)
            .pages(&localizer)
            .into_iter()
            .find(|page| page.section == SectionId::Mouse)
            .expect("the Mouse page")
            .controls;
        let ids: Vec<&str> = controls.iter().map(|control| control.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "mouse.native-tiling-warning",
                "general.pointer-warp",
                "general.focus-follows-mouse",
                "mouse.swaps-windows",
                "mouse.resizes-windows",
            ],
            "{locale}"
        );
        let note = &controls[0];
        assert_eq!(note.label_id, Some(ID), "{locale}");
        assert_eq!(note.label, ID.text(&localizer), "{locale}");
    }
}

#[test]
fn integration_band_gives_disabled_mouse_controls_a_route() {
    use tessera_ui::view_model::{PreferencesDraft, UiModel};
    let localizer = Localizer::with_locale("en");
    let mut ui = UiModel::for_locale("en");
    tessera_ui::preferences::capture::missing_integration(&mut ui.preferences);
    let page = PreferencesDraft::from_model(ui)
        .pages(&localizer)
        .into_iter()
        .find(|page| page.section == tessera_ui::SectionId::Mouse)
        .unwrap();
    assert_eq!(page.controls.len(), 4);
    for row in page.controls {
        assert!(!row.enabled);
        assert!(row.description.contains("Areas and windows"));
    }
}
