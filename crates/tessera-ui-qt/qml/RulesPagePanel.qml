// SPDX-License-Identifier: GPL-3.0-or-later
// RulesPagePanel.qml
// The "Rules" page: the tree `tessera_ui` declares for it (`pages::rules`), drawn, and the rule
// editor of `pages::rule_editor` inline in the list. The button that adds a rule, the test of a
// window against the rules, the two lists of rules, the default for the windows no rule names.
// Every decision is `RulesController`'s: this file draws the nodes it is given and tells the
// controller what the reader did to one. The row of a list, the tester and the editor
// are components of their own.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

QQC2.ScrollView {
    id: root
    objectName: "rules-page"

    property var model: ({ tree: null, dialog: null, drawn: null, notice: null, heard: ({ seq: 0, text: "", focus: "" }), orderHint: null, orderReasons: [] })

    // The compact window has no room for the wide form of the page: its lines stack.
    readonly property bool compact: Ui.compact
    // The window the page floats its notices through, read from the root: an attached property
    // belongs to the scope object, and a handler's scope object is not an item.
    readonly property var host: QQC2.ApplicationWindow.window

    readonly property var page: model.tree
    readonly property string nodeId: page ? page.id.substring(0, page.id.lastIndexOf("/")) : ""
    readonly property var editor: model.dialog
    readonly property var drawn: model.drawn
    readonly property var pageHead: Ui.part(page, "page-head")
    readonly property var pageHeadLine: Ui.part(pageHead, "line")
    readonly property var newRule: Ui.part(pageHeadLine, "new") ?? Ui.part(page, "new")
    // The title row's slot the New rule button moves into (set by the window).
    property Item headerSlot: null
    readonly property var tester: Ui.part(page, "test")
    readonly property var others: Ui.part(page, "others")
    readonly property var othersCard: Ui.part(others, "card")
    readonly property var lists: page ? page.children.filter(child => child.name === "areas" || child.name === "exceptions") : []

    Layout.fillWidth: true
    Layout.fillHeight: true
    contentWidth: availableWidth
    // The rows scrolled past the top stop at the header: the page does not draw over it.
    clip: true

    function reload() {
        rules.load();
    }

    function press(id) {
        rules.press(id);
    }

    // The control of the page that stands for the node `id`: the one that names it in `nodeId`.
    function nodeItem(item, id) {
        if (item.nodeId === id && item.visible)
            return item;
        for (const child of item.children) {
            const found = root.nodeItem(child, id);
            if (found)
                return found;
        }
        return null;
    }

    // Follow the search anchors of the rendered tree. The window scrolls the
    // focused control into view once the page has finished laying out.
    // The core hears the answer first: it lets go of the row of the page in the sidebar.
    function reveal(anchor) {
        rules.reveal(anchor);
        Qt.callLater(() => {
            const item = root.searchControl(anchor);
            if (item && item.visible && item.enabled)
                item.forceActiveFocus();
        });
    }

    function searchControl(anchor) {
        if (small.switchNode?.searchAnchor === anchor)
            return floatSmall;
        if (small.thresholdNode?.searchAnchor === anchor)
            return SettingsPolicy.revealThreshold(threshold.enabled) ? threshold : floatSmall;
        for (const option of modes.parts) {
            if (option.searchAnchor === anchor)
                return Ui.named(modes, "rules-mode-" + option.key);
        }
        for (const group of root.lists) {
            if (Ui.part(group, "list")?.searchAnchor === anchor) {
                const prefix = "rules-" + group.name;
                const hasRow = Ui.named(body, prefix + "-row-0") !== null;
                return Ui.named(body, prefix + SettingsPolicy.ruleListAnchor(hasRow));
            }
        }
        return null;
    }

    // What the last input said, for the screen reader, and where it sent the focus: the page
    // is drawn again first, so the control exists when the focus goes to it.
    property string spoken: ""
    function hear(heard) {
        root.spoken = heard.text;
        if (heard.focus === "")
            return;
        Qt.callLater(() => {
            const item = root.nodeItem(body, heard.focus);
            if (item)
                (item.focusTarget ?? item).forceActiveFocus();
        });
    }

    RulesController {
        id: rules
        objectName: "rules-controller"
        onDataChanged: {
            const next = JSON.parse(data);
            // A page notice floats once, when the core gives it another identity; one the core
            // expired leaves the window with it.
            const shown = root.model.notice;
            const noticed = next.notice !== null && (shown === null || next.notice.id !== shown.id || next.notice.text !== shown.text);
            const heard = next.heard.seq !== root.model.heard.seq ? next.heard : null;
            Ui.redraw(body, () => { root.model = next; });
            if (heard)
                root.hear(heard);
            const window = root.host;
            if (noticed && window && window.say) {
                const undoId = next.notice.undoId;
                window.say(next.notice, undoId === "" ? null : () => root.press(undoId), "rules-undo", next.notice.id);
            } else if (next.notice === null && shown !== null && window && window.closePageToast) {
                window.closePageToast();
            }
        }
    }

    Component.onCompleted: {
        // The scrolling view answers to a name, as the About page's does (evidence scrolls it).
        contentItem.objectName = "rules-view";
        Ui.host = QQC2.ApplicationWindow.window ?? Ui.host;
        Bus.attach();
        reload();
    }

    Connections {
        target: Bus
        function onRefresh() { root.reload(); }
        function onRendered() { rules.render(); }
    }

    ColumnLayout {
        id: body
        readonly property string nodeId: root.page ? root.page.id : ""
        width: root.availableWidth
        spacing: Ui.space(root.page ? root.page.gap : null)

        // What the last input said (saved, removed, moved, brought back), for the screen reader.
        QQC2.Label {
            textFormat: Text.PlainText
            readonly property string nodeId: root.page ? root.page.id + "/said" : ""
            readonly property bool placesItself: true
            objectName: "rules-announcement"
            Layout.fillWidth: true
            visible: root.spoken !== ""
            text: root.spoken
            wrapMode: Text.Wrap
            color: Ui.mutedText
            Accessible.role: Accessible.StatusBar
            Accessible.name: text
        }

        // Right of the title in the wide window: the title row's slot holds the button, so it
        // leaves the scrolling body; the compact window keeps it under the text.
        RowLayout {
            readonly property string nodeId: root.compact ? (root.pageHead?.id ?? "") : ""
            readonly property bool placesItself: true
            Layout.fillWidth: root.compact
            Layout.alignment: root.compact ? Qt.AlignLeft : Qt.AlignRight
            parent: !root.compact && root.headerSlot ? root.headerSlot : body
            visible: root.newRule !== null

            ActionButton {
                id: newButton
                objectName: "rules-new"
                readonly property string nodeId: root.newRule ? root.newRule.id : ""
                Layout.preferredHeight: Translation.values.controlRegular
                icon.source: Ui.symbolSource(root.newRule?.symbolArt, Ui.dark, Screen.devicePixelRatio)
                icon.color: "transparent"
                icon.width: Translation.iconSmall
                icon.height: Translation.iconSmall
                text: Ui.text(root.newRule)
                primary: root.newRule?.prominent === true
                Accessible.name: text
                onClicked: {
                    root.press(root.newRule.id);
                    ruleEditor.start();
                }
            }
        }

        // Which rule does what to a window: the first open window is tested until another is
        // picked, and the verdict says what the rules do to it.
        RuleTester {
            node: root.tester
            drawn: root.drawn
            controller: rules
        }

        // The rule editor `pages::rule_editor` declares, inline in the list as the prototype
        // draws it on KDE: no header, Cancel and Save at its foot.
        RuleEditor {
            id: ruleEditor
            readonly property string nodeId: root.page ? root.page.id + "/editor" : ""
            readonly property bool placesItself: true
            node: root.editor
            controller: rules
        }

        // The workspace rules, then the exceptions: a title, what the list is, its rows in one
        // card, or what an empty list says.
        Repeater {
            model: root.lists
            ColumnLayout {
                readonly property string nodeId: modelData?.id ?? ""
                id: block
                required property var modelData
                readonly property var listNode: Ui.part(modelData, "list")
                readonly property var rows: Ui.parts(listNode, "row")
                readonly property var empty: Ui.part(listNode, "empty") ?? Ui.part(modelData, "empty")
                readonly property var headingNode: Ui.part(modelData, "heading")
                readonly property var hintGroup: Ui.part(modelData, "hint")
                readonly property var hintSentence: Ui.part(hintGroup, "sentence")
                readonly property var hintMore: Ui.part(hintGroup, "more")
                readonly property string hintText: hintSentence ? (Ui.text(hintSentence) + (hintMore ? " " + Ui.text(hintMore) : "")).trim() : Ui.text(hintGroup)
                objectName: "rules-" + modelData.name
                Layout.fillWidth: true
                spacing: Ui.space(modelData.gap)

                // The title with the rule that runs from it to the right edge (`.group>h3`).
                RowLayout {
                    Layout.fillWidth: true
                    spacing: Translation.values.spacingRelated
                    Kirigami.Heading {
                        textFormat: Text.PlainText
                        readonly property string nodeId: block.headingNode?.id ?? ""
                        objectName: "rules-" + block.modelData.name + "-title"
                        Layout.fillWidth: false
                        Layout.maximumWidth: block.width
                        level: Ui.heading(block.headingNode)
                        font.pointSize: Translation.fontPointSizeBody
                        font.weight: Ui.weight(block.headingNode)
                        wrapMode: Text.Wrap
                        text: Ui.text(block.headingNode)
                    }
                    Rectangle { Layout.fillWidth: true; Layout.alignment: Qt.AlignVCenter; implicitHeight: Translation.values.measureHairline; color: Ui.borderColor }
                }
                Flow {
                    readonly property string nodeId: block.hintGroup?.id ?? ""
                    id: hint
                    objectName: "rules-" + block.modelData.name + "-hint"
                    readonly property string text: block.hintText
                    readonly property bool usesKeycaps: rules.usesOrderKeycaps(block.modelData.name, root.model.orderHint != null)
                    Layout.fillWidth: true
                    spacing: Translation.values.spacingTight

                    QQC2.Label {
                        textFormat: Text.PlainText
                        readonly property string nodeId: block.hintSentence?.id ?? ""
                        visible: block.hintSentence !== null
                        width: parent.width
                        wrapMode: Text.Wrap
                        color: Ui.mutedText
                        text: Ui.text(block.hintSentence)
                    }
                    // How to change the order: drawn once, with its key caps where it has any, and
                    // read as the one sentence of the core.
                    Flow {
                        readonly property string nodeId: block.hintMore?.id ?? ""
                        objectName: hint.objectName + "-more"
                        visible: block.hintMore !== null || block.hintSentence === null
                        width: parent.width
                        spacing: parent.spacing
                        Accessible.role: Accessible.StaticText
                        Accessible.name: Ui.text(block.hintMore ?? block.hintGroup)
                        Repeater {
                            model: hint.usesKeycaps ? root.model.orderHint : []
                            Loader {
                                required property var modelData
                                // Words longer than the line wrap in it.
                                width: item ? Math.min(item.implicitWidth, parent.width) : 0
                                sourceComponent: modelData.key ? keycapComponent : proseComponent
                            }
                        }
                        QQC2.Label {
                            textFormat: Text.PlainText
                            visible: !hint.usesKeycaps
                            width: parent.width
                            wrapMode: Text.Wrap
                            color: Ui.mutedText
                            text: Ui.text(block.hintMore ?? block.hintGroup)
                            Accessible.ignored: true
                        }
                    }

                    // The words of a keycap and of the prose around it share one baseline: each
                    // part is lowered by what its own ascent leaves short of the other's.
                    FontMetrics { id: keyMetrics; font: Kirigami.Theme.smallFont }
                    FontMetrics { id: proseMetrics; font: Kirigami.Theme.defaultFont }
                    readonly property real keyBase: Translation.measureKeyHintBlockInset + keyMetrics.ascent

                    Component {
                        id: keycapComponent
                        QQC2.Label {
                            textFormat: Text.PlainText
                            text: modelData.text
                            Accessible.ignored: true
                            font: Kirigami.Theme.smallFont
                            color: Kirigami.Theme.textColor
                            leftPadding: Translation.measureKeyHintInlineInset
                            rightPadding: Translation.measureKeyHintInlineInset
                            topPadding: Translation.measureKeyHintBlockInset + Math.max(0, proseMetrics.ascent - hint.keyBase)
                            bottomPadding: Translation.measureKeyHintBlockInset
                            background: Rectangle {
                                radius: Translation.measureKeyHintRadius
                                color: Translation.colorField
                                border.width: Translation.values.measureCardBorder
                                border.color: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityHint)
                            }
                        }
                    }

                    Component {
                        id: proseComponent
                        QQC2.Label {
                            textFormat: Text.PlainText
                            objectName: hint.objectName + "-words"
                            text: modelData.text.trim()
                            wrapMode: Text.Wrap
                            Accessible.ignored: true
                            color: Ui.mutedText
                            visible: text !== ""
                            topPadding: Math.max(0, hint.keyBase - proseMetrics.ascent)
                        }
                    }
                }
                ColumnLayout {
                    readonly property string nodeId: block.listNode?.id ?? ""
                    objectName: "rules-" + block.modelData.name + "-list"
                    Layout.fillWidth: true
                    spacing: Translation.spacingNone
                    Repeater {
                        model: block.rows
                        RuleRow {
                            group: block.modelData.name
                            drawn: root.drawn
                            compact: root.compact
                            orderReasons: root.model.orderReasons ?? []
                            controller: rules
                            onEditAsked: ruleEditor.start()
                        }
                    }
                }
                // An empty list says so, centred, with what to do.
                ColumnLayout {
                    readonly property string nodeId: block.empty?.id ?? ""
                    objectName: "rules-" + block.modelData.name + "-empty"
                    Layout.fillWidth: true
                    Layout.margins: Translation.values.spacingSection
                    visible: block.empty !== null
                    QQC2.Label {
                        textFormat: Text.PlainText
                        readonly property string nodeId: Ui.part(block.empty, "title")?.id ?? ""
                        Layout.fillWidth: true
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.Wrap
                        font.weight: Ui.weight(Ui.part(block.empty, "title"))
                        text: Ui.text(Ui.part(block.empty, "title")) || Ui.text(block.empty)
                    }
                    QQC2.Label {
                        textFormat: Text.PlainText
                        readonly property string nodeId: Ui.part(block.empty, "hint")?.id ?? ""
                        Layout.fillWidth: true
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.Wrap
                        color: Ui.mutedText
                        text: Ui.text(Ui.part(block.empty, "hint"))
                    }
                    QQC2.Button {
                        objectName: "rules-" + block.modelData.name + "-empty-action"
                        Layout.alignment: Qt.AlignHCenter
                        readonly property var actionNode: Ui.part(block.empty, "action")
                        readonly property string nodeId: actionNode ? actionNode.id : ""
                        visible: actionNode !== null
                        text: Ui.text(actionNode)
                        onClicked: root.press(actionNode.id)
                    }
                }
            }
        }

        // The default for the windows no rule names: one radio each, with its help, and what the
        // default makes of the exceptions.
        ColumnLayout {
            readonly property string nodeId: root.others?.id ?? ""
            id: othersBlock
            objectName: "rules-others"
            Layout.fillWidth: true
            visible: root.others !== null
            spacing: Ui.space(root.others ? root.others.gap : null)

            // The title with the rule that runs from it to the right edge (`.group>h3`).
            RowLayout {
                Layout.fillWidth: true
                spacing: Translation.values.spacingRelated
                Kirigami.Heading {
                    textFormat: Text.PlainText
                    objectName: "rules-others-title"
                    Layout.fillWidth: false
                    Layout.maximumWidth: othersBlock.width
                    level: Ui.heading(root.others)
                    font.pointSize: Translation.fontPointSizeBody
                    font.weight: Ui.weight(root.others)
                    wrapMode: Text.Wrap
                    text: Ui.text(root.others)
                }
                Rectangle { Layout.fillWidth: true; Layout.alignment: Qt.AlignVCenter; implicitHeight: Translation.values.measureHairline; color: Ui.borderColor }
            }
            FormListCard {
                readonly property string nodeId: root.othersCard?.id ?? ""
                id: settingsCard
                Layout.fillWidth: true
                visible: root.othersCard !== null
                readonly property var mode: Ui.part(root.othersCard, "mode")
                readonly property var defaultNote: Ui.part(mode, "default-note") ?? Ui.part(root.others, "default-note")

                // The windows below a size float, as Plasma form row: the label, closed
                // by its colon and aligned right, takes the left 40 %; the size with its unit and the
                // switch, then the help. The compact window keeps the line: the label with the help under
                // it, both aligned left, and the controls at the end.
                Item {
                    readonly property string nodeId: small.group?.id ?? ""
                    readonly property bool placesItself: true
                    readonly property int columns: small.columns
                    objectName: "rules-small-windows"
                    Layout.fillWidth: true
                    implicitHeight: small.implicitHeight + 2 * Ui.formRowPadding
                    visible: small.group !== null

                    GridLayout {
                        id: small
                        x: Ui.formRowPaddingInline
                        y: Ui.formRowPadding
                        width: parent.width - 2 * x
                        readonly property var group: Ui.part(root.othersCard, "small-windows")
                        readonly property var switchNode: Ui.part(group, "switch")
                        readonly property var thresholdNode: Ui.part(group, "threshold")
                        columns: root.compact ? 2 : 3
                        columnSpacing: root.compact ? Translation.values.spacingRowCompact : Translation.values.spacingRelated
                        rowSpacing: Translation.values.spacingRowDescription
                        QQC2.Label {
                            textFormat: Text.PlainText
                            objectName: "rules-small-windows-label"
                            Layout.row: 0
                            Layout.column: 0
                            Layout.alignment: Qt.AlignVCenter
                            Layout.fillWidth: root.compact
                            Layout.preferredWidth: root.compact ? -1 : Math.floor(small.width * Translation.values.measureFormLabelPercent / 100)
                            Layout.maximumWidth: root.compact ? Number.POSITIVE_INFINITY : Layout.preferredWidth
                            horizontalAlignment: root.compact ? Text.AlignLeft : Text.AlignRight
                            wrapMode: Text.Wrap
                            text: (Bus.revision, TextCatalog.formLabel(Ui.text(small.group), false))
                            Accessible.ignored: true
                        }
                        RowLayout {
                            Layout.row: 0
                            Layout.column: 1
                            Layout.rowSpan: root.compact ? 2 : 1
                            Layout.alignment: Qt.AlignLeft | Qt.AlignVCenter
                            spacing: Ui.space(small.switchNode ? small.switchNode.lead : null)
                            QQC2.SpinBox {
                                readonly property string nodeId: small.thresholdNode?.id ?? ""
                                id: threshold
                                // A box-only number has no visible step controls.
                                up.indicator: null
                                down.indicator: null
                                readonly property int numberStep: up.indicator || down.indicator ? stepSize : 0
                                objectName: "rules-small-windows-threshold"
                                readonly property var number: small.thresholdNode ? small.thresholdNode.number : null
                                enabled: small.thresholdNode ? small.thresholdNode.enabled : false
                                // QML's `int` ends below the core's u32 range: the range is cut to what the control holds.
                                from: number ? Math.max(number.low, -2147483648) : 0
                                to: number ? Math.min(number.high, 2147483647) : 0
                                stepSize: number ? number.step : 1
                                editable: true
                                Accessible.name: Ui.text(small.thresholdNode)
                                Accessible.description: Ui.spoken(small.thresholdNode)
                                onValueModified: if (small.thresholdNode) rules.number(small.thresholdNode.id, value)
                                // Any text is typed: the page decides, and the box shows its draft until
                                // the reader corrects it or leaves with Escape.
                                validator: null
                                valueFromText: (text, locale) => value
                                function showPage() {
                                    contentItem.text = number ? (number.draft !== null ? number.draft : String(number.value)) : "";
                                }
                                onNumberChanged: showPage()
                                // Escape goes to the page with no node; one the page does not take closes the window.
                                Keys.onEscapePressed: {
                                    if (!rules.escape())
                                        root.host.close();
                                    showPage();
                                }
                                Connections {
                                    target: threshold.contentItem
                                    function onEditingFinished() {
                                        if (small.thresholdNode)
                                            rules.edit(small.thresholdNode.id, threshold.contentItem.text);
                                    }
                                }
                                // The value is the page's once the range holds it: a value set before the
                                // range arrived would be clamped to it.
                                Binding on value {
                                    value: threshold.number ? threshold.number.value : 0
                                    when: threshold.number !== null && threshold.to >= threshold.number.value && threshold.from <= threshold.number.value
                                    restoreMode: Binding.RestoreNone
                                }
                            }
                            QQC2.Label {
                                textFormat: Text.PlainText
                                readonly property string nodeId: Ui.part(small.group, "unit")?.id ?? ""
                                objectName: "rules-small-windows-unit"
                                text: Ui.text(Ui.part(small.group, "unit"))
                            }
                            PillSwitch {
                                readonly property string nodeId: small.switchNode?.id ?? ""
                                id: floatSmall
                                objectName: "rules-small-windows-switch"
                                Accessible.name: Ui.text(small.switchNode)
                                onCheckedChanged: {
                                    const node = small.switchNode;
                                    if (node && checked !== (node.checked === true))
                                        rules.toggle(node.id, checked);
                                    checked = Qt.binding(() => small.switchNode && small.switchNode.checked === true);
                                }
                                Binding on checked {
                                    value: small.switchNode ? small.switchNode.checked === true : false
                                    restoreMode: Binding.RestoreNone
                                }
                            }
                        }
                        QQC2.Label {
                            textFormat: Text.PlainText
                            readonly property string nodeId: Ui.part(small.group, "description")?.id ?? ""
                            objectName: "rules-small-windows-help"
                            Layout.row: root.compact ? 1 : 0
                            Layout.column: root.compact ? 0 : 2
                            Layout.fillWidth: true
                            Layout.alignment: Qt.AlignVCenter
                            wrapMode: Text.Wrap
                            color: Ui.mutedText
                            text: Ui.text(Ui.part(small.group, "description"))
                        }
                        // Why the size is off, under the help.
                        QQC2.Label {
                            textFormat: Text.PlainText
                            objectName: "rules-small-windows-reason"
                            Layout.row: root.compact ? 2 : 1
                            Layout.column: root.compact ? 0 : 2
                            Layout.fillWidth: true
                            visible: text !== ""
                            wrapMode: Text.Wrap
                            color: Ui.mutedText
                            text: Ui.text(Ui.part(small.group, "reason"))
                        }
                    }
                }

                // One row: its title, its options and what the choice does.
                ColumnLayout {
                    readonly property string nodeId: settingsCard.mode?.id ?? ""
                    readonly property bool placesItself: true
                    objectName: "settings-row-rules-mode"
                    Layout.fillWidth: true
                    spacing: Translation.spacingNone

                    QQC2.Label {
                        textFormat: Text.PlainText
                        Layout.fillWidth: true
                        Layout.leftMargin: Ui.formRowPaddingInline
                        Layout.rightMargin: Ui.formRowPaddingInline
                        Layout.topMargin: Ui.formRowPadding
                        // The padding above the options is part of the gap the core declares.
                        Layout.bottomMargin: Ui.space(settingsCard.mode?.gap) - modes.padV
                        objectName: "rules-mode-title"
                        wrapMode: Text.Wrap
                        text: Ui.text(settingsCard.mode)
                        Accessible.ignored: true
                    }
                    RadioRow {
                        id: modes
                            optionNodes: parts
                        objectName: "rules-mode"
                        Layout.fillWidth: true
                        readonly property var parts: Ui.parts(settingsCard.mode, "option")
                        options: parts.map(part => part.text)
                        optionNames: parts.map(part => "rules-mode-" + part.key)
                        descriptions: parts.map(part => Ui.text(Ui.part(part, "hint")))
                        selected: parts.findIndex(part => part.checked === true)
                        // Choosing a radio sets it; the page decides what the other one becomes.
                        onChosen: position => rules.toggle(parts[position].id, true)
                    }
                    QQC2.Label {
                        textFormat: Text.PlainText
                        readonly property string nodeId: settingsCard.defaultNote?.id ?? ""
                        objectName: "rules-default-note"
                        Layout.fillWidth: true
                        Layout.leftMargin: Ui.formRowPaddingInline
                        Layout.rightMargin: Ui.formRowPaddingInline
                        // The padding under the options is part of the lead the core declares.
                        Layout.topMargin: Ui.space(settingsCard.defaultNote?.lead) - modes.padV
                        Layout.bottomMargin: Ui.formRowPadding
                        visible: settingsCard.defaultNote !== null
                        wrapMode: Text.Wrap
                        font: Kirigami.Theme.smallFont
                        color: Ui.mutedText
                        text: Ui.text(settingsCard.defaultNote)
                    }
                }
            }
        }
    }
}
