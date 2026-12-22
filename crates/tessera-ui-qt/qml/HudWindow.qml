// SPDX-License-Identifier: GPL-3.0-or-later
// The HUD card: the layout drawn as tiles beside its name in bold and a smaller second line,
// on a translucent shadowed card as wide as what it holds, in a frameless always-on-top tool
// window that takes no focus and hides itself after the timeout. `present` shows a line,
// `dismiss` removes it. Every measure and colour is a property `hud.rs` sets from the card the
// core declares (`DrawnValues.hud`); this file holds none of its own. `HudLayer.qml` is this
// window as a layer-shell overlay for Wayland.
import QtQuick
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

Window {
    id: hud

    // What the card shows, as `present` was given it: `{message, detail, summary, frames}`.
    // `message` is the line in bold, `detail` the smaller one under it (empty shows none),
    // `summary` the whole announcement on one line for a screen reader (empty means `message`),
    // `frames` the layout as a JSON array of `{x, y, w, h, main, float}` in the card's own pixels.
    property var shown: ({ message: "", detail: "", summary: "", frames: "" })
    // The motion the card declares, as the JSON `{fadeInMs, fadeInScale, fadeInCurve}`: the
    // fade-in with its easing (the control points `[x1, y1, x2, y2]` of a cubic Bezier). The
    // card's own style is set on `card`.
    property string motion: "{}"
    // Until the core declares them, no fade: no duration, no scale.
    readonly property var drawnMotion: JSON.parse(motion)
    // Where the core puts the card: the window's offset from the top-left corner of the screen
    // it appears on, set by `hud.rs` for each announcement (the layer-shell overlay reads it,
    // `HudLayer.qml`), and the index of that screen in `screenRects`.
    property real placeLeft: 0
    property real placeTop: 0
    property int screenIndex: 0
    // The screens Qt knows, as the JSON array `{x, y, w, h}` in the desktop's logical pixels.
    // Qt only reports them: the composition root picks the one the card appears on.
    readonly property string screenRects: JSON.stringify(Array.from(Qt.application.screens, screen => ({
        x: screen.virtualX, y: screen.virtualY, w: screen.width, h: screen.height
    })))
    // Whether the core stacks the HUD above other applications' windows, set from `Surface::Hud`.
    property bool above: false
    // `Qt.Tool` is part of `flags`; the test reads this, not a second copy of the flag.
    readonly property bool toolWindow: (flags & Qt.Tool) !== 0
    // The fade-in's Bezier spline as Qt reads it: the control points, then the end point (1, 1).
    readonly property var fadeInSpline: (JSON.parse(motion).fadeInCurve || []).concat([1, 1])

    // The size in device pixels the composition root places the window by.
    readonly property real pixelWidth: width * Screen.devicePixelRatio
    readonly property real pixelHeight: height * Screen.devicePixelRatio
    // Room around the card for its shadow, the same on every side so the card stays centred.
    readonly property real shadowRoom: card.shadowBlur + card.shadowOffsetY

    // Shows `content` (the JSON object `shown` holds); the card fades in and goes away after
    // `milliseconds`.
    function present(content, milliseconds) {
        shown = JSON.parse(content);
        card.layoutNow();
        visible = true;
        appear.restart();
        hideTimer.interval = milliseconds;
        hideTimer.restart();
    }

    // Takes the card away at once.
    function dismiss() {
        hideTimer.stop();
        visible = false;
    }

    // The card was pressed: it goes away and its action runs.
    function press() {
        dismiss();
        ShellActions.activateNotice();
    }

    objectName: "hud"
    title: TextCatalog.tr("hud-window-title")
    property string pointerMode: ""
    MouseArea {
        anchors.centerIn: parent
        width: card.width
        height: card.height
        z: 1
        enabled: hud.pointerMode === "button"
        onClicked: hud.press()
    }
    flags: (pointerMode === "button" ? 0 : Qt.WindowTransparentForInput) | Qt.FramelessWindowHint | (above ? Qt.WindowStaysOnTopHint : 0) | Qt.Tool | Qt.WindowDoesNotAcceptFocus
    color: "transparent"
    width: Math.ceil(card.width + 2 * shadowRoom)
    height: Math.ceil(card.height + 2 * shadowRoom)

    Timer {
        id: hideTimer

        onTriggered: hud.visible = false
    }

    ParallelAnimation {
        id: appear

        // The card's own fade-in curve.
        NumberAnimation {
            objectName: "fadeIn"
            target: card
            property: "opacity"
            from: 0
            to: 1
            duration: hud.drawnMotion.fadeInMs ?? 0
            easing.type: Easing.BezierSpline
            easing.bezierCurve: hud.fadeInSpline
        }
        NumberAnimation {
            target: card
            property: "scale"
            from: hud.drawnMotion.fadeInScale ?? 1
            to: 1
            duration: hud.drawnMotion.fadeInMs ?? 0
            easing.type: Easing.BezierSpline
            easing.bezierCurve: hud.fadeInSpline
        }
    }

    HudCard {
        id: card

        objectName: "card"
        anchors.centerIn: parent
        message: hud.shown.message
        detail: hud.shown.detail
        summary: hud.shown.summary
        frames: hud.shown.frames
    }
}
