// SPDX-License-Identifier: GPL-3.0-or-later
// RuleEditor.qml
// The rule editor: the card `pages::rule_editor` declares, drawn inline in the list.
// The editor node and the controller that changes the rule are the ones the page hands over;
// the editor draws the nodes it is given and tells the controller what the reader did to one.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

FocusScope {
    id: dialog
    objectName: "rules-editor"
    // The node the page declares for the editor, and the controller that changes the rule.
    required property var node
    required property var controller

    readonly property var whenGroup: Ui.part(node, "when")
    readonly property var appLine: Ui.part(whenGroup, "app")
    readonly property var matchGroup: Ui.part(whenGroup, "match")
    readonly property var regex: Ui.part(whenGroup, "regex")
    readonly property var titleGroup: Ui.part(whenGroup, "title")
    readonly property var thenGroup: Ui.part(node, "then")
    readonly property var floatGroup: Ui.part(thenGroup, "float")
    readonly property var areaLine: Ui.part(thenGroup, "area")
    readonly property var reach: Ui.part(node, "reach")
    readonly property var apply: Ui.part(node, "apply")
    readonly property var failure: Ui.part(node, "banner")
    readonly property var footerNode: Ui.part(node, "footer")
    // The editor is drawn inline in the list, as the prototype does on KDE: it has no header and
    // no close control; Cancel and Escape close it. Whether it blocks the page is still the
    // core's declaration (`dialog.modal`): the focus stays inside it while it is open.
    readonly property bool modal: !!(node && node.dialog && node.dialog.modal)
    readonly property string title: Ui.text(node)
    signal rejected()

    visible: !!node
    Layout.fillWidth: true
    readonly property real pad: Ui.space(node ? node.pad : null)
    implicitWidth: card.implicitWidth + 2 * pad
    implicitHeight: card.implicitHeight + 2 * pad
    Accessible.role: Accessible.Pane
    Accessible.name: title
    // A rule starts on the application, as the GTK editor does. Each edit hands over a new `node`,
    // so only the opening moves the focus; the page calls `start` for a rule opened over another.
    readonly property bool open: !!node
    onOpenChanged: start()
    function start() {
        if (open)
            Qt.callLater(() => appField.forceActiveFocus());
    }
    // Escape goes to the page as Escape: it closes the editor and drops the draft.
    onRejected: controller.escape()
    Keys.onEscapePressed: rejected()

    ColumnLayout {
        id: card
        anchors.fill: parent
        anchors.margins: dialog.pad
        spacing: Ui.space(dialog.node ? dialog.node.gap : null)

        ColumnLayout {
            Layout.fillWidth: true
            spacing: Ui.space(dialog.node ? dialog.node.gap : null)

            // When: the application, how to pick it, which of its windows the rule means.
            ColumnLayout {
                objectName: "rules-editor-when"
                Layout.fillWidth: true
                spacing: Ui.space(dialog.whenGroup ? dialog.whenGroup.gap : null)
                Kirigami.Heading {
                    textFormat: Text.PlainText
                    objectName: "rules-editor-when-title"
                    Layout.fillWidth: true
                    level: Ui.heading(dialog.whenGroup)
                    font.weight: Ui.weight(dialog.whenGroup)
                    wrapMode: Text.Wrap
                    text: Ui.text(dialog.whenGroup)
                }
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Ui.space(dialog.appLine ? dialog.appLine.gap : null)
                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: "rules-app-label"
                        visible: appField.entry !== null
                        // The tree's words name the field beside it, not only as a placeholder.
                        text: Ui.text(appField.entry)
                        Accessible.ignored: true
                    }
                    QQC2.TextField {
                        id: appField
                        objectName: "rules-app"
            // Tab wraps inside the editor while it is open: the focus does not leave it.
            KeyNavigation.backtab: saveButton.enabled ? saveButton : cancelButton
                        readonly property var entry: Ui.part(dialog.appLine, "entry")
                        Layout.fillWidth: true
                        Accessible.name: Ui.text(entry)
                        onTextChanged: if (entry && text !== (entry.value || "")) dialog.controller.edit(entry.id, text)
                        Binding on text {
                            value: appField.entry && appField.entry.value ? appField.entry.value : ""
                            restoreMode: Binding.RestoreNone
                        }
                    }
                    ChoiceBox {
                        objectName: "rules-window-pick"
                        readonly property var choice: Ui.part(dialog.appLine, "windows")
                        visible: choice !== null
                        enabled: choice ? choice.enabled : false
                        displayText: Ui.text(choice)
                        Accessible.name: displayText
                        model: choice ? choice.options.map(option => option.text) : []
                        onActivated: index => dialog.controller.choose(choice.id, index)
                    }
                    QQC2.Button {
                        objectName: "rules-pick"
                        readonly property var actionNode: Ui.part(dialog.appLine, "pick") ?? Ui.part(dialog.whenGroup, "pick")
                        visible: actionNode !== null
                        text: Ui.text(actionNode)
                        Accessible.name: text
                        onClicked: dialog.controller.press(actionNode.id)
                    }
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: "rules-windows-note"
                    Layout.fillWidth: true
                    visible: Ui.part(dialog.whenGroup, "windows-note") !== null
                    wrapMode: Text.Wrap
                    color: Kirigami.Theme.disabledTextColor
                    text: Ui.text(Ui.part(dialog.whenGroup, "windows-note"))
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: "rules-app-help"
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    color: Kirigami.Theme.disabledTextColor
                    text: Ui.text(Ui.part(dialog.whenGroup, "app-help"))
                }
                // An expression somebody wrote is shown and kept, where the options would stand.
                ColumnLayout {
                    objectName: "rules-regex"
                    Layout.fillWidth: true
                    // The space the node names before it, beyond the gap of the group above.
                    readonly property real lead: Ui.lead(dialog.regex, dialog.whenGroup ? dialog.whenGroup.gap : null)
                    Layout.topMargin: lead
                    visible: dialog.regex !== null
                    spacing: Ui.space(dialog.regex ? dialog.regex.gap : null)
                    QQC2.Label {
                        textFormat: Text.PlainText
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        font.weight: Ui.weight(dialog.regex)
                        text: Ui.text(dialog.regex)
                    }
                    readonly property var shown: Ui.part(dialog.regex, "shown")
                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: "rules-regex-pattern"
                        Layout.fillWidth: true
                        wrapMode: Text.WrapAnywhere
                        font: Translation.fontFixedWidth
                        text: Ui.text(Ui.part(parent.shown, "pattern")) || Ui.text(Ui.part(dialog.regex, "pattern"))
                    }
                    QQC2.Label {
                        textFormat: Text.PlainText
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: Kirigami.Theme.disabledTextColor
                        text: Ui.text(Ui.part(dialog.regex, "note"))
                    }
                }
                // Which windows of the application the rule means: the options run down in a column.
                ColumnLayout {
                    objectName: "rules-match"
                    Layout.fillWidth: true
                    // The space the node names before it, beyond the gap of the group above.
                    readonly property real lead: Ui.lead(dialog.matchGroup, dialog.whenGroup ? dialog.whenGroup.gap : null)
                    Layout.topMargin: lead
                    visible: dialog.matchGroup !== null
                    spacing: Ui.space(dialog.matchGroup ? dialog.matchGroup.gap : null)
                    QQC2.Label {
                        textFormat: Text.PlainText
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        font.weight: Ui.weight(dialog.matchGroup)
                        text: Ui.text(dialog.matchGroup)
                    }
                    Repeater {
                        model: Ui.parts(dialog.matchGroup, "option")
                        QQC2.RadioButton {
                            required property var modelData
                            objectName: "rules-match-" + modelData.key
                            text: Ui.text(modelData)
                            Accessible.name: text
                            checked: modelData.checked === true
                            autoExclusive: false
                            onCheckedChanged: {
                                if (checked !== (modelData.checked === true))
                                    dialog.controller.toggle(modelData.id, checked);
                                checked = Qt.binding(() => modelData.checked === true);
                            }
                        }
                    }
                }
                ColumnLayout {
                    objectName: "rules-title-group"
                    Layout.fillWidth: true
                    visible: dialog.titleGroup !== null
                    spacing: Ui.space(dialog.titleGroup ? dialog.titleGroup.gap : null)
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: Ui.space(dialog.titleGroup ? dialog.titleGroup.gap : null)

                        QQC2.Label {
                            textFormat: Text.PlainText
                            objectName: "rules-title-label"
                            visible: titleField.entry !== null
                            // The tree's words name the field beside it, not only as a placeholder.
                            text: Ui.text(titleField.entry)
                            Accessible.ignored: true
                        }

                        QQC2.TextField {
                            id: titleField
                            objectName: "rules-title"
                            readonly property var entry: Ui.part(dialog.titleGroup, "entry")
                            Layout.fillWidth: true
                            Accessible.name: Ui.text(entry)
                            onTextChanged: if (entry && text !== (entry.value || "")) dialog.controller.edit(entry.id, text)
                            Binding on text {
                                value: titleField.entry && titleField.entry.value ? titleField.entry.value : ""
                                restoreMode: Binding.RestoreNone
                            }
                        }
                    }
                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: "rules-title-help"
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: Kirigami.Theme.disabledTextColor
                        text: Ui.text(Ui.part(dialog.titleGroup, "help"))
                    }
                }
            }

            // Then: what the rule does.
            ColumnLayout {
                objectName: "rules-editor-then"
                Layout.fillWidth: true
                spacing: Ui.space(dialog.thenGroup ? dialog.thenGroup.gap : null)
                Kirigami.Heading {
                    textFormat: Text.PlainText
                    objectName: "rules-editor-then-title"
                    Layout.fillWidth: true
                    level: Ui.heading(dialog.thenGroup)
                    font.weight: Ui.weight(dialog.thenGroup)
                    wrapMode: Text.Wrap
                    text: Ui.text(dialog.thenGroup)
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: Ui.space(dialog.floatGroup ? dialog.floatGroup.gap : null)
                    QQC2.CheckBox {
                        objectName: "rules-float"
                        readonly property var control: Ui.part(dialog.floatGroup, "switch")
                        text: Ui.text(control)
                        Accessible.name: text
                        onCheckedChanged: {
                            if (control && checked !== (control.checked === true))
                                dialog.controller.toggle(control.id, checked);
                            checked = Qt.binding(() => control && control.checked === true);
                        }
                        Binding on checked {
                            value: Ui.part(dialog.floatGroup, "switch") ? Ui.part(dialog.floatGroup, "switch").checked === true : false
                            restoreMode: Binding.RestoreNone
                        }
                    }
                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: "rules-float-help"
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        color: Kirigami.Theme.disabledTextColor
                        text: Ui.text(Ui.part(dialog.floatGroup, "help"))
                    }
                }
                RowLayout {
                    objectName: "rules-area-line"
                    Layout.fillWidth: true
                    visible: dialog.areaLine !== null
                    spacing: Ui.space(dialog.areaLine ? dialog.areaLine.gap : null)
                    QQC2.CheckBox {
                        objectName: "rules-area"
                        readonly property var control: Ui.part(dialog.areaLine, "switch")
                        text: Ui.text(control)
                        Accessible.name: text
                        onCheckedChanged: {
                            if (control && checked !== (control.checked === true))
                                dialog.controller.toggle(control.id, checked);
                            checked = Qt.binding(() => control && control.checked === true);
                        }
                        Binding on checked {
                            value: Ui.part(dialog.areaLine, "switch") ? Ui.part(dialog.areaLine, "switch").checked === true : false
                            restoreMode: Binding.RestoreNone
                        }
                    }
                    ChoiceBox {
                        objectName: "rules-area-choice"
                        readonly property var choice: Ui.part(dialog.areaLine, "choice")
                        Layout.fillWidth: true
                        enabled: choice ? choice.enabled : false
                        Accessible.name: Ui.text(choice)
                        model: choice ? choice.options.map(option => option.text) : []
                        selected: choice ? (choice.selected ?? -1) : -1
                        onActivated: index => dialog.controller.choose(choice.id, index)
                    }
                }
                QQC2.CheckBox {
                    objectName: "rules-open-in-main"
                    readonly property var control: Ui.part(dialog.thenGroup, "open-in-main")
                    visible: control !== null
                    enabled: control ? control.enabled !== false : false
                    text: Ui.text(control)
                    Accessible.name: text
                    onCheckedChanged: {
                        if (control && checked !== (control.checked === true))
                            dialog.controller.toggle(control.id, checked);
                        checked = Qt.binding(() => control && control.checked === true);
                    }
                    Binding on checked {
                        value: Ui.part(dialog.thenGroup, "open-in-main") ? Ui.part(dialog.thenGroup, "open-in-main").checked === true : false
                        restoreMode: Binding.RestoreNone
                    }
                }
                QQC2.CheckBox {
                    objectName: "rules-sticky"
                    readonly property var control: Ui.part(dialog.thenGroup, "sticky")
                    visible: control !== null
                    enabled: control ? control.enabled !== false : false
                    text: Ui.text(control)
                    Accessible.name: text
                    onCheckedChanged: {
                        if (control && checked !== (control.checked === true))
                            dialog.controller.toggle(control.id, checked);
                        checked = Qt.binding(() => control && control.checked === true);
                    }
                    Binding on checked {
                        value: Ui.part(dialog.thenGroup, "sticky") ? Ui.part(dialog.thenGroup, "sticky").checked === true : false
                        restoreMode: Binding.RestoreNone
                    }
                }
                QQC2.CheckBox {
                    objectName: "rules-open-fullscreen"
                    readonly property var control: Ui.part(dialog.thenGroup, "open-fullscreen")
                    visible: control !== null
                    enabled: control ? control.enabled !== false : false
                    text: Ui.text(control)
                    Accessible.name: text
                    onCheckedChanged: {
                        if (control && checked !== (control.checked === true))
                            dialog.controller.toggle(control.id, checked);
                        checked = Qt.binding(() => control && control.checked === true);
                    }
                    Binding on checked {
                        value: Ui.part(dialog.thenGroup, "open-fullscreen") ? Ui.part(dialog.thenGroup, "open-fullscreen").checked === true : false
                        restoreMode: Binding.RestoreNone
                    }
                }
            }

            // The windows the rule reaches now.
            QQC2.Frame {
                objectName: "rules-reach"
                Layout.fillWidth: true
                visible: dialog.reach !== null
                padding: Ui.space(dialog.reach ? dialog.reach.pad : null)
                background: Rectangle {
                    radius: Translation.measureControlRadius
                    color: "transparent"
                    border.width: Translation.values.measureCardBorder
                    border.color: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutline)
                }
                contentItem: ColumnLayout {
                    spacing: Ui.space(dialog.reach ? dialog.reach.gap : null)
                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: "rules-reach-count"
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                        font.weight: Ui.weight(Ui.part(dialog.reach, "count"))
                        text: Ui.text(Ui.part(dialog.reach, "count"))
                    }
                    Repeater {
                        model: Ui.parts(dialog.reach, "window")
                        QQC2.Label {
                            textFormat: Text.PlainText
                            required property var modelData
                            objectName: "rules-reach-window-" + modelData.key
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                            text: modelData.text
                        }
                    }
                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: "rules-reach-hint"
                        Layout.fillWidth: true
                        visible: Ui.part(dialog.reach, "hint") !== null
                        wrapMode: Text.Wrap
                        color: Kirigami.Theme.disabledTextColor
                        text: Ui.text(Ui.part(dialog.reach, "hint"))
                    }
                }
            }

            // Apply to the windows open now.
            ColumnLayout {
                Layout.fillWidth: true
                spacing: Ui.space(dialog.apply ? dialog.apply.gap : null)
                QQC2.CheckBox {
                    objectName: "rules-apply-existing"
                    readonly property var control: Ui.part(dialog.apply, "switch")
                    enabled: control ? control.enabled : false
                    text: Ui.text(control)
                    Accessible.name: text
                    onCheckedChanged: {
                        if (control && checked !== (control.checked === true))
                            dialog.controller.toggle(control.id, checked);
                        checked = Qt.binding(() => control && control.checked === true);
                    }
                    Binding on checked {
                        value: Ui.part(dialog.apply, "switch") ? Ui.part(dialog.apply, "switch").checked === true : false
                        restoreMode: Binding.RestoreNone
                    }
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: "rules-apply-help"
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    color: Kirigami.Theme.disabledTextColor
                    text: Ui.text(Ui.part(dialog.apply, "help"))
                }
            }

            // Why the last save failed: the fields stay as typed.
            Kirigami.InlineMessage {
                objectName: "rules-refusal"
                Layout.fillWidth: true
                visible: dialog.failure !== null
                type: Kirigami.MessageType.Error
                text: dialog.failure ? (dialog.failure.accessibleName ?? "") : ""
                Accessible.role: Accessible.AlertMessage
                Accessible.name: text
            }
        }

    RowLayout {
            objectName: "rules-editor-footer"
            spacing: Ui.space(dialog.footerNode ? dialog.footerNode.gap : null)
            QQC2.Label {
                textFormat: Text.PlainText
                objectName: "rules-needs"
                Layout.fillWidth: true
                Layout.margins: Translation.values.spacingRelated
                wrapMode: Text.Wrap
                color: Kirigami.Theme.disabledTextColor
                text: Ui.text(Ui.part(dialog.footerNode, "reason"))
            }
            QQC2.Button {
                id: cancelButton
            objectName: "rules-cancel"
                readonly property var actionNode: Ui.part(dialog.footerNode, "cancel")
                text: Ui.text(actionNode)
                Accessible.name: text
                onClicked: dialog.controller.press(actionNode.id)
            }
            ActionButton {
                id: saveButton
            objectName: "rules-save"
            KeyNavigation.tab: appField
                readonly property var actionNode: Ui.part(dialog.footerNode, "save")
                Layout.margins: Translation.values.spacingRelated
                enabled: actionNode ? actionNode.enabled : false
                // The button Enter presses is the one the core names for the editor.
                primary: !!actionNode && actionNode.id === dialog.node.defaultButton
                text: Ui.text(actionNode)
                Accessible.name: text
                onClicked: dialog.controller.press(actionNode.id)
            }
        }
    }
}
