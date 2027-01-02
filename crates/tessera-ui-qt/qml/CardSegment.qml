// SPDX-License-Identifier: GPL-3.0-or-later
// The slice of a card one row of the page draws behind itself: the rows between two headings
// join into one rounded, bordered card, with a rule between neighbours,
// that boxes each group. `position` is the `rowCard` role: only, first, middle or last.
//
// A card drawn from the tree (the area card of the board) gives its `card`, the `card` of the
// drawn values of the realization, and takes its radius and border from it.
import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

Item {
    id: root

    property string position: "only"
    // Free space left above the card, inside the row (the card is a row of its own).
    property real gap: 0
    property real bottomGap: 0
    // The drawn values of a card (`radius`, `borderWidth`), `null` for the table's own.
    property var card: null
    // The card the reader chose: its outline takes the accent.
    property bool chosen: false

    readonly property bool opensCard: position === "first" || position === "only"
    readonly property bool closesCard: position === "last" || position === "only"
    readonly property real radius: card ? card.radius : Translation.values.measureCardRadius
    readonly property real borderWidth: card ? card.borderWidth : Translation.values.measureCardBorder

    // "row-N-card" beside the "row-N" it is drawn for.
    objectName: parent ? parent.objectName + "-card" : "card"
    anchors.fill: parent
    anchors.topMargin: gap
    anchors.bottomMargin: bottomGap
    // Under the delegate's own background, which only paints hover and focus.
    z: -2
    clip: true
    Kirigami.Theme.colorSet: Kirigami.Theme.View
    Kirigami.Theme.inherit: false

    // A colour laid over the card (the row that records its shortcut); transparent for none.
    property color tint: "transparent"
    readonly property color baseFill: Kirigami.Theme.backgroundColor
    readonly property color baseText: Kirigami.Theme.textColor
    readonly property color fill: Qt.tint(baseFill, tint)
    readonly property color line: root.chosen ? Kirigami.Theme.highlightColor : Qt.alpha(baseText, Translation.opacityOutline)

    // Taller than the row where the card goes on, so that only the ends are rounded.
    Rectangle {
        y: root.opensCard ? 0 : -root.radius
        width: parent.width
        height: root.height - y + (root.closesCard ? 0 : root.radius)
        radius: root.radius
        color: root.fill
        border.width: root.borderWidth
        border.color: root.line
    }

    // The rule between neighbours, edge to edge of the card (`.row { border-top: 1px solid
    // var(--line) }`): the same line the card's border draws, since a Kirigami separator takes
    // the fill colour of the card here and disappears on it.
    Rectangle {
        visible: !root.closesCard
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        anchors.right: parent.right
        height: root.borderWidth > 0 ? root.borderWidth : Translation.values.measureHairline
        color: root.line
    }
}
