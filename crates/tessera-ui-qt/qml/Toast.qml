// SPDX-License-Identifier: GPL-3.0-or-later
// A notice that floats at the foot of the window for a few seconds ("Saved.", a removed rule
// with its Undo, a failed save). It never takes the focus; Tab reaches its Undo button.
// The fill, the ink, the measures and the time it stays are the ones `tessera-ui` declares:
// `StyleCatalog.toastStyle` asks the core for them. What the notice says is the core's Toast node: the
// window hands over the node it read (its text, its level, the action it carries), so this file
// draws a notice and decides no wording of its own.
import QtQuick
import org.kde.kirigami as Kirigami
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import app.tesseratiling.tessera

QQC2.Control {
    id: root

    // The Toast node the window hands over: its text, the text of its action ("" offers none),
    // and whether it reports a failure.
    property var notice: null

    // What the core declares for this notice: its fill, its ink, its measures and the time it
    // stays (five seconds, nine with an action).
    readonly property var drawn: JSON.parse(StyleCatalog.toastStyle(root.error, root.undoText !== ""))
    // Whether the window draws a dark theme: the toast takes the colours of the scheme it is
    // drawn in.

    readonly property string message: root.notice ? (root.notice.text ?? "") : ""
    readonly property string undoText: root.notice ? (root.notice.undo ?? "") : ""
    readonly property bool error: !!(root.notice && root.notice.failure)
    property string undoName: "toast-undo"
    // What the Undo button runs: the window's answer to the action of the node, when it has one.
    property var undoAction: null
    // The identity the core gave a page's own notice, -1 for a notice of the window. The core
    // times both: the window toast leaves with `hideWindowToast`, a page notice when its node
    // leaves the page (`closePageToast`).
    property double pageId: -1

    // Shows the notice `notice`, replacing the one on screen.
    function open() {
        root.visible = true;
    }

    function close() {
        root.visible = false;
    }

    function show(notice, undoAction, undoName, pageId) {
        root.notice = notice;
        root.undoAction = undoAction || null;
        root.undoName = undoName || "toast-undo";
        root.pageId = pageId === undefined || pageId === null ? -1 : pageId;
        const alreadyHeld = root.held;
        root.open();
        // Replacing a held notice leaves the focus and hover unchanged.
        if (alreadyHeld && root.held && root.pageId < 0 && notice.undoId)
            Bus.history("hold", notice.undoId, true);
        // The notice never takes the focus, so a screen reader hears it only when it is announced.
        Accessible.announce(notice.spoken || root.message, root.error ? Accessible.Assertive : Accessible.Polite);
    }

    function hideWindowToast() {
        if (root.pageId < 0)
            root.close();
    }

    function closePageToast() {
        if (root.pageId >= 0)
            root.close();
    }

    objectName: "toast"
    visible: false
    z: 100
    // Where the core's Toast node anchors it (`anchor`, as the style catalog hands it): centred
    // across, against the foot of the window, the distance the node gives. A node that
    // declares no anchor gets no placement rule here.
    readonly property var anchor: root.drawn.anchor ?? null
    readonly property bool atFoot: !!root.anchor && root.anchor.kind === "bottomcenter"
    x: root.atFoot ? Math.round((parent.width - width) / 2) : 0
    y: root.atFoot ? parent.height - height - root.anchor.gap : 0
    Component.onCompleted: if (!root.anchor)
        console.warn("Toast: the core declares no anchor for the toast")
    leftPadding: root.drawn.paddingStart
    rightPadding: root.drawn.paddingEnd
    topPadding: root.drawn.paddingBlock
    bottomPadding: root.drawn.paddingBlock

    // `.toast`: no outline, a soft shadow below (`box-shadow: 0 10px 30px #0006`).
    background: Kirigami.ShadowedRectangle {
        objectName: "toast-background"

        color: root.drawn.background[root.dark ? "dark" : "light"]
        radius: root.drawn.radius
        shadow.size: root.drawn.shadowBlur
        shadow.yOffset: root.drawn.shadowOffsetY
        shadow.color: root.drawn.shadowColor
    }

    contentItem: RowLayout {
        spacing: root.drawn.gap

        QQC2.Label {
            textFormat: Text.PlainText
            objectName: "toast-message"
            text: root.message
            color: root.drawn.ink[root.dark ? "dark" : "light"]
            wrapMode: Text.Wrap
            // `.toast { font-size: .93em }` at `line-height: 1.45` (`Text::Note`), in pixels as
            // `Translation.values.textTitle` does it: points * 4/3.
            font.pointSize: Translation.fontPointSizeBody * 0.93
            lineHeight: Math.round(font.pointSize * 4 / 3 * 1.45)
            lineHeightMode: Text.FixedHeight
            Layout.maximumWidth: Translation.values.measureToastMaxWidth
            Accessible.role: Accessible.StatusBar
            Accessible.name: text
        }

        QQC2.Button {
            id: undoButton

            objectName: root.undoName
            visible: root.undoText !== ""
            activeFocusOnTab: root.undoText !== ""
            text: root.undoText
            onClicked: {
                const run = root.undoAction;
                root.close();
                if (run) {
                    run();
                }
            }
        }
    }

    // The notice stays while the reader is on its Undo (focused or hovered): the core holds its
    // expiry and counts it again once they leave, so it never closes under a Tab that is on its
    // way to the button. A new page notice while the Undo is held is held too.
    readonly property bool undoFocused: undoButton.activeFocus
    readonly property bool held: root.visible && root.undoText !== "" && (undoButton.activeFocus || undoButton.hovered)
    onHeldChanged: {
        if (root.pageId >= 0) Bus.pageToastHeld(root.pageId, root.held)
        else if (root.notice?.undoId) Bus.history("hold", root.notice.undoId, root.held)
    }
    onPageIdChanged: {
        if (root.held && root.pageId >= 0)
            Bus.pageToastHeld(root.pageId, true);
    }
}
