// SPDX-License-Identifier: GPL-3.0-or-later
// RulesColors.qml
// The rules page in a shown window, where the Kirigami theme hands out its colors (an item with
// no window gets none), beside a probe that reads the colors of the View set the form cards
// draw their text with. The cards start their own theme scope, so the probe, not an override
// from outside, is what the page's colors are compared with.
import QtQuick
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

Window {
    width: 600
    height: 800
    visible: true

    Item {
        objectName: "theme-probe"
        Kirigami.Theme.colorSet: Kirigami.Theme.View
        Kirigami.Theme.inherit: false
        property color text: Kirigami.Theme.textColor
        property color negative: Kirigami.Theme.negativeTextColor
    }

    RulesPagePanel {
        anchors.fill: parent
    }
}
