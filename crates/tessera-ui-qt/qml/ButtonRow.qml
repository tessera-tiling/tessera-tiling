// SPDX-License-Identifier: GPL-3.0-or-later
// A row that runs an action: the button in the control column ("Test notice: [Test]"), or at
// the end of a card row. The row is the button to the keyboard and to a screen reader.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import app.tesseratiling.tessera

FieldRow {
    id: root

    // The words on the button (`action` is the row's own FINAL AbstractButton property).
    property string buttonText: ""
    // A button that opens another page: the arrow after its words.
    property bool link: false
    property var drawn: null
    // `drawn` is null until the tree realizes its first node; the row then has nothing to show.
    readonly property var style: drawn ? drawn.button : null
    readonly property int buttonPad: style ? style.paddingInline : 0
    Accessible.role: Accessible.Button

    QQC2.Button {
        id: button

        objectName: root.objectName + ".button"
        parent: root.fieldHost
        text: root.buttonText
        // The theme may lack `go-next`: the chevron is drawn, `icon.name` names it.
        icon.name: root.link ? "go-next" : ""
        // The border is drawn inside the item: the drawn inset sits inside it.
        leftPadding: root.buttonPad + Translation.values.measureCardBorder
        rightPadding: root.buttonPad + Translation.values.measureCardBorder
        font.pointSize: root.style ? root.style.fontSize * 72 / 96 : Translation.fontPointSizeBody
        font.weight: Font.Medium
        implicitHeight: Translation.values.measureControlHeight
        Layout.preferredHeight: Translation.values.measureControlHeight
        contentItem: Row {
            spacing: root.style ? root.style.gap : 0
            QQC2.Label {
                textFormat: Text.PlainText
                anchors.verticalCenter: parent.verticalCenter
                text: button.text
                font: button.font
                color: Ui.textColor
            }
            Canvas {
                visible: root.link
                anchors.verticalCenter: parent.verticalCenter
                width: root.style ? root.style.iconSize : 0
                height: root.style ? root.style.iconSize : 0
                onPaint: {
                    const c = getContext("2d");
                    const shape = root.style?.linkChevron;
                    if (!shape)
                        return;
                    const s = width / shape.grid;
                    c.clearRect(0, 0, width, height);
                    c.strokeStyle = Ui.textColor;
                    c.lineWidth = shape.stroke * s;
                    c.lineCap = "round";
                    c.lineJoin = "round";
                    c.beginPath();
                    const [first, bend, last] = shape.points;
                    c.moveTo(first[0] * s, first[1] * s);
                    c.lineTo(bend[0] * s, bend[1] * s);
                    c.lineTo(last[0] * s, last[1] * s);
                    c.stroke();
                }
                Connections {
                    target: Ui
                    function onTextColorChanged() { requestPaint(); }
                }
            }
        }
        enabled: root.enabled
        focusPolicy: Qt.NoFocus
        opacity: enabled ? 1 : Translation.opacityDisabled
        Accessible.ignored: true
        background: Rectangle {
            implicitHeight: Translation.values.measureControlHeight
            radius: Translation.measureControlRadius
            color: button.down ? Ui.controlPressedBackground : button.hovered ? Ui.controlHoverBackground : Ui.surfaceBackground
            border.width: Translation.values.measureCardBorder
            border.color: button.hovered ? Ui.accentColor : Ui.borderColor
        }
        onClicked: root.clicked()
    }
}
