// SPDX-License-Identifier: GPL-3.0-or-later
// An unboxed status and its optional action.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard
import app.tesseratiling.tessera

FormCard.AbstractFormDelegate {
    id: root

    property string detail: ""
    // The weight of `text`, as the core declares it for the line.
    property int textWeight: Font.Normal
    property bool statusOn: false
    // The core's symbol for the state (`Ui.symbol`).
    property string symbol: ""
    // The neutral raster of the node that carries the symbol.
    property var art: null
    property string actionText: ""

    signal actionClicked()

    Kirigami.Theme.colorSet: Kirigami.Theme.View
    Kirigami.Theme.inherit: false

    padding: 0
    background: null
    focusPolicy: Qt.NoFocus
    Accessible.role: Accessible.StaticText
    Accessible.name: text
    Accessible.description: detail

    contentItem: RowLayout {
        spacing: Translation.values.spacingRelated

        SymbolIcon {
            objectName: root.objectName + "-icon"
            art: root.art
            symbol: root.symbol
            Layout.alignment: Qt.AlignVCenter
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
                font.weight: root.textWeight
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
