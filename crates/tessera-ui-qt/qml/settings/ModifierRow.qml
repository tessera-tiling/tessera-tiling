// SPDX-License-Identifier: GPL-3.0-or-later
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

Item {
    id: row
    required property Item cell
    objectName: "settings-row-" + cell.anchor
    implicitHeight: line.implicitHeight + 2 * padBlock
    height: Math.max(implicitHeight, cell.height)
    readonly property real padInline: cell.drawn && cell.drawn.card ? cell.drawn.card.paddingInline : 0
    readonly property real padBlock: cell.drawn && cell.drawn.card ? cell.drawn.card.paddingBlock : 0

    CardSegment {
        parent: row
        position: cell.slot
        card: cell.drawn ? cell.drawn.card : null
        visible: cell.ownCard
    }

    // Measure both groups before deciding whether the link needs its own line.
    GridLayout {
        id: line
        x: row.padInline
        y: row.padBlock
        width: Math.max(0, row.width - 2 * row.padInline)
        columns: keys.implicitWidth + columnSpacing + link.implicitWidth <= width ? 2 : 1
        columnSpacing: Translation.values.spacingTight
        rowSpacing: columnSpacing

        RowLayout {
            id: keys
            readonly property string nodeId: cell.keys?.id ?? ""
            Layout.alignment: Qt.AlignLeft | Qt.AlignVCenter
            spacing: line.columnSpacing
            QQC2.Label {
                textFormat: Text.PlainText
                readonly property string nodeId: Ui.part(cell.keys, "label")?.id ?? ""
                text: Ui.text(cell.keys ? cell.keys.children.find(child => child.kind === "Info") : null)
                Accessible.name: text
            }

            Repeater {
                model: cell.keys ? cell.keys.children.filter(child => child.keycap).map(key => Ui.text(key)) : []

                RowLayout {
                    required property int index
                    required property string modelData
                    readonly property var cap: cell.drawn.keycap
                    spacing: cap.gap

                    QQC2.Label {
                        textFormat: Text.PlainText
                        readonly property string nodeId: Ui.parts(cell.keys, "join")[index - 1]?.id ?? ""
                        visible: index > 0
                        text: Translation.values.keyJoin
                        color: Qt.alpha(Ui.textColor, Translation.opacityDescription)
                    }

                    // The key cap the shortcut recorder draws (`kbd`).
                    QQC2.Label {
                        textFormat: Text.PlainText
                        readonly property string nodeId: Ui.parts(cell.keys, "key")[index]?.id ?? ""
                        objectName: "mouse-drag-keycap-" + index
                        text: modelData
                        font.pointSize: Translation.fontPointSizeBody * cap.textPercent / 100
                        font.weight: Font.Medium
                        color: Ui.textColor
                        leftPadding: cap.paddingInline
                        rightPadding: cap.paddingInline
                        topPadding: cap.paddingBlock
                        bottomPadding: cap.paddingBlock
                        background: Rectangle {
                            objectName: "mouse-drag-keycap-face-" + index
                            radius: cap.radius
                            color: Ui.surfaceBackground
                            border.width: cap.borderWidth
                            border.color: Ui.borderColor
                            Rectangle {
                                objectName: "mouse-drag-keycap-bottom-" + index
                                anchors.left: parent.left
                                anchors.right: parent.right
                                anchors.bottom: parent.bottom
                                anchors.margins: cap.borderWidth
                                height: cap.bottomBorderWidth - cap.borderWidth
                                color: Ui.borderColor
                            }
                        }
                    }
                }
            }

        }

        // The arrow after the words is a part of the button. No `text` here: the desktop style
        // paints a button's own text under the content item.
        QQC2.ToolButton {
            id: link
            readonly property string nodeId: cell.keyLink?.id ?? ""
            Layout.alignment: Qt.AlignRight | Qt.AlignVCenter
            objectName: row.objectName + "-link"
            Accessible.name: Ui.text(cell.keyLink)
            onClicked: cell.controller.press(cell.keyLink.id)

            contentItem: RowLayout {
                spacing: line.columnSpacing
                QQC2.Label {
                    textFormat: Text.PlainText
                    text: Ui.text(cell.keyLink)
                    Accessible.ignored: true
                }
                Kirigami.Icon {
                    objectName: "mouse-link-arrow"
                    source: "go-next"
                    implicitWidth: Kirigami.Units.iconSizes.small
                    implicitHeight: implicitWidth
                }
            }
        }
    }
}
