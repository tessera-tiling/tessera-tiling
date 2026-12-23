// SPDX-License-Identifier: GPL-3.0-or-later
// A status band: an icon, the status in bold, the line that says
// more in grey under it, and a bar of 4 px on the side, green while the status is on and grey
// while it is off. `text` is the status, `detail` the line under it, `statusOn` the state;
// `actionText` names the button at its end, none when empty.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard
import app.tesseratiling.tessera

FormCard.AbstractFormDelegate {
    id: root

    property string detail: ""
    property bool statusOn: false
    // The core's symbol for the state (`Ui.symbol`).
    property string symbol: ""
    property string actionText: ""

    signal actionClicked()

    Kirigami.Theme.colorSet: Kirigami.Theme.View
    Kirigami.Theme.inherit: false

    readonly property color cardFill: Kirigami.Theme.backgroundColor
    readonly property color cardText: Kirigami.Theme.textColor

    padding: Translation.measureBandInlineInset
    background: Rectangle {
        radius: Translation.values.measureCardRadius
        color: root.cardFill
        border.width: Translation.values.measureCardBorder
        border.color: Qt.alpha(root.cardText, Translation.opacityPillOutline)
    }
    focusPolicy: Qt.NoFocus
    Accessible.role: Accessible.StaticText
    Accessible.name: text
    Accessible.description: detail

    contentItem: RowLayout {
        spacing: Translation.values.spacingRelated

        Rectangle {
            objectName: root.objectName + "-bar"
            implicitWidth: Translation.measureStatusBarWidth
            Layout.fillHeight: true
            radius: Translation.measureStatusBarRadius
            color: root.statusOn ? Kirigami.Theme.positiveTextColor : Ui.mutedText
        }

        Kirigami.Icon {
            objectName: root.objectName + "-icon"
            source: Ui.symbol(root.symbol)
            isMask: true
            color: root.cardText
            implicitWidth: Translation.iconRegular
            implicitHeight: Translation.iconRegular
            Accessible.ignored: true
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: Translation.spacingNone

            QQC2.Label {
                textFormat: Text.PlainText
                objectName: root.objectName + "-text"
                Layout.fillWidth: true
                text: root.text
                font.weight: Font.Bold
                wrapMode: Text.Wrap
                Accessible.ignored: true
            }

            QQC2.Label {
                textFormat: Text.PlainText
                objectName: root.objectName + "-detail"
                Layout.fillWidth: true
                visible: root.detail !== ""
                text: root.detail
                font: Kirigami.Theme.smallFont
                wrapMode: Text.Wrap
                color: Ui.mutedText
                Accessible.ignored: true
            }
        }

        QQC2.Button {
            objectName: root.objectName + "-action"
            Layout.alignment: Qt.AlignVCenter
            visible: root.actionText !== ""
            text: root.actionText
            Accessible.name: text
            onClicked: root.actionClicked()
        }
    }
}
