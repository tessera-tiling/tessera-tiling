// SPDX-License-Identifier: GPL-3.0-or-later
// The HUD card: the layout drawn as tiles beside its name in bold and a smaller second line,
// on a translucent shadowed card as wide as what it holds, in a frameless always-on-top tool
// window that takes no focus and hides itself after the timeout. `present` shows a line,
// `dismiss` removes it. Every measure and colour is a property `hud.rs` sets from the card the
// core declares (`DrawnValues.hud`); this file holds none of its own. `HudLayer.qml` is this
// window as a layer-shell overlay for Wayland.
import QtQuick
import app.tesseratiling.tessera

Window {
    id: hud

    // What the card shows, as `present` was given it: `{message, detail, summary, frames, mark,
    // sign}`.
    // `message` is the line in bold, `detail` the smaller one under it (empty shows none),
    // `summary` the whole announcement on one line for a screen reader (empty means `message`),
    // `frames` the layout as a JSON array of `{x, y, w, h, main, float}` in the card's own pixels,
    // `mark` whether the card has the mark of Tessera, `sign` what the core paints before the title.
    property var shown: ({ message: "", detail: "", summary: "", frames: "", mark: false, sign: "" })
    // Whether the desktop asks for less motion: `hud.rs` reads it at each announcement. The
    // timeline of the core moves the card, this window never does.
    property bool lessMotion: Translation.lessMotion
    // Whether the desktop asks for more contrast, read by `hud.rs` in the same way. Qt before 6.10
    // has no such hint and says no.
    property bool moreContrast: Qt.styleHints.accessibility?.contrastPreference === 1 // Qt.HighContrast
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

    // The size in device pixels the composition root places the window by.
    readonly property real pixelWidth: width * Screen.devicePixelRatio
    readonly property real pixelHeight: height * Screen.devicePixelRatio
    // Room around the card for its shadow, the same on every side so the card stays centred.
    readonly property real shadowRoom: card.shadowBlur + card.shadowOffsetY

    // Shows `content` (the JSON object `shown` holds); the card goes away after `milliseconds`.
    function present(content, milliseconds) {
        shown = JSON.parse(content);
        card.layoutNow();
        visible = true;
        const speech = shown.summary || shown.message;
        if (speak && speech)
            card.Accessible.announce(speech, Accessible.Polite);
        hideTimer.stop();
        if (milliseconds >= 0) {
            hideTimer.interval = milliseconds;
            hideTimer.start();
        }
    }

    // Takes the card away at once.
    function dismiss() {
        hideTimer.stop();
        visible = false;
    }

    function clickButton(label, unused) {
        for (let i = 0; i < card.buttons.count; ++i) {
            const button = card.buttons.itemAt(i);
            if (button.text === label) {
                button.click();
                return;
            }
        }
    }

    property string buttonLabels: "[]"
    property bool speak: true

    objectName: "hud"
    title: TextCatalog.tr("hud-window-title")
    property bool layerRejectsKeyboard: true
    readonly property bool rejectsKeyboard: layerRejectsKeyboard && (flags & Qt.WindowDoesNotAcceptFocus) !== 0
    property string pointerMode: ""
    flags: (pointerMode === "button" ? 0 : Qt.WindowTransparentForInput) | Qt.FramelessWindowHint | (above ? Qt.WindowStaysOnTopHint : 0) | Qt.Tool | Qt.WindowDoesNotAcceptFocus
    color: "transparent"
    width: Math.ceil(card.width + 2 * shadowRoom)
    height: Math.ceil(card.height + 2 * shadowRoom)

    Timer {
        id: hideTimer

        onTriggered: hud.visible = false
    }

    HudCard {
        id: card

        objectName: "card"
        anchors.centerIn: parent
        message: hud.shown.message
        detail: hud.shown.detail
        summary: hud.shown.summary
        frames: hud.shown.frames
        mark: hud.shown.mark
        sign: hud.shown.sign
        announces: hud.speak
        labels: JSON.parse(hud.buttonLabels)
        onActivated: index => {
            hud.dismiss();
            ShellActions.activateNotice(index);
        }
    }
}
