// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

QQC2.Button {
    id: button

    property bool primary: false
    // The core declares this button prominent where the accent fills it even while it is the
    // system's own, which the style only outlines.
    property bool filled: false
    readonly property bool labelled: enabled && (filled || Ui.freeAccent !== "" && (primary || (checkable && checked)))

    // The KDE Quick style maps this to QStyle's DefaultButton. `highlighted` instead
    // forces HasFocus and gives an unfocused button the focus paint.
    Accessible.defaultButton: primary

    // Keep the native button and its size, input and keyboard handling. Only its paint
    // changes when the reader supplies a free colour.
    Rectangle {
        objectName: button.objectName + "-fill"
        parent: button
        anchors.fill: parent
        visible: button.labelled
        radius: Translation.measureControlRadius
        color: button.palette.highlight
        border.width: button.visualFocus ? Translation.measureControlBorder : 0
        border.color: button.palette.highlightedText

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
                color: button.palette.highlightedText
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
                color: button.palette.highlightedText
                Accessible.ignored: true
            }
        }
    }
}
