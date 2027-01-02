// SPDX-License-Identifier: GPL-3.0-or-later
//! The platform theme publishing another accent, seen through the application's own runtime: the
//! core follows the platform palette, resolves the accent in force again, and the window already
//! open is rebuilt with it, so its pictures paint that accent. (The accent published is
//! synthetic, non-teal and non-Breeze: no colour of the theme in force is named here, and following
//! it is accent-following evidence, not a palette constant.)

use super::reload::{open_on, open_on_mouse};
use crate::support;
use tessera_ui::SectionId;
use tessera_ui::accent::accent_in_force;

use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_qt::platform::shim;

/// Whether `window` draws the dark scheme.
fn dark(window: shim::Root) -> bool {
    window.text_of("preferences", "dark").as_deref() == Some("true")
}

/// The accent in force the core resolved for the scheme `window` draws.
fn in_force(window: shim::Root) -> [u8; 3] {
    accent_in_force(dark(window)).expect("the runtime follows the platform accent")
}

crate::support::qt_tests! {
fn an_open_window_repaints_its_diagrams_in_the_accent_the_theme_publishes() {
    let theme = shim::native_highlight();
    // Synthetic non-teal, non-Breeze highlight (rust orange), never the theme's own.
    let synthetic = (0xc2, 0x41, 0x0f);
    assert_ne!(theme, synthetic, "the theme accent must differ");
    let window = open_on_mouse();
    let diagram = "settings-row-mouse.swaps-windows-diagram";
    let geometry = tessera_ui::preferences::diagram::RowDiagram::SwapOnDrag.geometry();
    let old_drawn = DrawnValues::DEFAULT.with_accent_in_force();
    assert!(support::until(|| support::diagram::matches_shapes(window, diagram, &geometry, &old_drawn)), "the initial diagram is visible");
    let before = in_force(window);
    shim::set_highlight(synthetic);
    support::settle();
    let after = in_force(window);
    let new_drawn = DrawnValues::DEFAULT.with_accent_in_force();
    let followed = support::until(|| support::diagram::matches_accent(window, diagram, &geometry, &old_drawn, &new_drawn));
    shim::set_highlight(theme);
    support::settle();
    assert_ne!(before, after, "the core did not follow the published accent");
    assert!(followed, "the open window did not paint the new accent or kept the old one");
    assert_eq!(in_force(window), before, "the core did not return to the theme's accent");
    assert!(support::until(|| support::diagram::matches_accent(window, diagram, &geometry, &new_drawn, &old_drawn)), "the diagram did not return to the accent");
}

    /// The visible spacing artwork follows the theme's accent and restores it.
    fn an_open_window_repaints_the_spacing_preview_in_the_accent_the_theme_publishes() {
        let theme = shim::native_highlight();
        let (red, green, blue) = theme;
        let rotated = (green, blue, red);
        assert_ne!(theme, rotated, "the theme accent is not grey");
        let window = open_on(SectionId::Spacing);
        let image = "appearance-spacing-artwork";
        assert!(window.set_text(image, "reducedMotion", "true"));
        let settled = || support::picture::settled(window, image);
        assert!(support::until(settled));
        let width: f64 = window.text_of(image, "width").unwrap().parse().unwrap();
        let height: f64 = window.text_of(image, "height").unwrap().parse().unwrap();
        let pixel = || window.item_pixel(image, width * 0.25, height * 0.25).expect("spacing artwork paints");
        let before = pixel();
        shim::set_highlight(rotated);
        support::settle();
        let changed = support::until(|| settled() && pixel() != before);
        shim::set_highlight(theme);
        support::settle();
        assert!(changed, "the visible artwork did not follow the accent");
        assert!(support::until(|| settled() && pixel() == before), "the artwork did not restore the accent");
    }

    /// The live change the theme publishes: a window open already re-reads the roles its QML
    /// draws from, with no rebuild.
    fn an_open_window_rereads_the_theme_roles_without_a_rebuild() {
        let window = open_on_mouse();
        let (face, ink) = (shim::window_background(), shim::window_text());
        // The window is dark when the background role it reads is dark (HSL lightness below
        // one half, as Kirigami reports it).
        let dark = |(r, g, b): (u8, u8, u8)| {
            u16::from(r.max(g).max(b)) + u16::from(r.min(g).min(b)) < 255
        };
        assert_ne!(dark(face), dark(ink), "the theme's ink contrasts with its face");
        assert_eq!(
            window.text_of("preferences", "dark"),
            Some(dark(face).to_string()),
            "the window reads the background the theme published"
        );
        // Swapping the two roles flips the scheme the window draws.
        shim::set_window_background(ink);
        shim::set_window_text(face);
        support::settle();
        assert_eq!(
            window.text_of("preferences", "dark"),
            Some(dark(ink).to_string()),
            "the window did not re-read the roles the theme published"
        );
        shim::set_window_background(face);
        shim::set_window_text(ink);
        support::settle();
        assert_eq!(
            window.text_of("preferences", "dark"),
            Some(dark(face).to_string()),
            "the window did not return to the theme's roles"
        );
    }

    fn a_held_number_slider_repaints_both_parts_without_the_button_fill() {
        use tessera_ui::accent::{AccentPaint, parse_hex_rgb};
        use tessera_ui::color_scheme::SchemeChoice;
        use tessera_ui::plugin::{notify_accent, notify_scheme};

        let _window = open_on_mouse();
        notify_scheme(SchemeChoice::Dark);
        let directory = tempfile::tempdir().expect("the slider probe directory");
        let file = directory.path().join("HeldNumber.qml");
        std::fs::write(&file, r#"
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera
QQC2.ApplicationWindow {
    id: window
    objectName: "slider-probe"
    width: 550; height: 120; visible: true
    readonly property bool dark: true
    readonly property color card: Ui.surfaceBackground
    property var previousHost
    Component.onCompleted: { previousHost = Ui.host; Ui.host = window; Bus.attach(); }
    function restore() { Ui.host = previousHost; }
    NumberRow { objectName: "probe-number"; width: parent.width; label: "Spacing"; from: 0; to: 10; value: 5 }
}"#).expect("the slider probe is written");
        let probe = shim::load(&format!("file://{}", file.display())).expect("the slider probe loaded");
        let slider = "probe-number-slider";
        let read = |property: &str| probe.text_of(slider, property).expect(property);
        let ratio = |part: &str| read(part).parse::<f64>().expect(part);
        let painted = || {
            let y = ratio("height") / 2.0;
            let track = probe.item_pixel(slider, ratio("background.x") + 6.0, y).expect("track pixel");
            let knob = probe.item_pixel(slider, ratio("handle.x") + ratio("handle.width") / 2.0, y).expect("handle pixel");
            [track, knob]
        };
        support::settle();
        assert!(probe.point_at(slider, true));
        assert_eq!(read("pressed"), "true");
        let ground = parse_hex_rgb(&probe.text_of("slider-probe", "card").expect("card face")).expect("card RGB");
        let mut previous = None;
        for pick in [[0x35, 0x84, 0xe4], [0xaf, 0xff, 0x00]] {
            notify_accent(Some(pick));
            support::settle();
            assert_eq!(read("pressed"), "true", "the new palette ended the drag");
            let paint = AccentPaint::new(pick, true, ground);
            let [r, g, b] = paint.mark();
            assert_ne!(previous, Some([r, g, b]));
            assert_eq!(painted(), [[255, r, g, b]; 2], "track and knob must both redraw");
            previous = Some([r, g, b]);
            if pick[0] == 0x35 {
                assert_ne!(paint.mark(), paint.action(true).0, "the blue must distinguish the mark from the action");
            }
        }
        notify_accent(None);
        // The next test of this process starts from the scheme and the host it found.
        notify_scheme(SchemeChoice::System);
        probe.invoke("restore");
        probe.invoke("close");
    }

    fn a_long_free_colour_caption_stays_inside_the_button() {
        let window = open_on_mouse();
        let directory = tempfile::tempdir().expect("the button probe directory");
        let file = directory.path().join("NarrowButton.qml");
        std::fs::write(&file, r#"
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera
QQC2.ApplicationWindow {
    width: 470; height: 120; visible: true; color: "white"
    Component.onCompleted: Bus.attach()
    function descendant(item, matches) {
        for (const child of item.children) {
            if (child.visible && matches(child)) return child;
            const found = descendant(child, matches);
            if (found) return found;
        }
        return null;
    }
    // Read when it is called: a binding on `mapToItem` keeps its value when only the place changes.
    function measure() {
        const caption = descendant(narrow, item => item.text === narrow.text && item.contentWidth > 0 && item !== narrow.contentItem);
        narrow.captionBounds = narrow.captionColor = "missing";
        if (!caption)
            return;
        const at = caption.mapToItem(narrow, 0, 0);
        narrow.captionBounds = [at.x, at.y, caption.width, caption.height, caption.contentWidth].join(",");
        narrow.captionColor = String(caption.color);
    }
    Rectangle { objectName: "overflow-left"; x: 0; y: 36; width: 168; height: 50; color: "white"; z: -1 }
    Rectangle { objectName: "overflow-right"; x: 302; y: 36; width: 168; height: 50; color: "white"; z: -1 }
    ActionButton {
        objectName: "narrow-action"
        id: narrow
        property string captionBounds: "missing"
        property string captionColor: "missing"
        x: 168; y: 36; width: 134; height: 50
        primary: true
        text: "Apply the saved configuration to the selected windows and workspaces"
    }
}"#).expect("the button probe is written");
        let probe = shim::load(&format!("file://{}", file.display())).expect("the button probe loaded");
        for accent in [[0xaf, 0xff, 0x00], [0xff, 0xee, 0x55]] {
            tessera_ui::plugin::notify_accent(Some(accent));
            support::settle();
            probe.invoke("measure");
            eprintln!("narrow accent={accent:?} dark={} highlight={:?} ink={:?} font={:?} bounds={:?} caption={:?}",
                dark(window),
                probe.text_of("narrow-action", "palette.highlight"),
                probe.text_of("narrow-action", "palette.highlightedText"),
                probe.text_of("narrow-action", "font.family"),
                probe.item_rect("narrow-action"), probe.text_of("narrow-action", "captionBounds"));
            assert_eq!(probe.items_painting("narrow-action-fill", accent), Some(1), "the free-colour face is present");
            let painted = support::until(|| probe.items_painting("narrow-action-fill", [0, 0, 0]) == Some(1));
            probe.invoke("measure");
            assert!(painted, "the caption paints within the button: bounds={:?} color={:?} dark={}",
                probe.text_of("narrow-action", "captionBounds"),
                probe.text_of("narrow-action", "captionColor"), dark(window));
            assert_eq!(probe.items_painting("overflow-", [0, 0, 0]), Some(0), "the long caption paints beyond the button");
            tessera_ui::plugin::notify_accent(None);
            support::settle();
        }
        probe.invoke("close");
    }

    fn a_wide_free_colour_button_keeps_its_icon_next_to_its_caption() {
        use tessera_ui::plugin::notify_accent;

        let window = open_on_mouse();
        let directory = tempfile::tempdir().expect("the button probe directory");
        let file = directory.path().join("WideButton.qml");
        std::fs::write(&file, r##"
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera
QQC2.ApplicationWindow {
    width: 400; height: 160; visible: true
    Component.onCompleted: Bus.attach()

    function descendant(item, matches) {
        for (const child of item.children) {
            if (!child.visible)
                continue;
            if (matches(child))
                return child;
            const found = descendant(child, matches);
            if (found)
                return found;
        }
        return null;
    }

    // Read when it is called: a binding on `mapToItem` keeps its value when only the place changes.
    function measure() {
        const glyph = descendant(action, item => item.isMask && String(item.source) === action.icon.name);
        const caption = descendant(action, item => item.text === action.text && item.contentWidth > 0 && item !== action.contentItem);
        action.iconRight = -1;
        if (!glyph || !caption)
            return;
        const icon = glyph.mapToItem(action, 0, 0), label = caption.mapToItem(action, 0, 0);
        action.iconRight = icon.x + glyph.width;
        action.iconWidth = glyph.width;
        action.captionLeft = label.x + (caption.width - caption.contentWidth) / 2;
        action.glyphBounds = [icon.x, icon.y, glyph.width, glyph.height].join(",");
        action.captionBounds = [label.x, label.y, caption.width, caption.height, caption.contentWidth].join(",");
    }

    QQC2.Button {
        id: nativeButton
        x: 20; y: 20; width: 360; height: 50
        text: "Apply"
        icon.name: "emblem-warning"
        icon.source: "qrc:/icons/hicolor/scalable/apps/emblem-warning.svg"
        icon.color: "#ff00ff"
        Accessible.defaultButton: true
        Item { objectName: "native-icon-middle"; x: 120; width: 120; height: parent.height }
        Item { objectName: "native-icon-edge"; x: 0; width: 120; height: parent.height }
    }
    ActionButton {
        id: action
        objectName: "wide-action"
        x: nativeButton.x; y: 90; width: nativeButton.width; height: nativeButton.height
        primary: true
        text: nativeButton.text
        icon.name: nativeButton.icon.name
        property real iconRight: -1
        property real iconWidth: 0
        property real captionLeft: -1
        property string glyphBounds: "missing"
        property string captionBounds: "missing"
    }
}"##).expect("the button probe is written");
        let probe = shim::load(&format!("file://{}", file.display())).expect("the button probe loaded");
        for accent in [[0xaf, 0xff, 0x00], [0xff, 0xee, 0x55]] {
            notify_accent(Some(accent));
            support::settle();
            let read = |property| probe.text_of("wide-action", property).expect(property);
            let number = |property| read(property).parse::<f64>().expect(property);
            let native_icon = [255, 0, 255];
            let middle = probe.items_painting("native-icon-middle", native_icon);
            let edge = probe.items_painting("native-icon-edge", native_icon);
            support::until(|| {
                probe.invoke("measure");
                (120.0..240.0).contains(&number("iconRight"))
            });
            let (right, width, left) = (number("iconRight"), number("iconWidth"), number("captionLeft"));
            eprintln!("wide accent={accent:?} dark={} highlight={:?} ink={:?} font={:?} bounds={:?} icon={:?} caption={:?} icon_right={right} icon_width={width} caption_left={left}",
                dark(window),
                probe.text_of("wide-action", "palette.highlight"),
                probe.text_of("wide-action", "palette.highlightedText"),
                probe.text_of("wide-action", "font.family"),
                probe.item_rect("wide-action"), probe.text_of("wide-action", "glyphBounds"), probe.text_of("wide-action", "captionBounds"));
            assert_eq!((middle, edge), (Some(1), Some(0)), "the native button paints its icon near the centre, not at the edge");
            assert!((120.0..240.0).contains(&right), "the free-colour icon ends outside the native button's middle third at {right}");
            assert!(width > 0.0 && (0.0..=width).contains(&(left - right)), "the icon ends at {right} and the caption starts at {left}, with an icon width of {width}");
            notify_accent(None);
            support::settle();
        }
        probe.invoke("close");
    }
    fn a_chosen_combo_value_keeps_its_readable_ink_on_palette_change() {
        use tessera_ui::accent::parse_hex_rgb;
        use tessera_ui::color_scheme::SchemeChoice;
        use tessera_ui::plugin::{notify_accent, notify_scheme};

        let _window = open_on_mouse();
        notify_scheme(SchemeChoice::Dark);
        let directory = tempfile::tempdir().expect("the choice probe directory");
        let file = directory.path().join("ChosenValue.qml");
        std::fs::write(&file, r#"
import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera
QQC2.ApplicationWindow {
    id: frame
    width: 420; height: 120; visible: true
    readonly property bool dark: true
    property var previousHost
    Component.onCompleted: { previousHost = Ui.host; Ui.host = frame; Bus.attach(); }
    function restore() { Ui.host = previousHost; }
    readonly property color nativeField: view.Kirigami.Theme.backgroundColor
    readonly property color nativeInk: view.Kirigami.Theme.textColor
    Item {
        id: view
        Kirigami.Theme.inherit: false
        Kirigami.Theme.colorSet: Kirigami.Theme.View
    }
    ChoiceBox {
        objectName: "chosen-value"
        x: 20; y: 36; width: 350
        model: ["Each display", "Selected workspace"]
        selected: 1
    }
}"#).expect("the choice probe is written");
        let probe = shim::load(&format!("file://{}", file.display())).expect("the choice probe loaded");
        let name = "chosen-value";
        let read = |role| probe.text_of(name, role).expect(role);
        support::settle();
        let expected_face = probe.text_of("", "nativeField").expect("theme field face");
        let expected_ink = probe.text_of("", "nativeInk").expect("theme field ink");
        let fill = parse_hex_rgb(&expected_face).expect("Button");
        let ink = parse_hex_rgb(&expected_ink).expect("ButtonText");
        let system_pair = (read("palette.button"), read("palette.buttonText"));
        notify_accent(Some([0xaf, 0xff, 0x00]));
        support::settle();
        let free_face = read("palette.button");
        let displayed = read("displayText");
        let selection_ink = read("palette.highlightedText");
        let caption_painted = probe.items_painting(name, ink);
        notify_accent(None);
        notify_scheme(SchemeChoice::System);
        probe.invoke("restore");
        probe.invoke("close");
        assert_eq!(system_pair, (expected_face.clone(), expected_ink), "the dark field uses the theme's View pair");
        assert_eq!(free_face, expected_face, "a free accent leaves the unselected field face alone");
        assert!(tessera_ui::wcag::contrast_ratio(ink.map(f64::from), fill.map(f64::from)) >= 4.5);
        assert_eq!(displayed, "Selected workspace");
        assert_ne!(selection_ink, tessera_ui::accent::to_hex(ink));
        assert_eq!(caption_painted, Some(1), "the chosen caption did not paint in the readable field ink");
    }

    fn system_and_free_accents_keep_the_appropriate_native_palette_roles() {
        use std::fs;
        use tessera_ui::accent::{AccentPaint, to_hex};
        use tessera_ui::color_scheme::SchemeChoice;
        use tessera_ui::plugin::{notify_accent, notify_scheme};

        let _window = open_on_mouse();
        let directory = tempfile::tempdir().expect("the palette probe directory");
        let qml = directory.path().join("PaletteProbe.qml");
        fs::write(&qml, r#"
import QtQuick
import QtQuick.Controls as QQC2
QQC2.ApplicationWindow {
    objectName: "sample"
    readonly property color selection: palette.active.highlight
    readonly property color selectionText: palette.active.highlightedText
    readonly property color buttonFace: palette.active.button
    readonly property color buttonInk: palette.active.buttonText
}"#).expect("the palette probe is written");
        let sample = shim::load(&format!("file://{}", qml.display())).expect("the palette probe loaded");
        let read = || ["selection", "selectionText", "buttonFace", "buttonInk"]
            .map(|role| sample.text_of("sample", role).expect(role));
        let free = [0xaf, 0xff, 0x00];
        for (scheme, dark) in [(SchemeChoice::Light, false), (SchemeChoice::Dark, true)] {
            notify_scheme(scheme);
            support::settle();
            shim::restore_native_accent();
            support::settle();
            let mut native = read();

            // This blue is distinct from its labelled action fill.
            let blue = [0x35, 0x84, 0xe4];
            shim::set_highlight((blue[0], blue[1], blue[2]));
            support::settle();
            native[0] = to_hex(blue);
            assert_eq!(read(), native, "{scheme:?}: changing the native accent");

            notify_accent(Some(free));
            support::settle();
            let (r, g, b) = shim::window_background();
            let (fill, ink) = AccentPaint::new(free, dark, [r, g, b]).action(true);
            assert_eq!(read(), [to_hex(fill), to_hex(ink), native[2].clone(), native[3].clone()], "{scheme:?}: free colour");

            notify_accent(None);
            support::settle();
            assert_eq!(read(), native, "{scheme:?}: return to system");
        }
    }
}
