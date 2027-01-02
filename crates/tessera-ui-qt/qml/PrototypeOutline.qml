// SPDX-License-Identifier: GPL-3.0-or-later
// The prototype ring for the dark controls: the 1 px hairline the prototype draws around its
// dark selects and copy buttons (`--line` on `--field`, radius `--r-ctl`). Attached as the
// escaped child of the control it wraps (`parent: <control>`, as the rows' controls name
// `fieldHost`): a declared child would be parented to the content item, a background belongs to
// the style, and the ring must float above the style's face. The face itself is the control's
// own `palette.button` line (after the window's own): the style keeps the arrow, the label and
// the light face. On a light window the ring hides, so the style paints the control exactly as
// before.
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

Rectangle {
    id: outline

    // The prototype skins the dark variant only: a light window keeps the style untouched.
    readonly property bool darkish: !!(QQC2.ApplicationWindow.window && QQC2.ApplicationWindow.window.dark)

    // The ring fills its control, on the field's edges. The interior stays transparent so the
    // style's face, label and arrow show through the ring.
    anchors.fill: parent
    visible: darkish
    color: "transparent"
    radius: Translation.measureControlRadius
    border.width: Translation.values.measureCardBorder
    border.color: parent && parent.hovered ? Ui.accentColor : Ui.outline(true, Translation.opacityOutline)
}
