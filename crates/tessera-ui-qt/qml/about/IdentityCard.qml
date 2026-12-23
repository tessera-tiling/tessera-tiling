// SPDX-License-Identifier: GPL-3.0-or-later
// IdentityCard.qml
// The product at a glance, in one card: its mark, name, version and license, the environment
// as chips, and the copy of all of it at the right. The identity node, the values the page
// drew the card with and the controller that carries the press back are the ones the page
// hands over.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

Item {
    readonly property string nodeId: identity?.id ?? ""
    id: identityCard
    // The identity node of the tree, the values of the card, the compact form of the window
    // and the controller that carries the press back.
    required property var identity
    required property var drawn
    required property bool compact
    required property var controller

    objectName: "about-identity"
    Layout.fillWidth: true
    visible: identity !== null
    // `.about { padding: 18px }`: the padding of the card of the identity, the same at every width.
    readonly property real padInline: drawn ? drawn.identity.paddingInline : 0
    readonly property real padBlock: drawn ? drawn.identity.paddingBlock : 0
    implicitHeight: identityGrid.implicitHeight + 2 * padBlock
    Accessible.role: Accessible.Grouping
    Accessible.name: Ui.text(Ui.part(identityCard.texts, "title"))

    // What a row of the tree states: the value its node carries, else the words of its node.
    function stated(row) {
        const value = Ui.part(row, "value");
        return value ? (value.value ?? value.text ?? "") : "";
    }

    // The child of `node` the tree calls `name` under `key`, `null` when it has none.
    function keyed(node, name, key) {
        return node ? (node.children.find(child => child.name === name && child.key === key) ?? null) : null;
    }

    // The mark of the application: the node of the identity card that carries the symbol.
    readonly property var head: Ui.part(identity, "head")
    readonly property var mark: Ui.part(head, "mark")

    // The texts of the card, beside the mark: its name, its version and one chip per fact.
    readonly property var texts: Ui.part(head, "text")
    readonly property var chips: Ui.part(texts, "chips")
    readonly property var actions: Ui.part(identity, "actions")
    readonly property var copyAction: actions && actions.children.length > 0 ? actions.children[0] : null

    // One fact of the environment as a pill; `kind` names the fact in the page's objectNames and
    // `fact` is what a reader hears before the value.
    component Chip: QQC2.Label {
        textFormat: Text.PlainText
        property string kind: ""
        property string fact: ""

        objectName: "about-" + kind
        font.pointSize: Translation.fontPointSizeTag
        leftPadding: Translation.values.spacingRelated
        rightPadding: Translation.values.spacingRelated
        topPadding: Translation.spacingHairline
        bottomPadding: Translation.spacingHairline
        background: Rectangle {
            radius: height / 2
            color: "transparent"
            border.width: Translation.values.measureCardBorder
            border.color: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityPillOutline)
        }
        Accessible.name: fact
        Accessible.description: text
    }

    // the card is drawn with the card values of tessera-ui.
    CardSegment {
        position: "only"
        card: identityCard.drawn ? identityCard.drawn.card : null
    }

    readonly property bool stacked: !!(identityCard.compact && identityCard.identity && identityCard.identity.stack)

    // The mark and texts stay side by side; in the compact window the copy button stacks below.
    GridLayout {
        id: identityGrid
        objectName: "about-identity-grid"
        anchors.fill: parent
        anchors.leftMargin: identityCard.padInline
        anchors.rightMargin: identityCard.padInline
        anchors.topMargin: identityCard.padBlock
        anchors.bottomMargin: identityCard.padBlock
        columns: identityCard.stacked ? 1 : 2
        rowSpacing: Translation.spacingGutter
        columnSpacing: Translation.spacingGutter

        RowLayout {
            readonly property string nodeId: identityCard.head?.id ?? ""
            Layout.fillWidth: true
            spacing: Translation.spacingGutter

            // The real Tessera icon (colour tiles), never the Layouts stand-in glyph.
            Kirigami.Icon {
                readonly property string nodeId: identityCard.mark?.id ?? ""
                objectName: "about-mark"
                visible: identityCard.mark !== null
                Layout.alignment: Ui.alignment(identityCard.head, true)
                Layout.preferredWidth: Ui.measure(identityCard.mark ? identityCard.mark.size : null)
                Layout.preferredHeight: Ui.measure(identityCard.mark ? identityCard.mark.size : null)
                source: Ui.symbol(identityCard.mark ? identityCard.mark.symbol : "")
                isMask: false
                Accessible.ignored: true
            }

            ColumnLayout {
                readonly property string nodeId: identityCard.texts?.id ?? ""
                Layout.fillWidth: true
                spacing: Translation.values.spacingTight

                Kirigami.Heading {
                    textFormat: Text.PlainText
                    readonly property string nodeId: Ui.part(identityCard.texts, "title")?.id ?? ""
                    objectName: "about-brand"
                    Layout.fillWidth: true
                    level: Ui.heading(Ui.part(identityCard.texts, "title"))
                    text: Ui.text(Ui.part(identityCard.texts, "title"))
                    font.pointSize: Translation.fontPointSizeBrand
                    font.weight: Font.DemiBold
                    Accessible.name: text
                    // shortcut: no heading level before Qt 6.13; add `Accessible.levelAttribute: 1` when the floor reaches 6.13.
                    Accessible.role: Accessible.Heading
                }

                QQC2.Label {
                    textFormat: Text.PlainText
                    readonly property string nodeId: identityCard.keyed(identityCard.texts, "line", "0")?.id ?? ""
                    objectName: "about-version"
                    Layout.fillWidth: true
                    text: Ui.text(identityCard.keyed(identityCard.texts, "line", "0"))
                    font.pointSize: Translation.fontPointSizeBody
                    color: Qt.alpha(Ui.textColor, Translation.opacityDescription)
                    wrapMode: Text.Wrap
                    Accessible.name: text
                }

                // What the session reports, one chip each; a chip is read with the name of its fact.
                Flow {
                    readonly property string nodeId: identityCard.chips?.id ?? ""
                    Layout.fillWidth: true
                    spacing: Translation.values.spacingTight

                    Repeater {
                        model: Ui.parts(identityCard.chips, "chip")

                        Chip {
                            readonly property string nodeId: modelData?.id ?? ""
                            required property var modelData
                            kind: modelData.key
                            text: modelData.value ?? modelData.text ?? ""
                            fact: modelData.accessibleName ?? modelData.text ?? ""
                        }
                    }
                }
            }
        }

        RowLayout {
            readonly property string nodeId: identityCard.actions?.id ?? ""
            Layout.alignment: identityCard.stacked ? Ui.alignment(identityCard.actions, false) : Ui.alignment(identityCard.identity, true)
            OutlineButton {
                readonly property string nodeId: node?.id ?? ""
                objectName: "about-copy"
                readonly property var node: identityCard.copyAction
                Layout.alignment: identityCard.stacked ? Ui.alignment(identityCard.actions, false) : Ui.alignment(identityCard.identity, true)
                icon.name: "edit-copy-symbolic"
                icon.color: Kirigami.Theme.textColor
                text: Ui.text(node)
                Accessible.name: text
                onClicked: if (node) identityCard.controller.press(node.id)
            }
        }

    }
}
