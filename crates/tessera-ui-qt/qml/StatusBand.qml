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
    property bool statusOn: false
    // The core's symbol for the state (`Ui.symbol`).
    property string symbol: ""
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

        Kirigami.Icon {
            objectName: root.objectName + "-icon"
            source: Ui.symbol(root.symbol)
            isMask: true
            color: {
                switch (ShellActions.statusBandInk(root.symbol, root.statusOn)) {
                case "accent": return Ui.accentMark(Ui.surfaceBackground);
                case "warning": return Translation.colorWarning;
                case "danger": return Translation.colorDanger;
                case "success": return Translation.colorSuccess;
                case "positive": return Kirigami.Theme.positiveTextColor;
                default: return Ui.mutedText;
                }
            }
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
                font.weight: Font.DemiBold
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
