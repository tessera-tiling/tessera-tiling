// SPDX-License-Identifier: GPL-3.0-or-later
// ProblemsCard.qml
// The notices of the page, as the group the tree declares: its title over one card of the
// problems of the snapshot, the saved area rules that cannot act, the conflicts under their count
// with the way to Shortcuts beside them, and the failed save. Without a snapshot and without
// anything to say the tree has no group. The group node, the values the page drew its cards with
// and the controller that carries the press back are the ones the page hands over.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

ColumnLayout {
    id: problems
    readonly property string nodeId: warnings?.id ?? ""
    readonly property bool placesItself: true
    // The warnings group node of the tree, the values of the card and the controller that
    // carries the press back.
    required property var warnings
    required property var drawn
    required property var controller

    readonly property var card: Ui.part(warnings, "card")
    readonly property var rows: card ? card.children : []
    readonly property real padInline: drawn ? drawn.card.paddingInline : 0
    readonly property real padBlock: drawn ? drawn.card.paddingBlock : 0

    objectName: "diag-warnings-box"
    Layout.fillWidth: true
    visible: problems.warnings !== null
    spacing: Translation.values.spacingHeading

    GroupHeading {
        objectName: "diag-warnings-title"
        Layout.fillWidth: true
        title: Ui.text(problems.warnings ? (problems.warnings.children.find(child => child.name === "heading") ?? problems.warnings) : null)
    }

    Item {
        Layout.fillWidth: true
        implicitHeight: body.implicitHeight + 2 * problems.padBlock

        CardSegment {
            id: cardFace
            objectName: "diag-warnings-card"
            position: "only"
            card: problems.drawn ? problems.drawn.card : null
        }

        ColumnLayout {
            id: body
            anchors.fill: parent
            anchors.leftMargin: problems.padInline
            anchors.rightMargin: problems.padInline
            anchors.topMargin: problems.padBlock
            anchors.bottomMargin: problems.padBlock
            spacing: Translation.values.spacingRelated

            // The rows as one alert: a reader hears every line, the eye sees title and note.
            Column {
                objectName: "diag-warnings"
                Layout.fillWidth: true
                spacing: Translation.values.spacingRelated
                readonly property string text: problems.card ? (problems.card.accessibleName ?? "") : ""
                Accessible.role: Accessible.AlertMessage
                Accessible.name: text

                Repeater {
                    model: problems.rows

                    // A row as the tree declares it: title and note, and its button at the right
                    // (`.row .ctl`), the way to Shortcuts on the conflicts row.
                    RowLayout {
                        id: row
                        required property var modelData
                        readonly property var note: Ui.part(modelData, "description")
                        readonly property var button: Ui.part(modelData, "open-shortcuts")
                        width: parent ? parent.width : 0
                        spacing: Translation.values.spacingRow

                        ColumnLayout {
                            objectName: row.button ? "diag-conflicts-copy" : ""
                            Layout.fillWidth: true
                            spacing: Translation.spacingHairline

                            QQC2.Label {
                                textFormat: Text.PlainText
                                objectName: "diag-problem-" + (row.modelData.key ?? "")
                                Layout.fillWidth: true
                                text: Ui.text(row.modelData)
                                font.pointSize: Translation.fontPointSizeBody
                                color: row.modelData.failure ? Translation.stateText(Kirigami.Theme.negativeTextColor, cardFace.fill) : Ui.textColor
                                wrapMode: Text.Wrap
                                Accessible.ignored: true
                            }

                            QQC2.Label {
                                textFormat: Text.PlainText
                                Layout.fillWidth: true
                                visible: row.note !== null && text !== ""
                                text: Ui.text(row.note)
                                font.pointSize: Translation.fontPointSizeBody
                                color: Qt.alpha(Ui.textColor, Translation.opacityDescription)
                                wrapMode: Text.Wrap
                                Accessible.ignored: true
                            }
                        }

                        OutlineButton {
                            objectName: row.button ? "diag-open-shortcuts" : ""
                            Layout.alignment: Qt.AlignVCenter
                            visible: row.button !== null
                            text: Ui.text(row.button)
                            Accessible.name: text
                            onClicked: problems.controller.press(row.button.id)
                        }
                    }
                }
            }
        }
    }
}
