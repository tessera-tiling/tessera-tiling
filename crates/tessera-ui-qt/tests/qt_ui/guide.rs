// SPDX-License-Identifier: GPL-3.0-or-later
//! The shortcuts panel (`qml/GuideWindow.qml`): the keyboard reaches all of it, a held key
//! paints it without taking the focus away, and it stands in the frame the core gives.

use crate::support;
use crate::support::fixtures::{KEY_DOWN, KEY_RETURN, KEY_TAB};
use tessera_ui::HudHost;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui_qt::QtRuntime;
use tessera_ui_qt::platform::shim::{self, Root};

/// Shows, as the session does for each scene, one text and the control, taller than the frame.
fn show(root: Root, ink: &str) {
    let payload = serde_json::json!({
        "title": "Shortcuts", "w": 400, "h": 900, "line": 40,
        "frame": {"x": 16, "y": 16, "w": 300, "h": 200},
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

        root.press_key("", KEY_TAB, 0, "");
        support::settle();
        assert_eq!(read("guide-change", "activeFocus"), "true");
        assert_eq!(read("guide-canvas", "contentY"), "700", "the control is in sight");

        show(root, "#0a84ff");
        support::settle();
        assert_eq!(read("guide-change", "activeFocus"), "true", "a repaint took the focus");
        assert_eq!(read("guide-canvas", "contentY"), "700", "a repaint moved the scroll");

        root.press_key("", KEY_RETURN, 0, "\r");
        assert_eq!(read("guide", "answer"), "change");
        root.invoke("dismiss");
        root.invoke("deleteLater");
        shim::flush_deferred_deletes();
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
}
