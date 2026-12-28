// SPDX-License-Identifier: GPL-3.0-or-later
//! The dark Section selector and Copy button wear the prototype ring and face; the light ones
//! keep the style's own face.

use crate::support::fixtures::{Probe, QmlProbe};
use tessera_ui_qt::platform::shim;

/// A `#rrggbb` or `#aarrggbb` colour as three channels.
fn rgb(color: &str) -> [f64; 3] {
    let hex = color.strip_prefix('#').unwrap_or(color);
    let hex = match hex.len() {
        6 => hex.to_owned(),
        8 => hex[2..].to_owned(),
        _ => panic!("{color} is not a colour"),
    };
    std::array::from_fn(|i| {
        u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).expect("two hex digits") as f64 / 255.0
    })
}

/// The dark window: the real `ChoiceBox` and a copy-style button with the very `palette.button`
/// and ring `SettingsCell` draws (`id: copyButton` names it, as there), plus the
/// `face` and `line` the prototype tokens say the ring and field are, `themeFace`, the style's
/// own face beside the button, and `viewFace`, the theme's own in the selector's colour set.
const PROBE: &str = "import QtQuick\nimport QtQuick.Controls as QQC2\nimport org.kde.kirigami as Kirigami\nimport app.tesseratiling.tessera\n\
     QQC2.ApplicationWindow {\n objectName: \"wrapper\"\n width: 640\n height: 200\n \
     visible: true\n property int forceDark: 1\n readonly property bool dark: true\n \
     readonly property color face: Ui.surfaceDark\n \
     readonly property color themeFace: Kirigami.Theme.backgroundColor\n \
     readonly property color line: Ui.outline(true, Translation.opacityOutline)\n \
     Item {\n objectName: \"views\"\n Kirigami.Theme.inherit: false\n \
     Kirigami.Theme.colorSet: Kirigami.Theme.View\n \
     readonly property color viewFace: Kirigami.Theme.backgroundColor\n}\n \
     ChoiceBox {\n objectName: \"choice\"\n model: [\"Section A\", \"Section B\"]\n}\n \
     QQC2.Button {\n id: copyButton\n objectName: \"copy\"\n text: \"Copy\"\n \
     readonly property bool darkish: !!(QQC2.ApplicationWindow.window && QQC2.ApplicationWindow.window.dark)\n \
     readonly property color copyFace: copyButton.down ? Ui.controlPressedDark : copyButton.hovered ? Ui.controlHoverDark : Ui.surfaceDark\n \
     palette.button: darkish ? copyFace : Kirigami.Theme.backgroundColor\n \
     PrototypeOutline {\n id: copyOutline\n parent: copyButton\n}\n \
     readonly property Item ring: copyOutline\n}\n}\n";

/// The same window in light: the ring hides and the style keeps its own face.
fn light_source() -> String {
    PROBE
        .replace("property int forceDark: 1", "property int forceDark: 0")
        .replace(
            "readonly property bool dark: true",
            "readonly property bool dark: false",
        )
}

/// The probe of `source`: loaded by the shared engine alone (the skin needs no session), with
/// Qt's own words when it does not load. The probe holds its own source file until it drops.
fn open_probe(name: &str, source: &str) -> (QmlProbe, shim::Root) {
    let probe = QmlProbe::write_file(name, source);
    let open = shim::load_with(&probe.url, &[])
        .unwrap_or_else(|error| panic!("{} does not load: {error}", probe.url));
    crate::support::settle();
    (probe, open)
}

/// The dark Section selector and Copy button draw the prototype ring on the prototype field:
///
/// the ring shows, 1 px, the prototype line, the style face the prototype field, and the ring
/// fills the control it belongs to.
fn check_dark() {
    let (_probe, open) = open_probe("DarkFill.qml", PROBE);
    let face = rgb(&open.text("wrapper", "face"));
    let line = rgb(&open.text("wrapper", "line"));
    for control in ["choice", "copy"] {
        assert!(
            open.number(control, "width") > 0.0,
            "{control}: the control has no size to ring"
        );
        assert_eq!(
            open.text(control, "ring.visible"),
            "true",
            "{control}: the ring shows on a dark window"
        );
        assert_eq!(
            open.number(control, "ring.border.width"),
            1.0,
            "{control}: the ring is the 1 px prototype hairline"
        );
        assert_eq!(
            rgb(&open.text(control, "ring.border.color")),
            line,
            "{control}: the ring is the prototype line"
        );
        let expected = if control == "choice" {
            rgb(&open.text("views", "viewFace"))
        } else {
            face
        };
        assert_eq!(
            rgb(&open.text(control, "palette.button")),
            expected,
            "{control}: the field uses its assigned face"
        );
        assert_eq!(
            open.number(control, "ring.width"),
            open.number(control, "width"),
            "{control}: the ring fills the control"
        );
        assert_eq!(
            open.number(control, "ring.x"),
            0.0,
            "{control}: the ring sits on the control's edges"
        );
    }
}

/// The light Section selector and Copy button are the style's own: no ring, and the face the
/// style's own theme gives.
fn check_light() {
    let (_probe, open) = open_probe("DarkFillLight.qml", &light_source());
    // Each light face is the theme's own where the control stands: the selector reads its
    // colour set (View), the button inherits the window's.
    let faces = [
        ("choice", rgb(&open.text("views", "viewFace"))),
        ("copy", rgb(&open.text("wrapper", "themeFace"))),
    ];
    for (control, face) in faces {
        assert_eq!(
            open.text(control, "ring.visible"),
            "false",
            "{control}: no ring on a light window"
        );
        assert_eq!(
            rgb(&open.text(control, "palette.button")),
            face,
            "{control}: the light face is the style's own, the theme's"
        );
    }
}

crate::support::qt_tests! {
    /// The dark Section selector and Copy button wear the prototype ring on the prototype
    /// field, and the ring fills the control.
    fn the_dark_section_selector_and_copy_button_wear_the_prototype_ring_and_face() {
        check_dark();
    }

    /// The light Section selector and Copy button keep the style's own face: no ring, and the
    /// face of the style's own theme.
    fn the_light_section_selector_and_copy_button_keep_the_style_face() {
        check_light();
    }
}
