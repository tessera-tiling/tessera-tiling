// SPDX-License-Identifier: GPL-3.0-or-later
// ShortcutsPanel.qml
// The "Shortcuts" page: the tree `tessera_ui` declares for it (`pages::shortcuts`), drawn. The
// filters, the search, one row per command with a recorder and its "More" menu, what holds a
// combination and why the last one was refused, and the base combinations. Every decision is
// `ShortcutsController`'s: this file draws the nodes it is given and tells the controller what
// the reader did to one. The keys in flight of a recording stay in KDE's own
// `KeySequenceItem` until it hands the combination over as the row's text; the entry keeps its
// caret and its selection.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import QtQuick.Shapes
import org.kde.kirigami as Kirigami
import org.kde.kquickcontrols as KQuickControls
import app.tesseratiling.tessera

QQC2.ScrollView {
    id: root
    objectName: "shortcuts-page"

    property var model: ({ tree: null, drawn: null, heard: ({ seq: 0, text: "", focus: "" }) })

    // The window the page floats its notices through, read from the root: an attached property
    // belongs to the scope object, and a handler's scope object is not an item.
    readonly property var host: QQC2.ApplicationWindow.window
    // The compact window has no room for the wide form of the page: its rows stack.
    readonly property bool compact: !!(host && host.compact)

    readonly property var page: model.tree
    readonly property string nodeId: page ? page.id.substring(0, page.id.lastIndexOf("/")) : ""
    readonly property var drawn: model.drawn
    readonly property var pageHead: Ui.part(page, "page-head")
    readonly property var pageHeadLine: Ui.part(pageHead, "line")
    // The title row's slot the guide button moves into (set by the window).
    property Item headerSlot: null
    readonly property var filterRow: Ui.part(page, "filter-row")
    readonly property var filters: Ui.part(filterRow, "filters")
    readonly property var search: Ui.part(filterRow, "search")
    readonly property var conflicts: Ui.part(page, "banner")
    readonly property var commands: Ui.part(page, "list")
    readonly property var empty: Ui.part(page, "empty")
    readonly property var bases: Ui.part(page, "bases")
    // The notice the core raises while a row records ("Recording. Press the combination."): the
    // window floats it, as it does for a saved edit.
    readonly property var recordingNotice: Ui.part(page, "toast")
    readonly property bool recordingNoticed: recordingNotice !== null
    function noticeRecording() {
        if (recordingNoticed && host)
            host.say({ text: Ui.text(recordingNotice), undo: "", failure: false, undoId: "" }, null, "");
    }
    onRecordingNoticedChanged: noticeRecording()

    Layout.fillWidth: true
    Layout.fillHeight: true
    contentWidth: availableWidth

    function reload() {
        shortcuts.load();
    }

    function press(id) {
        shortcuts.press(id);
    }

    // A search answer names `anchor`: the core opens the fold that holds it.
    function reveal(anchor) {
        shortcuts.reveal(anchor);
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

    // What the last input said, for the screen reader, and where it sent the focus: the page is
    // drawn again first, so the control exists when the focus goes to it.
    property string spoken: ""
    function hear(heard) {
        root.spoken = heard.text;
        if (root.spoken !== "")
            Accessible.announce(root.spoken, Accessible.Polite);
        if (heard.focus === "")
            return;
        Qt.callLater(() => {
            const item = root.nodeItem(body, heard.focus);
            if (item)
                item.forceActiveFocus();
        });
    }

    function choose(id, index) {
        shortcuts.choose(id, index);
    }

    // The combination as `KeySequenceItem` reads it (`TextCatalog.sequence`); what it records goes back
    // as the row's text (`TextCatalog.accelerator`), the same a typed combination would send.
    function sequenceOf(node) {
        return TextCatalog.sequence(node && node.value ? node.value : "");
    }

    function keycapsOf(sequence) {
        const value = String(sequence || "");
        const accelerator = value === "" ? "" : TextCatalog.accelerator(value);
        return TextCatalog.keycapTitles(accelerator);
    }

    // The change a recording hands over: the combination, or nothing for a press that is no
    // combination (the control shows the row's combination again). The empty text is the
    // control's clear button: the shortcut is off.
    function recorded(id, sequence) {
        const accelerator = sequence === "" ? "" : TextCatalog.accelerator(String(sequence));
        if (sequence !== "" && accelerator === "")
            return;
        shortcuts.edit(id, accelerator);
    }

    ShortcutsController {
        id: shortcuts
        objectName: "shortcuts-controller"
        onDataChanged: {
            const next = JSON.parse(data);
            const heard = next.heard.seq !== root.model.heard.seq ? next.heard : null;
            Ui.redraw(body, () => { root.model = next; });
            if (heard)
                root.hear(heard);
        }
    }

    Component.onCompleted: {
        Bus.attach();
        reload();
        noticeRecording();
    }

    Connections {
        target: Bus
        function onRefresh() { root.reload(); }
        function onRendered() { shortcuts.render(); }
    }

    // One command: its name, the recorder, the menu, who holds its combination and why the last
    // one was refused.
    component CommandRow: Item {
        readonly property string nodeId: modelData?.id ?? ""
        readonly property bool placesItself: true
        id: row
        required property int index
        readonly property var modelData: root.commands && root.commands.children && index >= 0 && index < root.commands.children.length ? root.commands.children[index] : ({ key: "", text: "", position: 0, stack: false })
        readonly property var controlsNode: Ui.part(modelData, "controls")
        readonly property var recorder: Ui.part(controlsNode, "recorder")
        readonly property var more: Ui.part(controlsNode, "more")
        readonly property var change: Ui.part(controlsNode, "change")
        readonly property var cancel: Ui.part(controlsNode, "cancel")
        readonly property var conflict: Ui.part(modelData, "conflict")
        // Another command of the page holds the same combination.
        readonly property var collision: Ui.part(modelData, "internal-collision")
        readonly property var duplicate: Ui.part(collision, "duplicate")
        readonly property var swap: Ui.part(collision, "swap")
        readonly property var refusal: Ui.part(modelData, "refusal")
        objectName: "shortcuts-row-" + modelData.key
        Layout.fillWidth: true
        // `.sc-row` and `kbd`: the core declares their padding, gap, least height and shape.
        readonly property var look: root.drawn.shortcutRow
        readonly property var cap: root.drawn.keycap
        implicitHeight: Math.max(grid.implicitHeight + 2 * look.paddingBlock, look.minHeight ?? 0)

        // the rows of the list are one card, drawn with the card values of tessera-ui.
        CardSegment {
            position: row.modelData.position
            card: root.drawn.card
            // `.sc-row.rec`: the row that records wears the accent over its card (9%).
            tint: recorder.recording ? Qt.alpha(Translation.colorAccent, Translation.opacityRecordingTint) : "transparent"
        }

        GridLayout {
            id: grid
            anchors.fill: parent
            anchors.leftMargin: row.look.paddingInline
            anchors.rightMargin: row.look.paddingInline
            anchors.topMargin: row.look.paddingBlock
            anchors.bottomMargin: row.look.paddingBlock
            readonly property bool narrow: root.compact && row.modelData.stack
            columns: narrow ? 1 : 2
            columnSpacing: row.look.gap ?? Translation.values.spacingTight
            rowSpacing: row.look.gap ?? Translation.values.spacingTight

            ColumnLayout {
                objectName: "shortcuts-names-" + row.modelData.key
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignVCenter
                spacing: Translation.values.spacingTight
                QQC2.Label {
                    textFormat: Text.PlainText
                    id: nameLabel
                    objectName: "shortcuts-name-" + row.modelData.key
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                    verticalAlignment: Text.AlignVCenter
                    font.weight: Font.Normal
                    text: Ui.text(row.modelData)
                    Accessible.ignored: true
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    readonly property string nodeId: row.conflict?.id ?? ""
                    objectName: "shortcuts-conflict-" + row.modelData.key
                    Layout.fillWidth: true
                    // `.sc-row.rec` shows no conflict (the prototype swaps it for the recording error).
                    visible: row.conflict !== null && !recorder.recording
                    wrapMode: Text.Wrap
                    color: Kirigami.Theme.negativeTextColor
                    text: Ui.text(row.conflict)
                    Accessible.name: text
                    Accessible.role: Accessible.AlertMessage
                }
                Flow {
                    readonly property string nodeId: row.collision ? row.collision.id : ""
                    Layout.fillWidth: true
                    visible: row.collision !== null
                    spacing: Ui.space(row.collision ? row.collision.gap : null)
                    RowLayout {
                        width: Math.min(implicitWidth, parent.width)
                        height: Math.max(implicitHeight, swapButton.height)
                        spacing: Translation.values.spacingTight
                        Kirigami.Icon {
                            source: Ui.symbol(row.duplicate ? row.duplicate.symbol : "")
                            isMask: true
                            color: Kirigami.Theme.neutralTextColor
                            Layout.preferredWidth: Translation.iconSmall
                            Layout.preferredHeight: Translation.iconSmall
                            Accessible.ignored: true
                        }
                        QQC2.Label {
                            textFormat: Text.PlainText
                            objectName: "shortcuts-duplicate-" + row.modelData.key
                            readonly property string nodeId: row.duplicate ? row.duplicate.id : ""
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                            color: Kirigami.Theme.neutralTextColor
                            text: Ui.text(row.duplicate)
                            Accessible.name: text
                            Accessible.role: Accessible.StaticText
                        }
                    }
                    QQC2.Button {
                        id: swapButton
                        objectName: "shortcuts-swap-" + row.modelData.key
                        readonly property string nodeId: row.swap ? row.swap.id : ""
                        text: Ui.text(row.swap)
                        Accessible.name: text
                        onClicked: root.press(row.swap.id)
                    }
                }
                QQC2.Label {
                    textFormat: Text.PlainText
                    readonly property string nodeId: row.refusal?.id ?? ""
                    objectName: "shortcuts-refusal-" + row.modelData.key
                    Layout.fillWidth: true
                    visible: row.refusal !== null
                    wrapMode: Text.Wrap
                    color: Kirigami.Theme.negativeTextColor
                    text: Ui.text(row.refusal)
                    Accessible.name: text
                    Accessible.role: Accessible.AlertMessage
                }
            }

            // The recorder and the menu share a line; the menu goes under the recorder when the
            // line is full.
            Flow {
                readonly property string nodeId: row.controlsNode?.id ?? ""
                id: controls
                objectName: "shortcuts-controls-" + row.modelData.key
                    readonly property real recorderWidth: recorder.recording ? recorderWrap.implicitWidth : keycapsRow.implicitWidth
                    readonly property real singleLine: recorderWidth + (alterButton.visible ? spacing + alterButton.implicitWidth : 0) + (cancelButton.visible ? spacing + cancelButton.implicitWidth : 0) + (more.visible ? spacing + more.implicitWidth : 0)
                    Layout.fillWidth: grid.columns === 1
                    Layout.preferredWidth: grid.columns === 1 ? -1 : singleLine
                    Layout.alignment: grid.columns === 1 ? (Qt.AlignLeft | Qt.AlignVCenter) : (Qt.AlignRight | Qt.AlignVCenter)
                    spacing: Translation.values.spacingTight

                    FocusScope {
                        id: recorderWrap
                        readonly property string nodeId: row.recorder?.id ?? ""
                        objectName: "shortcuts-keycaps-" + row.modelData.key
                        // The box of a recording is its prompt: the recorder's own width is the
                        // combination the row shows at rest, and it can be shorter than the prompt.
                        implicitWidth: recorder.recording ? Math.max(recorder.implicitWidth, recField.askWidth) : keycapsRow.implicitWidth
                        implicitHeight: Math.max(recorder.implicitHeight, keycapsRow.implicitHeight, Translation.values.measureControlHeight)
                        // A `Flow` reads the width of its children, not their implicit width: the
                        // wrap takes the width the box of a recording needs.
                        width: implicitWidth

                        // The recorder's combination in `PortableText`: String(keySequence) is the
                        // native text, which Qt's own catalog translates ("Espaço"), and the core reads
                        // the portable names.
                        Shortcut {
                            id: portable
                            enabled: false
                            sequence: recorder.keySequence
                        }

                        // KDE's recorder: stays enabled so focus and keyboard grab keep working; it is drawn invisible.
                        KQuickControls.KeySequenceItem {
                            id: recorder
                            focus: true
                            objectName: "shortcuts-recorder-" + row.modelData.key
                            readonly property var node: row.recorder
                            readonly property bool recording: !!(helper && helper.isRecording)
                            anchors.left: parent.left
                            anchors.top: parent.top
                            anchors.bottom: parent.bottom
                            enabled: node ? node.enabled : false
                            showClearButton: false
                            showCancelButton: false
                            opacity: 0
                            readonly property string desiredSequence: root.sequenceOf(node)
                            checkForConflictsAgainst: KQuickControls.ShortcutType.None
                            multiKeyShortcutsAllowed: false
                            // The name the core gives the recorder when the action changes; the text
                            // is the prompt the recorder shows while it listens.
                            Accessible.name: node && node.accessibleName ? node.accessibleName : Ui.text(node)
                            Accessible.description: row.modelData.text
                            // KDE keeps the recording in a private helper it does not expose; the page
                            // only needs to hear when it starts and stops (the core answers Escape).
                            // Read once, not bound: `data` has no change signal, and a binding over
                            // it warns on every read ("depends on non-bindable properties").
                            property var helper: null
                            function findHelper() {
                                for (let i = 0; i < data.length; ++i) {
                                    if (data[i].isRecording !== undefined)
                                        return data[i];
                                }
                                return null;
                            }
                            onDesiredSequenceChanged: if (!helper || !helper.isRecording) keySequence = desiredSequence
                            Component.onCompleted: {
                                helper = findHelper();
                                keySequence = desiredSequence;
                            }
                            // The press or release a recording hears means what the core's grammar
                            // says, not KDE's: the shim hands each press and release here before
                            // KDE's own filter, and KDE keeps only the drawing and the keyboard grab.
                            function captureKey(key, modifiers, pressed) {
                                if (!recording)
                                    return false;
                                const next = shortcuts.capture(recorderWrap.nodeId, key, modifiers, pressed);
                                if (next === "listen")
                                    return true;
                                if (next !== "leave")
                                    forceActiveFocus();
                                stop();
                                // Cancel goes away with the recording: only now is the next control
                                // one that stays.
                                if (next === "leave") {
                                    const forward = (modifiers & Qt.ShiftModifier) === 0;
                                    findButton().nextItemInFocusChain(forward).forceActiveFocus(forward ? Qt.TabFocusReason : Qt.BacktabFocusReason);
                                }
                                return true;
                            }
                            // KDE's button, which records while it is checked.
                            function findButton() {
                                for (let i = 0; i < data.length; ++i) {
                                    if (data[i].checkable === true)
                                        return data[i];
                                }
                                return null;
                            }
                            // KDE's button ends its recording when it loses the focus; it may keep it.
                            function stop() {
                                findButton().checked = false;
                                keySequence = desiredSequence;
                            }
                            // The core offers Cancel on the one row that records. It takes it away
                            // when the reader cancels or records another row: KDE stops with it.
                            readonly property bool asked: row.cancel !== null
                            onAskedChanged: if (!asked && recording) stop()
                            Connections {
                                target: recorder.helper
                                function onRecordingChanged() {
                                    shortcuts.toggle(recorderWrap.nodeId, recorder.helper.isRecording);
                                }
                            }
                            onKeySequenceModified: {
                                // KDE's recorder last announced the chord with the still-held modifiers
                                // appended ("Ctrl+T, Ctrl+") and ends without announcing the clean one
                                // (it is already the stored value), so `portable` is stale: bind it again.
                                portable.sequence = Qt.binding(() => recorder.keySequence);
                                root.recorded(node.id, portable.portableText);
                                // The recording replaced the binding: the control shows the row's combination.
                                keySequence = desiredSequence;
                            }
                        }

                        // `.rec-field`: a dashed accent rule round the prompt. The native recorder
                        // above stays under it, invisible, and keeps the focus and the keys.
                        Item {
                            id: recField
                            objectName: "shortcuts-recfield-" + row.modelData.key
                            visible: recorder.recording
                            anchors.fill: parent
                            // `.rec-field` keeps its room: the dashed box around the prompt is as
                            // wide as the prompt, never narrower than the recorder under it.
                            readonly property real askWidth: promptLabel.implicitWidth + 2 * Translation.values.spacingControlPadH
                            Shape {
                                anchors.fill: parent
                                ShapePath {
                                    strokeColor: Translation.colorAccent
                                    strokeWidth: Translation.measureRecordStroke
                                    strokeStyle: ShapePath.DashLine
                                    dashPattern: Translation.measureRecordDash
                                    fillColor: Ui.surfaceBackground
                                    PathRectangle {
                                        x: Translation.values.measureHairline
                                        y: Translation.values.measureHairline
                                        width: recField.width - 2 * Translation.values.measureHairline
                                        height: recField.height - 2 * Translation.values.measureHairline
                                        radius: Translation.measureControlRadius
                                    }
                                }
                            }
                            QQC2.Label {
                                textFormat: Text.PlainText
                                id: promptLabel
                                objectName: "shortcuts-recprompt-" + row.modelData.key
                                anchors.centerIn: parent
                                text: Ui.text(row.recorder)
                                font.weight: Font.DemiBold
                                color: Translation.colorAccent
                            }
                        }

                        Row {
                            id: keycapsRow
                            visible: !recorder.recording
                            anchors.left: parent.left
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: Translation.values.spacingTight
                            readonly property var keys: root.keycapsOf(portable.portableText)
                            Repeater {
                                // A keycap is made with the core's keycap values: none until
                                // `row.cap` holds them (the list's first data creates the row first).
                                model: row.cap ? keycapsRow.keys : []
                                Row {
                                    required property int index
                                    required property string modelData
                                    spacing: Translation.values.spacingTight
                                    QQC2.Label {
                                        textFormat: Text.PlainText
                                        visible: index > 0
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: "+"
                                        font.pointSize: Translation.fontPointSizeBody
                                        color: Qt.alpha(Ui.textColor, Translation.opacityDescription)
                                    }
                                    Keycap {
                                        objectName: "shortcuts-keycap-" + row.modelData.key + "-" + index
                                        anchors.verticalCenter: parent.verticalCenter
                                        text: modelData
                                        cap: row.cap
                                    }
                                }
                            }
                        }
                    }

                    QQC2.Button {
                        readonly property string nodeId: row.change?.id ?? ""
                        id: alterButton
                        objectName: "shortcuts-alter-" + row.modelData.key
                        visible: !recorder.recording
                        enabled: row.change ? row.change.enabled : (row.recorder ? row.recorder.enabled : false)
                        text: row.change ? Ui.text(row.change) : Ui.tr("ui-shortcut-change")
                        implicitHeight: Translation.values.measureControlHeight
                        leftPadding: Translation.values.spacingControlPadH
                        rightPadding: Translation.values.spacingControlPadH
                        font.weight: Font.Medium
                        background: Rectangle {
                            radius: Translation.measureControlRadius
                            color: alterButton.down ? Ui.hoverColor : Ui.surfaceBackground
                            border.width: alterButton.visualFocus ? Translation.values.measureHairline : Translation.values.measureCardBorder
                            border.color: alterButton.visualFocus ? Translation.colorAccent : Ui.borderColor
                        }
                        Accessible.name: row.change && row.change.accessibleName ? row.change.accessibleName : text
                        Accessible.description: recorder.desiredSequence
                        onClicked: recorder.startCapturing()
                    }

                    QQC2.Button {
                        readonly property string nodeId: row.cancel?.id ?? ""
                        id: cancelButton
                        objectName: "shortcuts-cancel-" + row.modelData.key
                        visible: recorder.recording && row.cancel !== null
                        enabled: row.cancel ? row.cancel.enabled : false
                        flat: true
                        text: row.cancel ? Ui.text(row.cancel) : ""
                        implicitHeight: Translation.values.measureControlHeight
                        Accessible.name: row.cancel && row.cancel.accessibleName ? row.cancel.accessibleName : text
                        onClicked: shortcuts.press(row.cancel.id)
                    }

                    // Restore and Disable; the box keeps showing "More…", never a choice.
                    ChoiceBox {
                        readonly property string nodeId: row.more?.id ?? ""
                        id: more
                        objectName: "shortcuts-more-" + row.modelData.key
                        visible: row.more !== null
                        // `.sc-row .ctl` wraps: the menu keeps its own width, shares the line of the
                        // keys while it fits and goes under it when it does not.
                        enabled: row.more ? row.more.enabled : false
                        implicitHeight: Translation.values.measureControlHeight
                        displayText: Ui.text(row.more)
                        // A sentence names the command, else the text the box shows.
                        Accessible.name: row.more && row.more.accessibleName ? row.more.accessibleName : displayText
                        model: row.more ? row.more.options.map(option => option.text) : []
                        onActivated: index => root.choose(row.more.id, index)
                    }
            }
        }
    }

    // One box of a base combination.
    component BaseKey: QQC2.CheckBox {
        required property var node
        objectName: "shortcuts-combination-key-" + node.key
        text: node.text
        checked: node.checked === true
        Accessible.name: text
        onCheckedChanged: {
            if (checked !== (node.checked === true))
                shortcuts.toggle(node.id, checked);
            checked = Qt.binding(() => node && node.checked === true);
        }
    }

    // Escape from the filter or a recorder goes up to the page with no node: it drops a
    // refused combination, then the search. One the page does not take closes the window.
    Keys.onEscapePressed: if (!shortcuts.escape()) root.host.close()

    ColumnLayout {
        id: body
        readonly property string nodeId: root.page ? root.page.id : ""
        width: root.availableWidth
        spacing: Ui.space(root.page ? root.page.gap : null)

        // What the last input said (a recorded combination, a restored default), for the screen
        // reader.
        QQC2.Label {
            textFormat: Text.PlainText
            readonly property string nodeId: root.page ? root.page.id + "/said" : ""
            readonly property bool placesItself: true
            objectName: "shortcuts-announcement"
            Layout.fillWidth: true
            visible: root.spoken !== ""
            text: root.spoken
            wrapMode: Text.Wrap
            color: Ui.mutedText
            Accessible.role: Accessible.StatusBar
            Accessible.name: text
        }

        // The buttons of the head line (`.btn`): right of the title in the wide window, where the
        // title row's slot holds them; the compact window keeps them under the description, where
        // they wrap.
        Flow {
            readonly property string nodeId: root.compact ? (root.pageHead?.id ?? "") : ""
            readonly property bool placesItself: true
            Layout.fillWidth: root.compact
            Layout.alignment: root.compact ? Qt.AlignLeft : Qt.AlignRight
            // `.page-head` leaves 16px under the description: the window's band gap and this.
            Layout.topMargin: root.compact ? Translation.values.spacingRelated : 0
            parent: !root.compact && root.headerSlot ? root.headerSlot : body
            spacing: Translation.values.spacingRelated

            Repeater {
                model: ["cheat-sheet", "copy-markdown"]

                delegate: QQC2.Button {
                    id: headButton
                    required property string modelData
                    objectName: "shortcuts-" + modelData
                    readonly property var node: Ui.part(root.pageHeadLine, modelData)
                    readonly property string nodeId: node ? node.id : ""
                    implicitHeight: Translation.values.measureControlHeight
                    visible: node !== null
                    text: node ? Ui.text(node) : ""
                    leftPadding: Translation.values.spacingControlPadH
                    rightPadding: Translation.values.spacingControlPadH
                    font.weight: Font.Medium
                    background: Rectangle {
                        radius: Translation.measureControlRadius
                        color: headButton.down ? Ui.hoverColor : Ui.surfaceBackground
                        border.width: headButton.visualFocus ? Translation.values.measureHairline : Translation.values.measureCardBorder
                        border.color: headButton.visualFocus ? Translation.colorAccent : Ui.borderColor
                    }
                    Accessible.name: text
                    onClicked: root.press(nodeId)
                }
            }
        }

        // That the shortcuts did not reach the desktop: over the filter row, as the prototype stacks it.
        ColumnLayout {
            readonly property string nodeId: root.conflicts?.id ?? ""
            Layout.fillWidth: true
            Layout.topMargin: Ui.lead(root.conflicts, root.page ? root.page.gap : null)
            visible: root.conflicts !== null
            ColumnLayout {
                readonly property var group: Ui.part(root.conflicts, "text")
                readonly property string nodeId: group?.id ?? ""
                Layout.fillWidth: true
                Repeater {
                    model: Ui.parts(parent.group, "line")
                    Kirigami.InlineMessage {
                        required property var modelData
                        readonly property string nodeId: modelData.id
                        objectName: "shortcuts-conflicts"
                        Layout.fillWidth: true
                        visible: true
                        type: Kirigami.MessageType.Information
                        text: Ui.text(modelData)
                        Accessible.name: text
                    }
                }
            }
        }

        // The filter of the page: the field that narrows the list, and the button that clears
        // it.
        ShortcutsHeader {
            search: root.search
            page: root.filterRow
            controller: shortcuts
        }

        // The filter of the page as `.segc`: a field that frames buttons which
        // wrap to another line when a translation is wider than the page.
        Rectangle {
            readonly property string nodeId: root.filters?.id ?? ""
            readonly property bool placesItself: true
            // The tabs ask for one line and wrap in the room they are given.
            readonly property int wrapMode: Text.Wrap
            implicitWidth: {
                let line = 2 * Translation.spacingHairline;
                for (const tab of groupFlow.children)
                    line += tab.implicitWidth + groupFlow.spacing;
                return line;
            }
            objectName: "shortcuts-groups-box"
            // `.sc-filter`: the field and the tabs are one wrapping line with the gap the tree
            // names, not the page's section gap.
            Layout.topMargin: Ui.space(root.filterRow ? root.filterRow.gap : null) - body.spacing
            Layout.fillWidth: true
            implicitHeight: groupFlow.implicitHeight + 2 * Translation.spacingHairline
            radius: Translation.measureControlRadius
            color: Ui.surfaceBackground
            border.width: Translation.values.measureCardBorder
            border.color: Ui.borderColor

            Flow {
                id: groupFlow
                objectName: "shortcuts-group"
                Accessible.role: Accessible.Grouping
                Accessible.name: root.filters && root.filters.accessibleName ? root.filters.accessibleName : Ui.text(root.filters)
                anchors.fill: parent
                anchors.margins: Translation.spacingHairline
                spacing: Translation.spacingHairline
                Repeater {
                    model: root.filters ? root.filters.children : []
                    // A native button: its style draws the focus mark. It is not checkable, so a
                    // click never flips it ahead of the page's own answer.
                    QQC2.Button {
                        readonly property string nodeId: modelData?.id ?? ""
                        id: chip
                        required property var modelData
                        required property int index
                        readonly property bool selected: modelData.checked === true
                        objectName: "shortcuts-group-" + modelData.key
                        leftPadding: Translation.values.spacingControlPadH
                        rightPadding: Translation.values.spacingControlPadH
                        topPadding: Translation.values.spacingTight
                        bottomPadding: Translation.values.spacingTight
                        implicitHeight: Translation.measureSegmentHeight
                        font.pointSize: Translation.fontPointSizeBody
                        checked: selected
                        Accessible.checked: selected
                        Accessible.selected: chip.selected
                        text: modelData.text
                        Accessible.name: modelData.text
                        onClicked: root.press(modelData.id)
                        contentItem: QQC2.Label {
                            textFormat: Text.PlainText
                            text: chip.text
                            font.family: chip.font.family
                            font.pointSize: chip.font.pointSize
                            font.weight: chip.selected ? Font.DemiBold : Font.Normal
                            color: Ui.textColor
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                        background: Rectangle {
                            radius: Translation.measureKeyHintRadius
                            color: chip.selected ? Ui.selectionColor : chip.down || chip.hovered ? Ui.hoverColor : "transparent"
                            border.width: chip.selected ? Translation.values.measureCardBorder : 0
                            border.color: Ui.accentColor
                        }
                    }
                }
            }
        }

        ColumnLayout {
            readonly property string nodeId: root.commands?.id ?? ""
            objectName: "shortcuts-list"
            Layout.fillWidth: true
            Layout.topMargin: Ui.lead(root.commands, root.page ? root.page.gap : null)
            visible: root.commands !== null
            spacing: Translation.spacingNone
            Repeater {
                model: root.commands ? root.commands.children.length : 0
                CommandRow {}
            }
        }

        // No command matches what was asked: say so, with what to do.
        ColumnLayout {
            readonly property string nodeId: root.empty?.id ?? ""
            objectName: "shortcuts-no-match"
            Layout.fillWidth: true
            Layout.margins: Translation.values.spacingSection
            visible: root.empty !== null
            QQC2.Label {
                textFormat: Text.PlainText
                readonly property string nodeId: Ui.part(root.empty, "title")?.id ?? ""
                objectName: "shortcuts-empty-title"
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                font.weight: Font.DemiBold
                text: Ui.text(Ui.part(root.empty, "title"))
            }
            QQC2.Label {
                textFormat: Text.PlainText
                readonly property string nodeId: Ui.part(root.empty, "hint")?.id ?? ""
                objectName: "shortcuts-empty-hint"
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.Wrap
                color: Ui.mutedText
                text: Ui.text(Ui.part(root.empty, "hint"))
            }
        }

        // The base combinations: a fold the page opens and closes; the header says what is
        // inside, and the body holds the hint and the four combinations.
        FormDelegateCollapsible {
            readonly property string nodeId: root.bases?.id ?? ""
            readonly property bool placesItself: true
            objectName: "shortcuts-bases"
            Layout.fillWidth: true
            visible: root.bases !== null
            // A card like the list above, not the delegate's filled band: the heading and its
            // summary sit on the page's background.
            background: Rectangle {
                Kirigami.Theme.colorSet: Kirigami.Theme.View
                Kirigami.Theme.inherit: false
                radius: root.drawn && root.drawn.card ? root.drawn.card.radius : Translation.values.measureCardRadius
                color: Kirigami.Theme.backgroundColor
                border.width: root.drawn && root.drawn.card ? root.drawn.card.borderWidth : Translation.values.measureCardBorder
                border.color: Qt.alpha(Kirigami.Theme.textColor, Translation.opacityOutline)
            }
            label: Ui.text(root.bases)
            summary: root.bases ? (root.bases.summary ?? "") : ""
            // The click turns it over; the page decides what it becomes.
            selfToggle: false
            collapsed: !(root.bases !== null && root.bases.checked === true)
            onClicked: root.press(root.bases.id)
            ColumnLayout {
                objectName: "shortcuts-bases-body"
                width: parent.width
                spacing: Ui.space(root.bases ? root.bases.gap : null)
                QQC2.Label {
                    textFormat: Text.PlainText
                    readonly property string nodeId: Ui.part(root.bases, "hint")?.id ?? ""
                    objectName: "shortcuts-bases-hint"
                    Layout.fillWidth: true
                    visible: Ui.part(root.bases, "hint") !== null
                    wrapMode: Text.Wrap
                    color: Ui.mutedText
                    text: Ui.text(Ui.part(root.bases, "hint"))
                }
                Repeater {
                    model: Ui.parts(root.bases, "group")
                    ColumnLayout {
                        readonly property string nodeId: modelData?.id ?? ""
                        required property var modelData
                        objectName: "shortcuts-combination-" + modelData.key
                        Layout.fillWidth: true
                        spacing: Ui.space(modelData.gap)
                        QQC2.Label {
                            textFormat: Text.PlainText
                            objectName: "shortcuts-combination-title-" + modelData.key
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                            font.weight: Font.DemiBold
                            text: modelData.text || Ui.text(Ui.part(modelData, "title"))
                        }
                        QQC2.Label {
                            textFormat: Text.PlainText
                            readonly property string nodeId: Ui.part(modelData, "uses")?.id ?? ""
                            objectName: "shortcuts-combination-uses-" + modelData.key
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                            color: Ui.mutedText
                            text: Ui.text(Ui.part(modelData, "uses"))
                        }
                        Flow {
                            Layout.fillWidth: true
                            spacing: Translation.values.spacingTight
                            Repeater {
                                model: {
                                    const keysGroup = Ui.part(modelData, "keys");
                                    return keysGroup ? Ui.parts(keysGroup, "key") : Ui.parts(modelData, "key");
                                }
                                BaseKey {
                                    required property var modelData
                                    node: modelData
                                }
                            }
                        }
                        QQC2.Label {
                            textFormat: Text.PlainText
                            readonly property string nodeId: Ui.part(modelData, "refusal")?.id ?? ""
                            objectName: "shortcuts-combination-refusal-" + modelData.key
                            Layout.fillWidth: true
                            visible: Ui.part(modelData, "refusal") !== null
                            wrapMode: Text.Wrap
                            color: Kirigami.Theme.negativeTextColor
                            text: Ui.text(Ui.part(modelData, "refusal"))
                            Accessible.name: text
                            Accessible.role: Accessible.AlertMessage
                        }
                    }
                }
            }
        }

        // How many commands the list shows, for the screen reader: the core gives it a name and no
        // text, and its place is the end of the page.
        Item {
            readonly property var countNode: Ui.part(root.page, "count")
            readonly property string nodeId: countNode?.id ?? ""
            objectName: "shortcuts-count"
            Layout.fillWidth: true
            visible: countNode !== null
            Accessible.role: Accessible.StaticText
            Accessible.name: countNode?.accessibleName ?? ""
        }
    }
}
