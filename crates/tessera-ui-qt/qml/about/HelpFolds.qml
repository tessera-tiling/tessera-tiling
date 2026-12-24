// SPDX-License-Identifier: GPL-3.0-or-later
// HelpFolds.qml
// One card holds the four folds of the help, a rule between neighbours: the report to share,
// the recovery commands, the log rows of the page and the license. The nodes of the tree, the
// rows of the log and the controller that carries the press back are
// the ones the page hands over.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.kirigamiaddons.formcard as FormCard
import app.tesseratiling.tessera

FormCard.FormCard {
    property string nodeId: ""
    readonly property bool placesItself: true
    id: help
    // The nodes of the tree: the four folds.
    required property var report
    required property var recovery
    required property var buttons
    required property var license
    required property var advanced
    // The rows the page draws as the log of the window.
    required property var rowsModel
    // The controller that carries the press back.
    required property var controller

    objectName: "diag-help-card"
    Layout.fillWidth: true
    maximumWidth: parent.width

    // What the card paints behind its folds. kirigami-addons 1.16 draws it in a private
    // background that ignores the Theme overrides of its parents, so the fill is copied onto
    // that background; older cards have none and read the role from their own Theme.
    readonly property var cardBackground: "_background" in help ? help["_background"] : null
    readonly property color fill: cardBackground ? cardBackground.color : Kirigami.Theme.backgroundColor
    Binding {
        target: help.cardBackground
        property: "color"
        value: Kirigami.Theme.backgroundColor
    }
    // The prototype's card is outlined and rounded (`--line`, `--r-list`) at any width; the
    // stock one drops both once the card is as wide as its parent.
    readonly property color line: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutlineMid)
    Binding {
        target: help.cardBackground
        property: "radius"
        value: Translation.values.measureCardRadius
    }
    Binding {
        target: help.cardBackground
        property: "border.color"
        value: help.line
    }

    // The card a search answer scrolls to: the fold that holds the control it names. The
    // fold is the core's: the tree says which fold holds the anchor.
    function cardFor(fold) {
        if (fold === "" || fold === undefined)
            return null;
        if (help.report && fold === help.report.id)
            return reportToggle;
        if (help.recovery && fold === help.recovery.id)
            return recoveryToggle;
        if (help.advanced && fold === help.advanced.id)
            return logToggle;
        if (help.license && fold === help.license.id)
            return licenseToggle;
        return null;
    }

    // The rule between two folds, edge to edge in the card's line (`.fold > .row { border-top }`).
    component FoldRule: FormCard.FormDelegateSeparator {
        color: help.line
        opacity: 1
        Layout.leftMargin: 0
        Layout.rightMargin: 0
    }

    FormDelegateCollapsible {
        readonly property string nodeId: help.report?.id ?? ""
        id: reportToggle
        background: FoldBackground { control: reportToggle }
        objectName: "diag-details"
        label: Ui.text(help.report)
        // Heard with the fold, not drawn: the summary beside the title says the essential.
        spokenNote: Ui.tr("ui-debug-privacy-warning")
        summary: help.report ? (help.report.summary ?? "") : ""
        // Open or closed is the core's: the fold node says, and a press reports to it.
        selfToggle: false
        collapsed: !(help.report !== null && help.report.checked === true)
        onClicked: help.controller.press(help.report.id)

        ColumnLayout {
            width: parent.width
            spacing: Translation.values.spacingTight

            QQC2.TextArea {
                objectName: "diag-report"
                Accessible.name: Ui.text(help.report)
                Layout.fillWidth: true
                readOnly: true
                // Read again after a refresh, so what is shown is what copy would put.
                text: { Bus.revision; return ShellActions.diagnosticReport(); }
                wrapMode: Text.Wrap
                font: Translation.fontFixedWidth
                padding: Translation.measureBandInlineInset
                background: Rectangle {
                    color: Kirigami.Theme.backgroundColor
                    radius: Translation.measureKeyHintInlineInset
                    border.width: Translation.values.measureCardBorder
                    border.color: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutline)
                }
            }

            // Under the report it copies; the sentence that says so is its description.
            LiteralButton {
                readonly property string nodeId: node?.id ?? ""
                objectName: "diag-copy"
                readonly property var node: Ui.part(Ui.part(Ui.part(help.report, "body"), "actions"), "copy-report")
                icon.name: Ui.symbol(node?.symbol ?? "")
                text: Ui.text(node)
                Accessible.name: text
                Accessible.description: Ui.tr("ui-tooltip-copy-debug-info")
                onClicked: if (node) help.controller.press(node.id)
            }
        }
    }

    FoldRule {
        above: reportToggle
        below: recoveryToggle
    }

    FormDelegateCollapsible {
        readonly property string nodeId: help.recovery?.id ?? ""
        id: recoveryToggle
        background: FoldBackground { control: recoveryToggle }
        objectName: "diag-recovery"
        label: Ui.text(help.recovery)
        summary: help.recovery ? (help.recovery.summary ?? "") : ""
        // Open or closed is the core's: the fold node says, and a press reports to it.
        selfToggle: false
        collapsed: !(help.recovery !== null && help.recovery.checked === true)
        onClicked: help.controller.press(help.recovery.id)

        ColumnLayout {
            width: parent.width
            spacing: Translation.values.spacingTight

            QQC2.Label {
                textFormat: Text.PlainText
                objectName: "diag-recovery-explains"
                Layout.fillWidth: true
                text: Ui.text(Ui.part(Ui.part(help.recovery, "body"), "hint"))
                wrapMode: Text.Wrap
                color: Ui.mutedText
            }
            Flow {
                Layout.fillWidth: true
                spacing: Translation.values.spacingRelated

                LiteralButton {
                    readonly property string nodeId: node?.id ?? ""
                    objectName: "diag-reset-layouts"
                    readonly property var node: Ui.part(help.buttons, "reset-layouts")
                    text: Ui.text(node)
                    Accessible.name: text
                    Accessible.description: Ui.tr("ui-debug-recovery-reset-layouts-keeps")
                    onClicked: if (node) help.controller.press(node.id)
                }

                LiteralButton {
                    readonly property string nodeId: node?.id ?? ""
                    objectName: "diag-relaunch"
                    readonly property var node: Ui.part(help.buttons, "relaunch")
                    text: Ui.text(node)
                    Accessible.name: text
                    Accessible.description: Ui.tr("ui-debug-recovery-relaunch-keeps")
                    onClicked: if (node) help.controller.press(node.id)
                }

                LiteralButton {
                    readonly property string nodeId: node?.id ?? ""
                    objectName: "diag-quit"
                    readonly property var node: Ui.part(help.buttons, "quit")
                    text: Ui.text(node)
                    Accessible.name: text
                    onClicked: if (node) help.controller.press(node.id)
                }
            }
        }
    }

    FoldRule {
        above: recoveryToggle
        below: logToggle
    }

    FormDelegateCollapsible {
        readonly property string nodeId: help.advanced?.id ?? ""
        id: logToggle
        background: FoldBackground { control: logToggle }
        objectName: "diag-log"
        label: Ui.text(help.advanced)
        summary: help.advanced ? (help.advanced.summary ?? "") : ""
        // Open or closed is the core's: the fold node says, and a press reports to it.
        selfToggle: false
        collapsed: !(help.advanced !== null && help.advanced.checked === true)
        onClicked: help.controller.press(help.advanced.id)
    }

    // The rows drawn as the page draws them, in the card's own row form; a list as tall
    // as its rows, the page scrolls.
    ListView {
        objectName: "diag-log-rows"
        Layout.fillWidth: true
        implicitHeight: contentHeight
        visible: !logToggle.collapsed
        interactive: false
        spacing: Translation.spacingNone
        model: help.rowsModel
        reuseItems: false

        delegate: RowDelegate {
            rowsModel: help.rowsModel
            inCard: true
        }
    }

    FoldRule {
        above: logToggle
        below: licenseToggle
    }

    FormDelegateCollapsible {
        readonly property string nodeId: help.license?.id ?? ""
        id: licenseToggle
        background: FoldBackground { control: licenseToggle }
        objectName: "about-license-toggle"
        label: Ui.text(help.license)
        summary: help.license ? (help.license.summary ?? "") : ""
        // Open or closed is the core's: the fold node says, and a press reports to it.
        selfToggle: false
        collapsed: !(help.license !== null && help.license.checked === true)
        onClicked: help.controller.press(help.license.id)

        ColumnLayout {
            width: parent.width
            spacing: Translation.values.spacingTight

            // The summary in the reader's language; the whole text is on the site, a button away.
            QQC2.Label {
                textFormat: Text.PlainText
                objectName: "about-license-summary"
                Layout.fillWidth: true
                text: Ui.text(Ui.part(Ui.part(help.license, "body"), "text"))
                wrapMode: Text.Wrap
                color: Ui.mutedText
            }
            Flow {
                Layout.fillWidth: true
                spacing: Translation.values.spacingRelated

                LiteralButton {
                    readonly property string nodeId: node?.id ?? ""
                    objectName: "about-license-view"
                    readonly property var node: Ui.part(Ui.part(Ui.part(help.license, "body"), "actions"), "view-license")
                    text: Ui.text(node)
                    Accessible.name: text
                    onClicked: if (node) help.controller.press(node.id)
                }

                LiteralButton {
                    readonly property string nodeId: node?.id ?? ""
                    objectName: "about-third-party-licenses"
                    readonly property var node: Ui.part(Ui.part(Ui.part(help.license, "body"), "actions"), "third-party-licenses")
                    text: Ui.text(node)
                    Accessible.name: text
                    onClicked: if (node) help.controller.press(node.id)
                }
            }

            QQC2.Label {
                textFormat: Text.PlainText
                readonly property string nodeId: node?.id ?? ""
                objectName: "about-license-refusal"
                readonly property var node: Ui.part(Ui.part(help.license, "body"), "open-failure")
                Layout.fillWidth: true
                visible: node !== null
                text: Ui.text(node)
                wrapMode: Text.Wrap
                Accessible.name: text
                Accessible.role: Accessible.StatusBar
            }
        }
    }
}
