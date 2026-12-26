// SPDX-License-Identifier: GPL-3.0-or-later
// HealthStrip.qml
// The strip of cards under the identity card: what the session reads (compositor, shortcuts,
// window reconciliation, autostart), each card with the glyph, the title and the status of its
// level. The strip node, with the grid it declares (`grid`: four to a line, two where the window
// holds no more), and the values the page drew its cards with are the ones the page hands over.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

GridLayout {
    readonly property string nodeId: strip?.id ?? ""
    id: healthStrip
    // The strip node of the tree and the values of the card.
    required property var strip
    required property var drawn

    readonly property var cards: strip ? strip.children : []

    objectName: "diag-health"
    Layout.fillWidth: true
    columnSpacing: Ui.space(strip ? strip.gap : null)
    rowSpacing: columnSpacing
    // The least width the core names for a card: its labels wrap, so a long title never costs a column.
    readonly property real cardWidth: strip && strip.grid ? Ui.measure(strip.grid.min) : 0
    // As many cards to a line as that width fits, up to the grid's own count.
    columns: strip && strip.grid
             ? ShellActions.gridColumns(Math.round(width), Math.round(columnSpacing), Math.ceil(cardWidth),
                                        strip.grid.max, healthStrip.cards.length)
             : 1

    Repeater {
        model: healthStrip.cards

        Item {
            readonly property string nodeId: modelData?.id ?? ""
            // Its labels wrap, so the core gives it the least width of a card, not of its words.
            readonly property bool placesItself: true
            id: card
            required property var modelData
            readonly property var title: Ui.part(modelData, "title")
            readonly property var status: Ui.part(modelData, "status")
            readonly property color levelColor: {
                switch (modelData.level) {
                case "success": return Translation.colorSuccess;
                case "warning": return Translation.colorWarning;
                case "failure": return Translation.colorDanger;
                default: return Ui.mutedText;
                }
            }

            objectName: "diag-health-" + (modelData.key ?? "")
            Layout.fillWidth: true
            Layout.preferredWidth: 1
            Layout.minimumWidth: Ui.measure(modelData.size)
            Layout.alignment: Qt.AlignTop
            implicitWidth: body.implicitWidth + 2 * Translation.values.spacingRelated
            implicitHeight: body.implicitHeight + 2 * Translation.spacingHealthCardV
            Accessible.role: Accessible.StaticText
            Accessible.name: Ui.text(title)
            Accessible.description: Ui.text(status)

            CardSegment {
                position: "only"
                card: healthStrip.drawn ? healthStrip.drawn.card : null
            }

            RowLayout {
                id: body
                anchors.fill: parent
                anchors.leftMargin: Translation.values.spacingRelated
                anchors.rightMargin: Translation.values.spacingRelated
                anchors.topMargin: Translation.spacingHealthCardV
                anchors.bottomMargin: Translation.spacingHealthCardV
                spacing: Translation.values.spacingRelated

                Kirigami.Icon {
                    objectName: "diag-health-" + (card.modelData.key ?? "") + "-icon"
                    source: Ui.symbol(card.modelData.symbol ?? "")
                    isMask: true
                    color: card.levelColor
                    implicitWidth: Translation.iconRegular
                    implicitHeight: Translation.iconRegular
                    Layout.alignment: Qt.AlignVCenter
                    Accessible.ignored: true
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignVCenter
                    spacing: Translation.values.spacingTight

                    QQC2.Label {
                        textFormat: Text.PlainText
                        readonly property string nodeId: card.title?.id ?? ""
                        Layout.fillWidth: true
                        text: Ui.text(card.title)
                        font.pointSize: Translation.fontPointSizeHealthTitle
                        font.weight: Font.DemiBold
                        wrapMode: Text.Wrap
                        Accessible.ignored: true
                    }

                    QQC2.Label {
                        textFormat: Text.PlainText
                        readonly property string nodeId: card.status?.id ?? ""
                        Layout.fillWidth: true
                        text: Ui.text(card.status)
                        font.pointSize: Translation.fontPointSizeHealthStatus
                        color: Ui.mutedText
                        wrapMode: Text.Wrap
                        Accessible.ignored: true
                    }
                }
            }
        }
    }
}
