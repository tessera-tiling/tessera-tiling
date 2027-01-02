// SPDX-License-Identifier: GPL-3.0-or-later
// SessionCard.qml
// What the snapshot holds: the layout, the monitors and the windows, one row each. The session
// node, the values the page drew the card with and the compact form of the window are the ones
// the page hands over.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

Item {
    readonly property string nodeId: session?.id ?? ""
    id: sessionCard
    // The session node of the tree, the values of the card and the compact form of the window.
    required property var session
    required property var drawn
    required property bool compact

    objectName: "diag-session"
    Layout.fillWidth: true
    visible: Ui.parts(session, "row").length > 0
    implicitHeight: sessionGrid.implicitHeight
    // The least height of a row of the card, the core's `SingleRowHeight`.
    readonly property real leastRow: Translation.values.measureSingleRowHeight

    // The row's value node carries a session-reported count, not the sentence beside its label.
    function stated(row) {
        const value = Ui.part(row, "value");
        return value ? (value.value ?? value.text ?? "") : "";
    }

    // the card is drawn with the card values of tessera-ui.
    CardSegment {
        position: "only"
        card: sessionCard.drawn ? sessionCard.drawn.card : null
    }

    // One label column at the card's left edge, each value filling what is left,
    // right-aligned; a label never touches its value.
    GridLayout {
        id: sessionGrid
        objectName: "diag-session-grid"
        anchors.fill: parent
        columns: 1
        columnSpacing: Translation.values.spacingRelated
        rowSpacing: Translation.spacingNone

        Repeater {
            model: Ui.parts(sessionCard.session, "row")

            // A label and its value; a rule goes between neighbours.
            ColumnLayout {
                readonly property string nodeId: modelData?.id ?? ""
                readonly property bool placesItself: true
                id: fact
                required property var modelData
                required property int index
                readonly property string value: sessionCard.stated(modelData)
                Layout.fillWidth: true
                spacing: Translation.spacingNone

                // The rule runs card edge to card edge; the row pads its own words.
                Kirigami.Separator {
                    visible: fact.index > 0
                    Layout.fillWidth: true
                    Layout.leftMargin: sessionCard.drawn ? sessionCard.drawn.card.borderWidth : 0
                    Layout.rightMargin: Layout.leftMargin
                }

                GridLayout {
                    objectName: "diag-row-" + fact.modelData.key
                    Layout.fillWidth: true
                    Layout.leftMargin: sessionCard.drawn ? sessionCard.drawn.card.paddingInline : 0
                    Layout.rightMargin: Layout.leftMargin
                    Layout.topMargin: sessionCard.drawn ? sessionCard.drawn.card.paddingBlock : 0
                    Layout.bottomMargin: sessionCard.drawn ? sessionCard.drawn.card.paddingBlock : 0
                    // `.row { min-height: 50px }`: a row is at least as high as the core's least row.
                    readonly property real padBlock: Layout.topMargin
                    Layout.minimumHeight: Math.max(0, sessionCard.leastRow - Layout.topMargin - Layout.bottomMargin)
                    columns: sessionCard.compact && fact.modelData.stack ? 1 : 2
                    columnSpacing: Translation.values.spacingRelated
                    rowSpacing: Translation.values.spacingTight

                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: "diag-" + fact.modelData.key + "-label"
                        text: Ui.text(fact.modelData)
                        font.pointSize: Translation.fontPointSizeBody
                        Accessible.ignored: true
                    }

                    QQC2.Label {
                        textFormat: Text.PlainText
                        readonly property string nodeId: Ui.part(fact.modelData, "value")?.id ?? ""
                        objectName: "diag-" + fact.modelData.key
                        Layout.fillWidth: true
                        text: fact.value
                        readonly property string description: text
                        font.pointSize: Translation.fontPointSizeBody
                        horizontalAlignment: (sessionCard.compact && fact.modelData.stack) ? Text.AlignLeft : Text.AlignRight
                        wrapMode: Text.Wrap
                        Accessible.name: Ui.text(fact.modelData)
                        Accessible.description: text
                    }
                }
            }
        }
    }
}
