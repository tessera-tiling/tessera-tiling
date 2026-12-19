// SPDX-License-Identifier: GPL-3.0-or-later
// RulesPanelWarning.qml
// The rules page in a window of its own: the test watches what creating the page logs while
// its drawn values have not arrived yet.
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    objectName: "wrapper"
    width: 900
    height: 900
    visible: true

    RulesPagePanel {
        id: panel
        anchors.fill: parent
    }

    // Takes the drawn values away while the rows stay: the page must measure nothing then
    // instead of reading past a null.
    function dropDrawn(_text, _number) {
        const next = JSON.parse(JSON.stringify(panel.model));
        next.drawn = null;
        panel.model = next;
        return true;
    }
}
