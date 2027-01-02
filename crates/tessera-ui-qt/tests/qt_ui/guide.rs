// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcuts panel (`qml/GuideWindow.qml`): the keyboard reaches all of it, a held key
//! paints it without taking the focus away, and it stands in the frame the core gives.

use crate::support;
use crate::support::fixtures::{KEY_DOWN, KEY_RETURN, KEY_TAB};
use tessera_ui::HudHost;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::panel::Panel;
use tessera_ui_qt::QtRuntime;
use tessera_ui_qt::platform::shim::{self, Root};

const KEY_PAGE_DOWN: i32 = 0x0100_0017;

/// Shows, as the session does for each scene, one text and the control, taller than the frame.
fn show(root: Root, ink: &str) {
    let payload = serde_json::json!({
        "title": "Shortcuts", "w": 400, "h": 900, "line": 40,
        "frame": {"x": 16, "y": 16, "w": 300, "h": 200},
        "aboveWindows": true, "outline": 2,
        "cells": [
            {"x":0,"y":0,"w":100,"h":28,"radius":0,"text":"Alt","name":"Alt","size":13,"edit":false,"ink":ink,"fill":null},
            {"x":0,"y":860,"w":200,"h":28,"radius":8,"text":"Change","name":"Change","size":13,"edit":true,"ink":"#ffffff","fill":"#404046"},
        ],
    });
    assert!(root.set_text("guide", "payload", &payload.to_string()));
    assert!(root.invoke("present"));
}

crate::support::qt_tests! {
    fn the_keyboard_scrolls_the_guide_and_presses_its_control() {
        let Ok(_runtime) = QtRuntime::new("en", SchemeChoice::System) else {
            support::skip_test("guide", "Qt could not start offscreen");
            return;
        };
        let root = shim::load("qrc:/qt/qml/app/tesseratiling/tessera/qml/GuideWindow.qml")
            .expect("the guide loads");
        show(root, "#ffffff");
        support::settle();
        let read = |object: &str, property: &str| root.text_of(object, property).unwrap();
        assert_eq!((read("guide", "width"), read("guide", "height")), ("300".into(), "200".into()));

        root.press_key("", KEY_DOWN, 0, "");
        support::settle();
        assert_eq!(read("guide-canvas", "contentY"), "40");
        root.press_key("", KEY_PAGE_DOWN, 0, "");
        support::settle();
        assert_eq!(read("guide-canvas", "contentY"), "240");

        root.press_key("", KEY_TAB, 0, "");
        support::settle();
        assert_eq!(read("guide-change", "activeFocus"), "true");
        assert_eq!(read("guide-canvas", "contentY"), "700", "the control is in sight");

        for (ink, rgb) in [("#0a84ff", [10, 132, 255]), ("#ffffff", [255; 3])] {
            show(root, ink);
            support::settle();
            assert!(root.invoke("observeItems"));
            let scene: serde_json::Value = serde_json::from_str(&read("guide", "observation")).unwrap();
            assert_eq!(scene["cells"][0]["ink"], serde_json::json!(rgb));
            assert_eq!(scene["cells"][1]["line"][0], 2, "the edit focus outline");
            assert_eq!(read("guide-change", "activeFocus"), "true", "a repaint took the focus");
            assert_eq!(read("guide-canvas", "contentY"), "700", "a repaint moved the scroll");
        }

        root.press_key("", KEY_RETURN, 0, "\r");
        assert_eq!(read("guide", "answer"), "change");
        root.invoke("dismiss");
        root.invoke("deleteLater");
        shim::flush_deferred_deletes();
    }

    fn the_guide_outlines_its_parts_while_the_desktop_asks_for_more_contrast() {
        let Ok(runtime) = QtRuntime::new("en", SchemeChoice::System) else {
            support::skip_test("guide", "Qt could not start offscreen");
            return;
        };
        let l = tessera_i18n::Localizer::with_locale("en");
        let model = tessera_ui::PreferencesModel::new(&l);
        let panel = Panel::build(&model, &l, 2, 3, "tall", [10, 132, 255]);
        let mut guide = runtime.create_panel().expect("the guide loads");
        let root = shim::top_window("guide").expect("the guide loads");
        let mut outline = |asked: &str| {
            assert!(root.set_text("guide", "moreContrast", asked));
            guide.show(&panel);
            support::settle();
            assert!(root.invoke("observeItems"));
            let scene: serde_json::Value =
                serde_json::from_str(&root.text_of("guide", "observation").unwrap()).unwrap();
            scene["cells"].as_array().unwrap().clone()
        };
        let plain = outline("false");
        assert!(plain.iter().all(|part| part["line"].is_null()), "no request, no outline");
        let strong = outline("true");
        assert_eq!(strong.len(), plain.len());
        for (strong, plain) in strong.iter().zip(&plain) {
            // A text without a face, the link Change among them, has nothing to outline.
            let line = if strong["fill"].is_null() {
                serde_json::Value::Null
            } else {
                serde_json::json!([1, [255, 255, 255]])
            };
            assert_eq!(strong["line"], line, "{strong}");
            for side in ["x", "y", "width", "height"] {
                assert_eq!(strong[side], plain[side], "a size changed: {strong}");
            }
        }
        assert!(strong.iter().any(|part| !part["line"].is_null()), "a part has an outline");
        assert_eq!(outline("false"), plain, "the request ended");
        guide.close();
    }

    fn closing_the_guide_deletes_its_window() {
        let Ok(runtime) = QtRuntime::new("en", SchemeChoice::System) else {
            support::skip_test("guide", "Qt could not start offscreen");
            return;
        };
        let mut guide = runtime.create_panel().expect("the guide loads");
        assert!(shim::top_window("guide").is_some());
        guide.close();
        assert!(shim::top_window("guide").is_none(), "a closed guide keeps its window");
    }
    fn shortcuts_panel_reads_qml_items() {
        use tessera_ui_test_support::conformance::guide::{fixture,strong,verify};
        for (mode, scheme) in [("light", SchemeChoice::Light), ("dark", SchemeChoice::Dark), ("contrast", SchemeChoice::Dark)] {
            let runtime = QtRuntime::new("en", scheme).expect("Qt session");
            let mut guide = runtime.create_panel().unwrap();
            let root = shim::top_window("guide").unwrap();
            let high = mode == "contrast";
            assert!(root.set_text("guide", "moreContrast", &high.to_string()));
            let mut panel = fixture(mode);
            let paint = |guide: &mut dyn tessera_ui::panel::PanelSurface, panel: &Panel| {
                guide.show(panel);
                support::settle();
                assert!(root.invoke("observeItems"));
                serde_json::from_str(&root.text_of("guide","observation").unwrap()).unwrap()
            };
            let idle = paint(&mut *guide,&panel);
            let k = panel.bands[0].chord;
            let flags = (i32::from(k.shift)<<25) | (i32::from(k.ctrl)<<26) | (i32::from(k.alt)<<27) | (i32::from(k.meta)<<28);
            root.press_key("",KEY_DOWN,flags,"");
            let held = guide.event().unwrap();
            panel.held = k;
            let lit = paint(&mut *guide,&panel);
            root.press_key("",KEY_DOWN,0,"");
            let released = guide.event().unwrap();
            panel.held = Default::default();
            let plain = paint(&mut *guide,&panel);
            root.press_key("",KEY_TAB,0,"");
            support::settle();
            root.press_key("",KEY_RETURN,0,"\r");
            let change = guide.event().unwrap();
            guide.close();
            let mut second = runtime.create_panel().unwrap();
            second.show(&panel);
            support::settle();
            shim::top_window("guide").unwrap().press_key("",support::fixtures::KEY_ESCAPE,0,"");
            let closed = second.event().unwrap();
            second.close();
            verify("qt",mode,high.then(strong),[idle,lit,plain],[held,released,change,closed]);
        }
    }
}
