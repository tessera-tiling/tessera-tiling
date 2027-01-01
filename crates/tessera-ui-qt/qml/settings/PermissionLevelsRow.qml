// SPDX-License-Identifier: GPL-3.0-or-later
// Permission level controls from the row's heading, description, levels, and controller.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import app.tesseratiling.tessera

ColumnLayout {
    id: row
    required property var heading
    required property var description
    required property var levels
    required property var controller

    readonly property bool flow: false
    QQC2.Button {
        id: subject
        flat: true
        text: Ui.text(row.heading)
        readonly property bool flush: row.heading?.flushButton === true
        Binding on leftPadding { when: subject.flush; value: 0 }
        Binding on rightPadding { when: subject.flush; value: 0 }
        Binding on topPadding { when: subject.flush; value: 0 }
        Binding on bottomPadding { when: subject.flush; value: 0 }
        // The KDE style draws the text in the background, so there is no contentItem to measure.
        TextMetrics { id: subjectText; font: subject.font; text: subject.text }
        Binding on implicitWidth { when: subject.flush; value: Math.ceil(subjectText.advanceWidth) }
        onClicked: row.controller.press(row.heading.id)
    }
    QQC2.Label {
        textFormat: Text.PlainText
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        text: Ui.text(row.description)
    }
    Flow {
        Layout.fillWidth: true
        Repeater {
            model: row.levels
            ActionButton {
                required property var modelData
                // `Ui.redraw` gives the focus back by this name.
                objectName: modelData.id
                text: Ui.text(modelData)
                checked: modelData.checked === true
                checkable: true
                Accessible.name: Ui.text(row.heading) + " " + text
                // Qt clears the mark on a press; the page decides which level is chosen.
                onClicked: {
                    checked = Qt.binding(() => modelData.checked === true);
                    row.controller.press(modelData.id);
                }
            }
        }
    }
}
