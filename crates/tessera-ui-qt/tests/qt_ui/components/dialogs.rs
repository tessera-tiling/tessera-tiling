// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use crate::support::fixtures::{KEY_ESCAPE, OpenWindow, Probe};
use tessera_ui::view_model::UiModel;
use tessera_ui::{SectionId, ShortcutAction, ShortcutCollisionRow};

use super::common::{ABOUT_URL, a_summary, open_panel};
use crate::support::fixtures::QmlProbe;

/// A dialog is open and settled, its parent is the window's overlay (an item as big as the
/// window: its x and y are then the window's), and its box lies inside the window.
fn assert_dialog_inside_window(open: &OpenWindow, dialog: &str, how: &str) {
    let n = |property: &str| open.text(dialog, property).parse::<f64>().unwrap();
    assert!(
        support::until(
            || open.text(dialog, "visible") == "true" && (n("opacity") - 1.0).abs() < f64::EPSILON
        ),
        "{how}: the dialog did not open"
    );
    support::settle();
    let window = |property: &str| open.text("preferences", property).parse::<f64>().unwrap();
    let (window_w, window_h) = (window("width"), window("height"));
    let (parent_w, parent_h) = (n("parent.width"), n("parent.height"));
    assert!(
        (parent_w - window_w).abs() < 1.0 && (parent_h - window_h).abs() < 1.0,
        "{how}: the dialog is placed in an item of {parent_w}x{parent_h}, not in the \
         {window_w}x{window_h} window"
    );
    let (x, y) = (n("contentItem.parent.x"), n("contentItem.parent.y"));
    let (w, h) = (
        n("contentItem.parent.width"),
        n("contentItem.parent.height"),
    );
    assert!(w > 0.0 && h > 0.0, "{how}: the dialog has no size: {w}x{h}");
    assert!(
        x >= 0.0 && y >= 0.0 && x + w <= window_w && y + h <= window_h,
        "{how}: the dialog ({x}, {y}) {w}x{h} is not inside the {window_w}x{window_h} window"
    );
}

/// The questions of `tests/qml/QuestionOrder.qml`, each over the node the core would declare.
/// The probe is kept so its file lives as long as the window.
fn open_question_order() -> (QmlProbe, OpenWindow) {
    let probe = QmlProbe::write_file(
        "QuestionOrder.qml",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/qml/QuestionOrder.qml"
        )),
    );
    let open = OpenWindow::builder().locale("en").open_at(&probe.url);
    (probe, open)
}

/// A question and a sheet over nodes that declare (or leave out) where they sit and where the
/// buttons of the question go: `placed-*` carry the declaration the core makes, `bare-*` none.
const PLACEMENT_QML: &str = r#"
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    objectName: "preferences"
    width: 800
    height: 600
    visible: true

    function askNode(key, anchor, buttons, wrapAt) {
        return {
            id: "window/question:" + key, name: "question", key: key, kind: "Question",
            text: "Delete it?", failure: false, defaultButton: "cancel",
            anchor: anchor, buttons: buttons,
            dialog: { modal: true, resizable: false, escape: "cancel" },
            children: [
                { id: "body", name: "body", kind: "Note", wrapAt: wrapAt,
                  text: wrapAt ? "A very long body that would run wide if nothing wrapped it. ".repeat(12) : "Body" },
                { id: "cancel", name: "cancel", kind: "Button", text: "Keep" },
                { id: "confirm", name: "confirm", kind: "Button", text: "Delete" }
            ]
        };
    }

    function sheetNode(anchor) {
        return {
            id: "window/sheet:s", name: "sheet", key: "s", kind: "Sheet", text: "Sheet",
            anchor: anchor, dialog: { modal: true, resizable: false, escape: "close" },
            defaultButton: "close",
            children: [{ id: "close", name: "close", kind: "Button", text: "Close" }]
        };
    }

    // How far the buttons of the two questions stand from each edge of their dialog, once
    // `measure` runs.
    QtObject {
        id: gaps
        objectName: "gaps"

        property real endLeading: -1
        property real endTrailing: -1
        property real startLeading: -1
        property real startTrailing: -1
        property real bodyWidth: -1
        readonly property real declared: Ui.measure("descriptionchars") * Translation.values.measureCharPx

        function find(item) {
            if (item.text !== undefined && String(item.text).startsWith("A very long body"))
                return item;
            for (const child of item.children) {
                const hit = find(child);
                if (hit)
                    return hit;
            }
            return null;
        }

        function measureBody() {
            bodyWidth = find(wrapAsk.contentItem).width;
        }

        function measure() {
            // The box the popup draws is the parent of its content: the dialog itself reports
            // no position over the overlay.
            const edge = (dialog, index) => {
                const box = dialog.contentItem.parent;
                const button = dialog.customFooterButton(dialog.footerActions.objectAt(index));
                const left = button.mapToItem(box, 0, 0).x;
                return { left: left, right: box.width - (left + button.width) };
            };
            endLeading = edge(endAsk, 0).left;
            endTrailing = edge(endAsk, 1).right;
            startLeading = edge(startAsk, 0).left;
            startTrailing = edge(startAsk, 1).right;
        }
    }

    QuestionPrompt {
        id: endAsk
        objectName: "placed-end"
        actionPrefix: "placed-end"
        question: askNode("a", { kind: "center" }, "end")
    }
    QuestionPrompt {
        id: wrapAsk
        objectName: "wrapped"
        actionPrefix: "wrapped"
        question: askNode("w", { kind: "center" }, "end", "descriptionchars")
    }
    QuestionPrompt {
        id: startAsk
        objectName: "placed-start"
        actionPrefix: "placed-start"
        question: askNode("b", { kind: "center" }, "start")
    }
    QuestionPrompt {
        objectName: "bare-question"
        actionPrefix: "bare-question"
        question: askNode("c", null, null)
    }
    OverlaySheet {
        objectName: "placed-sheet"
        node: sheetNode({ kind: "center" })
        onOpened: contentItem.parent.objectName = "placed-sheet-box"
    }
    OverlaySheet {
        objectName: "bare-sheet"
        node: sheetNode(null)
    }
}
"#;

fn open_placement() -> (QmlProbe, OpenWindow) {
    let probe = QmlProbe::write_file("Placement.qml", PLACEMENT_QML);
    let open = OpenWindow::builder().locale("en").open_at(&probe.url);
    (probe, open)
}

/// Opens `dialog` and waits until it is open and settled.
fn open_settled(open: &OpenWindow, dialog: &str) {
    assert!(open.root.emit(dialog, "open"), "{dialog} opens");
    assert!(
        support::until(|| open.text(dialog, "opened") == "true"),
        "{dialog} did not open"
    );
    support::settle();
}

crate::support::qt_tests! {
    fn the_reset_button_asks_before_it_sends_the_reset_change() {
        let panel = open_panel(ABOUT_URL, UiModel::for_locale("en").preferences);
        // The button is in the recovery fold, which has no body while it is closed.
        panel.click("diag-recovery");
        assert_eq!(
            panel.text("diag-reset-layouts", "text"),
            panel.state.text("ui-button-reset-layouts")
        );
        assert_eq!(panel.text("about-page", "resetAsked"), "false");
        // The button only asks; cancelling (or closing) the question restores nothing.
        panel.click("diag-reset-layouts");
        assert_eq!(
            panel.text("about-page", "resetAsked"),
            "true",
            "the button did not ask"
        );
        assert_eq!(
            panel.text("diag-reset-prompt", "title"),
            panel.state.text("ui-reset-layouts-confirm-title")
        );
        assert_eq!(
            panel.text("diag-reset-confirm", "text"),
            panel.state.text("ui-reset-layouts-confirm")
        );
        assert_eq!(
            panel.text("diag-reset-cancel", "text"),
            panel.state.text("ui-reset-layouts-cancel")
        );
        assert!(panel.changes.borrow().is_empty(), "asking restored layouts");
        panel.root.emit("diag-reset-cancel", "triggered");
        support::settle();
        assert_eq!(panel.text("about-page", "resetAsked"), "false");
        assert!(panel.changes.borrow().is_empty(), "cancel restored layouts");
        // A confirm with no question open is a stray call.
        panel.root.emit("diag-reset-confirm", "triggered");
        support::settle();
        assert!(
            panel.changes.borrow().is_empty(),
            "a stray confirm restored"
        );
        // Only the confirm action restores, once.
        panel.click("diag-reset-layouts");
        panel.root.emit("diag-reset-confirm", "triggered");
        support::settle();
        assert_eq!(panel.text("about-page", "resetAsked"), "false");
        assert_eq!(
            *panel.changes.borrow(),
            [tessera_ui::preferences::PreferencesChange::ResetLayouts]
        );
    }

    /// The restore question is a modal over the whole window, however it is asked: its box
    /// lies inside the window, so the title and both buttons can be read and answered.
    /// (Kirigami centers a dialog in its parent, and only a Kirigami application window
    /// re-parents it to the overlay: under this plain window the page column would be the
    /// parent, as tall as the page.)
    fn the_reset_question_lies_inside_the_window() {
        for (how, tray) in [("the tray's item", true), ("the page's button", false)] {
            // However tall the page is (a snapshot and sixty shortcut conflicts: several
            // windows high), the question is placed in the window, not in the page.
            let open = OpenWindow::builder()
                .edit(|model| {
                    model.debug.diagnostic_summary = Some(a_summary(model, 1, Vec::new()));
                    for _ in 0..60 {
                        model.shortcuts.collisions.push(ShortcutCollisionRow {
                            command: ShortcutAction::CycleLayoutForward.action_id().into(),
                            accelerator: "<Super>space".to_owned(),
                            owner: "org.example.Owner".to_owned(),
                        });
                    }
                })
                .open();
            let page = i32::try_from(open.show(SectionId::About)).unwrap();
            if tray {
                // What the runtime does: the window just shown, the question asked at once.
                assert!(open.root.invoke_text("selectSection", "", page));
                tessera_ui_qt::platform::bridge::app()
                    .expect("the window's controller")
                    .post(tessera_ui::preferences::window_controller::WindowInput::Ask {
                        request: tessera_ui::preferences::pages::dialogs::DialogRequest::ResetLayouts,
                        focus_return: None,
                    });
            } else {
                // The button is the recovery fold's: its node exists once the fold is open.
                assert!(open.root.emit("diag-recovery", "clicked"));
                support::settle();
                assert!(open.root.emit("diag-reset-layouts", "clicked"));
            }
            assert_dialog_inside_window(&open, "diag-reset-prompt", how);
        }
    }

    /// The consent question of the GNOME extension is a modal over the whole window, not over
    /// the small panel that asks it (same cause as the reset question: a plain application
    /// window does not re-parent a Kirigami dialog).
    fn the_integration_question_lies_inside_the_window() {
        let open = OpenWindow::builder()
            .edit(|model| {
                model.debug.integration = Some(tessera_ui::IntegrationHandle::new(
                    tessera_ui_test_support::test_support::FakeIntegration::new(
                        tessera_ui::IntegrationState::Absent,
                    ),
                ));
            })
            .open();
        open.show(SectionId::About);
        assert!(open.root.emit("about-integration-install", "clicked"));
        assert_dialog_inside_window(&open, "about-consent", "the install question");
    }

    /// A question draws its buttons in the order its node lists them, and the button its node
    /// names is the default: the page holds no order and no id of its own. The same prompt over a question
    /// whose node lists `confirm` first draws `confirm` first.
    fn a_question_follows_the_order_of_its_node() {
        let probe = QmlProbe::write_file(
            "QuestionOrder.qml",
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/QuestionOrder.qml")),
        );
        let open = OpenWindow::builder().locale("en").open_at(&probe.url);
        for ask in ["ask-ordered", "ask-swapped"] {
            assert!(open.root.emit(ask, "open"), "{ask} opens");
        }
        assert!(support::until(|| open.text("ask-ordered", "opened") == "true"
            && open.text("ask-swapped", "opened") == "true"));
        support::settle();
        let x = |ask: &str, name: &str| {
            open.text(&format!("{ask}-{name}-button"), "x").parse::<f64>().unwrap()
        };
        assert!(x("ask-ordered", "cancel") < x("ask-ordered", "confirm"));
        assert!(x("ask-swapped", "confirm") < x("ask-swapped", "cancel"));
        // The default is the button the node names (cancel), wherever it stands in the order.
        assert!(open.root.invoke("sampleDefaults"));
        assert_eq!(open.text("preferences", "sampledDefaults"), "cancel,cancel");
        // The title and the text of every button come from the node.
        assert_eq!(open.text("ask-ordered", "title"), "Delete it?");
        assert_eq!(open.text("ask-ordered-confirm", "text"), "Delete");
        // The destructive button takes the theme's negative role, even when the theme's roles match.
        for group in ["active", "inactive"] {
            assert_eq!(
                open.text("ask-ordered-confirm-button", &format!("palette.{group}.buttonText")),
                open.text("preferences", "danger"),
                "{group}"
            );
        }
        // The node declares no symbol for its buttons, so no icon is drawn.
        assert_eq!(open.text("ask-ordered-confirm", "icon.name"), "");
        assert_eq!(open.text("ask-swapped-confirm", "icon.name"), "");
        // A button answers with its own name; the page maps it to the node.
        assert!(open.root.emit("ask-ordered-confirm", "triggered"));
        assert_eq!(open.text("log", "text"), "ask-ordered:confirm");
    }

    /// Closing a question any other way answers the button its node declares for Escape
    /// (`dialog.escape`), not a name the prompt knows: a question whose refusal is called `keep`
    /// is answered `keep`.
    fn closing_a_question_answers_the_escape_button_its_node_declares() {
        let (_probe, open) = open_question_order();
        assert!(open.root.emit("ask-renamed", "open"), "ask-renamed opens");
        assert!(support::until(|| open.text("ask-renamed", "opened") == "true"));
        assert!(open.root.emit("ask-renamed", "close"), "ask-renamed closes");
        assert!(support::until(|| open.text("log", "text") == "ask-renamed:keep"));
    }

    /// A question for which the core declares no Escape answers no button when it is closed: the
    /// prompt does not fall back to the default button.
    fn a_question_without_a_declared_escape_answers_no_button() {
        let (_probe, open) = open_question_order();
        assert!(open.root.emit("ask-silent", "open"), "ask-silent opens");
        assert!(support::until(|| open.text("ask-silent", "opened") == "true"));
        assert!(open.root.emit("ask-silent", "close"), "ask-silent closes");
        assert!(support::until(|| open.text("log", "text") == "ask-silent:"));
    }

    /// Escape closes a question only when its node declares an Escape button (`dialog.escape`).
    fn a_question_closes_on_escape_only_when_its_node_declares_one() {
        let (_probe, open) = open_question_order();
        let policy = |ask: &str| open.text(ask, "closePolicy");
        assert_eq!(policy("ask-renamed"), "CloseOnEscape", "a declared Escape closes");
        assert_eq!(policy("ask-silent"), "NoAutoClose", "no declared Escape never closes");

        open_settled(&open, "ask-renamed");
        assert!(open.root.press_key("", KEY_ESCAPE, 0, ""));
        assert!(
            support::until(|| open.text("ask-renamed", "opened") == "false"),
            "Escape left ask-renamed open"
        );
        assert!(support::until(|| open.text("log", "text") == "ask-renamed:keep"));

        open_settled(&open, "ask-silent");
        assert!(open.root.press_key("", KEY_ESCAPE, 0, ""));
        support::settle();
        assert_eq!(
            open.text("ask-silent", "opened"),
            "true",
            "Escape closed ask-silent without dialog.escape"
        );
        assert_eq!(
            open.text("log", "text"),
            "ask-renamed:keep",
            "Escape answered ask-silent"
        );
    }

    /// Whether a question blocks the window is what its node declares, not a rule of the prompt.
    fn a_question_is_modal_when_its_node_declares_it() {
        let (_probe, open) = open_question_order();
        for ask in ["ask-ordered", "ask-modeless"] {
            assert!(open.root.emit(ask, "open"), "{ask} opens");
        }
        assert!(support::until(|| open.text("ask-ordered", "opened") == "true"
            && open.text("ask-modeless", "opened") == "true"));
        assert_eq!(open.text("ask-ordered", "modal"), "true");
        assert_eq!(open.text("ask-modeless", "modal"), "false");
    }
    /// A question or a sheet sits where its node's `anchor` says: the centre of the window for
    /// `center`; a node that declares none gets no placement rule of the QML's own.
    fn a_dialog_sits_where_its_node_anchors_it() {
        let (_probe, open) = crate::qml_diagnostics::without_qml_diagnostics(
            &[
                ("QML QuestionPrompt:", "Binding loop detected"),
                ("org/kde/kirigami/dialogs/Dialog.qml:", "Binding loop detected"),
                ("OverlaySheet.qml:", "must be attached"),
                ("QML OverlaySheet:", "Binding loop detected"),
            ],
            || {
                let (_probe, open) = open_placement();
                for dialog in ["placed-end", "bare-question", "wrapped", "placed-sheet", "bare-sheet"] {
                    open_settled(&open, dialog);
                }
                (_probe, open)
            },
        );
        assert_eq!(open.root.accessible_name("placed-sheet-box").as_deref(), Some("Sheet"));
        for dialog in ["placed-end", "placed-sheet"] {
            let at = |property: &str| open.number(dialog, &format!("contentItem.parent.{property}"));
            let (x, y, w, h) = (at("x"), at("y"), at("width"), at("height"));
            assert!(
                (x - (800.0 - w) / 2.0).abs() <= 1.0 && (y - (600.0 - h) / 2.0).abs() <= 1.0,
                "{dialog} ({x}, {y}) {w}x{h} is not at the centre of the 800x600 window"
            );
        }
        for dialog in ["bare-question", "bare-sheet"] {
            let at = |property: &str| open.number(dialog, &format!("contentItem.parent.{property}"));
            let (x, y) = (at("x"), at("y"));
            assert!(
                x.abs() < 1.0 && y.abs() < 1.0,
                "{dialog} declares no anchor but sits at ({x}, {y})"
            );
        }
    }

    /// The buttons of a question share one line at the end the node's `buttons` names.
    fn a_question_lines_up_its_buttons_at_the_end_its_node_names() {
        let (_probe, open) = open_placement();
        for dialog in ["placed-end", "placed-start"] {
            open_settled(&open, dialog);
        }
        assert!(open.root.emit("gaps", "measure"));
        let gap = |property: &str| open.number("gaps", property);
        // The same two buttons: pushed to the right edge by `end`, to the left one by `start`.
        assert!(
            gap("endTrailing") < gap("startTrailing") && gap("startLeading") < gap("endLeading"),
            "end: {} from the left, {} from the right; start: {} from the left, {} from the right",
            gap("endLeading"),
            gap("endTrailing"),
            gap("startLeading"),
            gap("startTrailing")
        );
    }

    /// The body of a question wraps at the measure its node declares, not at the dialog's own width.
    fn a_question_body_wraps_at_the_measure_its_node_declares() {
        let (_probe, open) = open_placement();
        open_settled(&open, "wrapped");
        assert!(open.root.emit("gaps", "measureBody"));
        let (width, declared) = (open.number("gaps", "bodyWidth"), open.number("gaps", "declared"));
        assert!(declared > 0.0, "the core's measure resolves to {declared}");
        assert!(
            (width - declared).abs() < 1.0,
            "the body is {width} wide, the node declares {declared}"
        );
    }
}
