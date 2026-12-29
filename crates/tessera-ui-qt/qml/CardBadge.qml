// SPDX-License-Identifier: GPL-3.0-or-later
// The mark of Tessera on the top edge of a card (`HudCard.qml`, `GuideWindow.qml`), with its soft
// shadow. `badge` is the JSON `badge_json` gives: the rectangle and the shadow the core declares.
// A screen reader hears the name in the text of the card.
import QtQuick
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

Image {
    id: image

    // `{x, y, size, side, radius, shadowOffsetY, shadowBlur, shadowColor}`; empty draws none.
    property string badge: ""
    readonly property var place: JSON.parse(badge || "{}")

    visible: badge !== ""
    x: place.x ?? 0
    y: place.y ?? 0
    width: place.size ?? 0
    height: width
    // The neutral raster of the mark node, at the size of this place; a window with no such node
    // shows the application icon.
    property var art: null
    source: art ? (place.size ? Ui.symbolSource(art, true, Screen.devicePixelRatio * place.size / art.width) : "")
                : "qrc:/icons/hicolor/scalable/apps/app.tesseratiling.Tessera.svg"
    sourceSize: Qt.size(width * Screen.devicePixelRatio, height * Screen.devicePixelRatio)
    Accessible.ignored: true

    // The tile under the artwork, which covers it: only its shadow is seen.
    Kirigami.ShadowedRectangle {
        z: -1
        anchors.centerIn: parent
        width: image.place.side ?? 0
        height: width
        radius: image.place.radius ?? 0
        color: "transparent"
        shadow.size: image.place.shadowBlur ?? 0
        shadow.yOffset: image.place.shadowOffsetY ?? 0
        shadow.color: image.place.shadowColor ?? "transparent"
    }
}
