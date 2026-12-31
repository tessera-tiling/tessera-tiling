// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

QQC2.Button {
    id: button

    property bool primary: false
    // How much of the accent in force the core lays over the window under this button; zero
    // leaves its face to the style, or to a free colour of the reader.
    property real primaryFill: 0
    readonly property bool tinted: enabled && primaryFill > 0
    readonly property bool labelled: tinted || enabled && Ui.freeAccent !== "" && (primary || (checkable && checked))
    readonly property color faceInk: tinted ? Ui.textColor : palette.highlightedText

    // The KDE Quick style maps this to QStyle's DefaultButton. `highlighted` instead
    // forces HasFocus and gives an unfocused button the focus paint.
    Accessible.defaultButton: primary

    // Keep the native button and its size, input and keyboard handling. Only its paint
    // changes when the reader supplies a free colour or the core declares a share of the accent.
    Rectangle {
        objectName: button.objectName + "-fill"
        parent: button
        anchors.fill: parent
        visible: button.labelled
        radius: Translation.measureControlRadius
        color: button.tinted ? Qt.tint(Translation.colorWindowBackground, Qt.alpha(Ui.rawAccent, button.primaryFill)) : button.palette.highlight
        border.width: button.tinted || button.visualFocus ? Translation.measureControlBorder : 0
        border.color: button.tinted && !button.visualFocus ? Ui.rawAccent : button.faceInk

        RowLayout {
            anchors.verticalCenter: parent.verticalCenter
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.horizontalCenterOffset: (button.leftPadding - button.rightPadding) / 2
            width: Math.min(button.availableWidth, implicitWidth)
            spacing: Translation.values.spacingRelated
            Kirigami.Icon {
                readonly property bool painted: String(button.icon.source) !== ""
                source: painted ? button.icon.source : button.icon.name
                visible: source !== ""
                isMask: !painted
                color: button.faceInk
                implicitWidth: Translation.iconSmall
                implicitHeight: implicitWidth
            }
            QQC2.Label {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                elide: Text.ElideRight
                text: button.text
                font: button.font
                textFormat: Text.PlainText
                color: button.faceInk
                Accessible.ignored: true
            }
        }
    }
}
