// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use crate::support::fixtures::{Probe, QmlProbe};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Measure;
use tessera_ui_qt::platform::shim;
use tessera_ui_tables::qt::QtTable;
use tessera_ui_test_support::assert_eq;

crate::support::qt_tests! {
    fn keeps_the_declared_padding_around_native_button_content() {
        let probe = QmlProbe::write_file("ButtonPadding.qml", include_str!("../../qml/ButtonPadding.qml"));
        let root = shim::load_with(&probe.url, &[]).expect("the button fixture loads");
        support::settle();
        assert_eq!(root.text("wrapper", "desktopStyle"), "true", "this case needs org.kde.desktop");
        let original_padding = root.number("sized", "leftPadding");
        let drawn = DrawnValues::DEFAULT;
        let border = QtTable::REFERENCE.measure(Measure::ControlBorder);
        let inset = f64::from(drawn.button_padding_inline + border);
        let icon_size = f64::from(drawn.button_icon_size);
        for width in [430, 1120] {
            for caption in ["OK", "Copy version and environment for the current session"] {
                let mut plain_native = None;
                for (icon, present) in [
                    ("", false),
                    ("qrc:/icons/hicolor/scalable/apps/emblem-information.svg", true),
                    ("qrc:/icons/hicolor/scalable/apps/no-such-button-icon.svg", false),
                ] {
                    for state in ["normal", "disabled", "hover", "focus"] {
                        let request = serde_json::json!({
                            "caption": caption,
                            "icon": icon,
                            "enabled": state != "disabled",
                            "metrics": {
                                "paddingInline": drawn.button_padding_inline,
                                "iconSize": drawn.button_icon_size
                            }
                        }).to_string();
                        assert!(root.invoke_text("configure", &request, width));
                        assert!(root.leave_pointer());
                        support::settle();
                        match state {
                            "hover" => {
                                assert!(root.point_at("sized", false));
                                support::settle();
                                assert_eq!(root.text("sized", "hovered"), "true");
                            }
                            "focus" => {
                                assert!(root.invoke("focusButton"));
                                support::settle();
                                assert_eq!(root.text("sized", "activeFocus"), "true");
                            }
                            _ => {}
                        }
                        assert_eq!(root.text("wrapper", "keptBackground"), "true");
                        assert_eq!(root.text("wrapper", "nativeStates"), "true");
                        assert_eq!(root.text("sized", "sizingSupported"), "true");
                        assert_eq!(root.number("sized", "leftPadding"), inset);
                        assert_eq!(root.number("sized", "rightPadding"), inset);
                        let content = root.number("wrapper", "textExtent").round()
                            + if present { icon_size + QtTable::NATIVE_BUTTON_ICON_GAP } else { 0.0 };
                        let native = root.number("sized", "implicitBackgroundWidth")
                            + root.number("sized", "leftInset") + root.number("sized", "rightInset");
                        let expected = native.max(content + 2.0 * inset);
                        let actual = root.number("sized", "implicitWidth");
                        assert!((actual - expected).abs() < 0.01,
                            "{caption:?}, {icon:?}, {width}, {state}: {actual} != {expected}");
                        if state == "normal" {
                            let native = root.number("native", "implicitWidth");
                            if icon.is_empty() {
                                plain_native = Some(native);
                            } else if caption.len() > 2 {
                                let extra = if present { icon_size + QtTable::NATIVE_BUTTON_ICON_GAP } else { 0.0 };
                                assert!((native - plain_native.expect("plain first") - extra).abs() < 0.01,
                                    "the native style's icon presence and spacing changed");
                            }
                        }
                    }
                }
            }
        }
        let before = root.number("sized", "implicitWidth");
        assert!(root.invoke_text("changePadding", "", 23));
        support::settle();
        assert_eq!(root.number("sized", "leftPadding"), 23.0 + f64::from(border));
        let extra = 2.0 * (23.0 - f64::from(drawn.button_padding_inline));
        assert!((root.number("sized", "implicitWidth") - before - extra).abs() < 0.01);
        let icon_only = serde_json::json!({
            "caption": "", "icon": "qrc:/icons/hicolor/scalable/apps/emblem-information.svg",
            "enabled": true,
            "metrics": { "paddingInline": 23, "iconSize": drawn.button_icon_size }
        }).to_string();
        assert!(root.invoke_text("configure", &icon_only, 430));
        support::settle();
        assert_eq!(root.number("sized", "implicitWidth"), root.number("native", "implicitWidth"));
        assert!(root.invoke("restoreNative"));
        support::settle();
        assert_eq!(root.number("sized", "leftPadding"), original_padding);
        assert!(root.set_text("wrapper", "visible", "false"));
    }
}
