// SPDX-License-Identifier: GPL-3.0-or-later
// SettingsPanel.qml
// The settings pages (Application, Appearance, Mouse) and the contributed pages: the tree `tessera_ui` declares
// for the open section (`pages::settings_state`), drawn. A group is a heading over its rows; a
// row is the form row of the control it holds. This file draws the nodes it is given and tells
// the controller what the reader did to one: every value, every refusal and every
// choice of the page is the tree's. What the tree does not carry stays in the model as data
// (`mcp`, `result`). The pictures are nodes: a diagram carries its grid and strokes, a layout preview its
// tiles.
//
// The consent question of the integration group is a tree too (`pages::dialogs`); `QuestionPrompt`
// draws the node it is given. Each item of the page is drawn by the cell of its own.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

QQC2.ScrollView {
    id: root
    objectName: "settings-page"

    // The position of the section in the sidebar; the window sets it.
    property int section: 0
    property var model: ({ tree: null, dialog: null, drawn: null, actions: ({}), mcp: null, result: null, busy: false, follows: false })

    // The window the page floats its notices through, read from the root: an attached property
    // belongs to the scope object, and a handler's scope object is not an item.
    readonly property var host: QQC2.ApplicationWindow.window
    // The Flickable of the page, which `PanelLayout` sizes.
    readonly property alias scroller: scroller
    readonly property var page: model.tree
    readonly property var drawn: model.drawn
    // A page whose rows carry a picture (Mouse) draws them as cards.
    readonly property bool cards: Object.values(specs).some(item => Ui.part(item.node, "diagram") !== null)
    readonly property bool dark: (host && host.dark) || (Kirigami.Theme.backgroundColor.hslLightness < 0.5)
    // The padding the tree gives its page (`Spacing::Page`, the compact inset when compact),
    // the margin it gives a card (the drawn values': outside the card's frame) and the padding
    // inside the card.
    readonly property real pageInset: host && host.pageInset !== undefined ? host.pageInset : Translation.values.spacingPage
    // The node that holds the page: the room the whole tree is solved in, read by the peer-frame test.
    readonly property string nodeId: page ? page.id.substring(0, page.id.lastIndexOf("/")) : ""

    // The page as one list of items, in order: a heading, a row, a note, a box of tools, a
    // picture, the integration group. `blockModel` holds the page's children, each a group
    // (its heading, then its card of rows) or a lone item; it changes only when a block comes,
    // goes or changes members, so a delegate that stays keeps the focus. `specs` holds what
    // each item draws.
    property var specs: ({})
    // The lead the core names for the page's first node under the head the shell draws above: the host puts it above this panel.
    readonly property real lead: Ui.lead((specs[Object.keys(specs)[0]] ?? {}).node ?? null, "section")
    ListModel {
        id: blockModel
    }

    Layout.fillWidth: true
    Layout.fillHeight: true
    // Only what the bar has wider than the page inset: it overlays the rest of the inset.
    rightPadding: host && host.scrollGutter !== undefined ? host.scrollGutter : (QQC2.ScrollBar.vertical ? QQC2.ScrollBar.vertical.implicitWidth : 0)

    // The panel stays loaded from one settings section to the next: a new section starts at its top.
    onSectionChanged: {
        scroller.contentY = scroller.originY;
        root.revealAnchor = "";
        reload();
    }

    function reload() {
        settings.load(root.section);
    }

    // The keys of the items of `tree` in order, and the item each names. `owner` is the id of the
    // group an item belongs to, "" for a child of the page itself.
    function flatten(tree) {
        const items = [];
        if (!tree)
            return items;
        // The rows of a group sit in its card, and a bare group of the card (the four sides) only
        // arranges rows of its own, as the core declares (`frame`); they keep their order. (QML's
        // engine has no flatMap.)
        const unfold = node => {
            if (node.kind === "Card"
                || (node.kind === "Group" && node.frame === "bare")
                || (node.kind === "ListRow" && Ui.part(node, "control") === null && Ui.part(node, "line") === null && Ui.part(node, "copy") === null && Ui.part(node, "keys") === null)) {
                return node.children.reduce((all, child) => all.concat(unfold(child)), []);
            }
            // An open fold draws the rows of its body under its header, in its card.
            if (node.kind === "Fold" && node.checked === true)
                return node.children.filter(child => child.kind === "ListRow").reduce((all, child) => all.concat(unfold(child)), [node]);
            const tools = node.kind === "ListRow" ? Ui.part(node, "tools") : null;
            if (tools)
                return [node].concat(tools.children.filter(child => child.kind === "Group" || child.kind === "Fold"));
            return [node];
        };
        const membersOf = group => group.children.reduce((all, child) => all.concat(unfold(child)), []);
        // A row outside any group is a card of its own with the other rows beside it, not those
        // of the groups under it.
        const rowsOf = group => membersOf(group).filter(child => child.kind === "ListRow");
        const itemOf = (node, group) => {
            const owner = group === tree ? "" : group.id;
            if (node.kind === "ListRow") {
                const rows = rowsOf(group);
                return { type: "row", node: node, group: group, owner: owner, position: rows.indexOf(node), count: rows.length };
            } else if (node.kind === "Banner" || node.kind === "Note") {
                return { type: node.kind === "Banner" ? "status" : "note", node: node, group: group, owner: owner };
            } else if (node.kind === "Group" && node.name === "actions") {
                return { type: "actions", node: node, group: group, owner: owner };
            } else if (node.kind === "Group" || node.kind === "Fold") {
                return { type: node.kind === "Fold" ? "fold" : "box", node: node, group: group, owner: owner };
            } else if (node.kind === "Button") {
                return { type: "button", node: node, group: group, owner: owner };
            }
            return null;
        };
        const add = (node, group) => {
            const item = itemOf(node, group);
            if (item)
                items.push(item);
        };
        // A bare group of the page only arranges what it holds: each title, text, note, control
        // and row in it is an item of its own, in order, and the buttons of one group are one
        // row of actions where its first button is.
        const spread = (node, group) => {
            if (node.kind === "Info")
                return [{ type: node.headingLevel ? "heading" : "text", node: node, group: group }];
            if (node.kind === "Switch" || node.kind === "TextField")
                return [{ type: "row", node: node, group: group, position: 0, count: 1 }];
            if (node.kind === "Note" || node.kind === "Banner" || node.kind === "Fold"
                || (node.kind === "Group" && (node.name === "actions" || Ui.part(node, "tool") !== null))
                || (node.kind === "ListRow" && unfold(node)[0] === node))
                return [itemOf(node, group)];
            if (node.kind === "Button")
                return [];
            // A name with only notes and buttons under it is one row: the name, the notes under
            // it and the buttons beside it. A row of a list is one without buttons too.
            const below = n => n.children.reduce((all, child) => all.concat([child], below(child)), []);
            const parts = below(node);
            const texts = parts.filter(part => part.kind === "Info" || part.kind === "Note");
            const title = Ui.text(node) !== "" ? node : (node.children.find(part => part.kind === "Info") ?? null);
            if (title && (node.kind === "ListRow" || parts.some(part => part.kind === "Button")) && !texts.some(part => part.headingLevel)
                && parts.every(part => ["Info", "Note", "Button", "Group"].includes(part.kind)))
                return [{ type: "line", node: node, group: group, title: title,
                          notes: texts.filter(part => part !== title), buttons: parts.filter(part => part.kind === "Button") }];
            const first = node.children.find(child => child.kind === "Button");
            const own = Ui.text(node) !== "" ? [{ type: "text", node: node, group: group }] : [];
            return node.children.reduce((all, child) => all.concat(child === first ? [{ type: "actions", node: node, group: group }] : spread(child, node)), own);
        };
        // The shell draws the page head (title line and description) above this list: it is no block.
        const head = Ui.part(tree, "page-head");
        for (const node of tree.children) {
            if (node === head || node.name === "restore-help" || node.name === "restore-page")
                continue;
            if (node.kind === "Preview") {
                items.push({ type: "spacing", node: node, group: tree, owner: "" });
            } else if (node.kind === "Group" && node.frame === "framed" && !node.children.some(child => child.kind === "Card" || child.kind === "ListRow")) {
                items.push({ type: "integration", node: node, group: tree, owner: "" });
            } else if ((node.kind === "Group" || node.kind === "Card") && node.name !== "actions" && !holdsForm(node)) {
                // A block with no form row (a contributed page's panel): drawn node by node.
                items.push({ type: "tree", node: node, group: tree, owner: "" });
            } else if (node.kind === "Group" && (node.frame === "framed" || (node.children.some(child => child.kind === "Card") && !node.children.some(child => child.heading || child.headingLevel)))) {
                // The core declares the frame: a framed group is a titled card under its heading,
                // an untitled group of a card is the card alone (its heading draws nothing).
                items.push({ type: "heading", node: node, group: tree, owner: node.id });
                node.children.forEach(part => unfold(part).forEach(child => {
                    const item = itemOf(child, node);
                    if (item) {
                        item.cardMember = part.kind === "Card" && part.boxed === true;
                        items.push(item);
                    }
                }));
            } else if (node.kind === "Card") {
                unfold(node).forEach(child => add(child, tree));
            } else if (node.kind === "Group" && node.name !== "actions" && Ui.part(node, "tool") === null) {
                // A bare group has no card of its own: what it holds is drawn in order, as one
                // block under its heading when it opens with one.
                const members = spread(node, tree);
                const owner = members.length > 0 && members[0].type === "heading" ? node.id : "";
                members.forEach(item => { item.owner = owner; items.push(item); });
            } else if (node.kind === "Button") {
                // The buttons of the page itself are one row of actions, where the first is.
                if (node === tree.children.find(child => child.kind === "Button"))
                    items.push({ type: "actions", node: tree, group: tree, owner: "" });
            } else {
                // A node no block draws (a contributed page's loose control) is drawn by `TreeNodeView`.
                items.push(itemOf(node, tree) ?? { type: "tree", node: node, group: tree, owner: "" });
            }
        }
        // The rows of a list the core draws as one card (`rowList`) each paint their part of it.
        const listed = {};
        const lists = node => {
            if (node.rowList) {
                // Actions and notes interrupt the frame between two painted rows.
                const rows = node.children;
                rows.forEach((row, at) => {
                    const before = rows[at - 1]?.kind === "ListRow" ? 1 : 0;
                    const after = rows[at + 1]?.kind === "ListRow" ? 1 : 0;
                    listed[row.id] = { position: before, count: before + 1 + after };
                });
            }
            node.children.forEach(lists);
        };
        lists(tree);
        items.forEach(item => {
            item.key = item.type + "|" + item.node.id;
            if (listed[item.node.id])
                Object.assign(item, listed[item.node.id], { listed: true });
        });
        return items;
    }

    // Whether `node` holds a form row, a fold, a picture of the settings or a tool box anywhere
    // under it: such a block is drawn by the form cells, any other by `TreeNodeView`.
    function holdsForm(node) {
        return ["ListRow", "Fold", "Preview"].includes(node.kind)
            || Ui.part(node, "tool") !== null
            || node.children.some(child => holdsForm(child));
    }

    // Keep the same delegates for blocks that stay on the page.
    function show(items) {
        const specs = {};
        items.forEach(item => { specs[item.key] = item; });
        root.specs = specs;
        const blocks = [];
        items.forEach(item => {
            const id = item.owner !== "" ? item.owner : item.key;
            const last = blocks[blocks.length - 1];
            if (last && last.key === id)
                last.items.push(item);
            else
                blocks.push({ key: id, group: item.owner, items: [item] });
        });
        const wanted = blocks.map(block => {
            const card = block.group !== "" ? block.items[0].node.children.find(child => child.kind === "Card") : null;
            const boxed = card?.boxed === true;
            const first = boxed ? block.items.findIndex(item => item.cardMember) : 1;
            const cardStart = first < 0 ? block.items.length : first;
            const cardEnd = boxed ? cardStart + block.items.filter(item => item.cardMember).length : block.items.length;
            return { key: block.key, group: block.group, members: JSON.stringify(block.items.map(item => item.key)),
                     card: card ? card.id : "", boxed, cardStart, cardEnd };
        });
        root.keep(blockModel, wanted);
    }

    // Makes the entries of `list` those of `wanted`: an entry whose `key` stays keeps its delegate.
    function keep(list, wanted) {
        for (let at = list.count - 1; at >= 0; at--) {
            if (!wanted.some(entry => entry.key === list.get(at).key))
                list.remove(at);
        }
        wanted.forEach((entry, at) => {
            if (at >= list.count || list.get(at).key !== entry.key) {
                list.insert(at, entry);
                return;
            }
            for (const role of Object.keys(entry)) {
                if (list.get(at)[role] !== entry[role])
                    list.setProperty(at, role, entry[role]);
            }
        });
        while (list.count > wanted.length)
            list.remove(list.count - 1);
    }

    // The item whose object name is `name`, `null` when the page has none.
    function find(item, name) {
        if ((item.objectName === name || item.nodeId === name) && item.visible)
            return item;
        for (const child of item.children) {
            const found = root.find(child, name);
            if (found)
                return found;
        }
        return null;
    }

    // Scrolls to the row of the control `anchor`, as a search answer asks, and gives the control
    // the focus. `scroller`, not `contentItem`: the ScrollView has
    // more than one child, so `contentItem` is its own Flickable.
    // The core opens the folds above the row first (`SearchHit`): the row is drawn only then.
    function reveal(anchor) {
        settings.reveal(anchor);
        root.revealAnchor = anchor;
        Qt.callLater(() => {
            root.scrollToReveal();
            const node = root.findAnchor(body, anchor);
            if (node)
                node.focusControl();
            else
                root.focusRow(Ui.named(body, "settings-row-" + anchor));
        });
    }

    // `row` takes the focus and hands it to its field, as a click on it does. A row that keeps the
    // focus and is no stop of its own gives it to its first control.
    function focusRow(row) {
        if (!row)
            return;
        row.forceActiveFocus();
        const stop = row.activeFocus && !row.activeFocusOnTab ? row.nextItemInFocusChain(true) : null;
        for (let at = stop; at; at = at.parent) {
            if (at === row)
                return stop.forceActiveFocus();
        }
    }

    // The row a search answer named: the view follows it while the page lays out (the rows of a
    // fold it just opened grow the page), until the reader scrolls.
    property string revealAnchor: ""
    // Whether `scrollToReveal` moves the view, and the sizes it saw: any other move is the reader's.
    property bool following: false
    property real seenHeight: 0
    property real seenViewHeight: 0

    // The drawn tree node whose search key is `anchor`, `null` when the page has none.
    function findAnchor(item, anchor) {
        if (item.searchAnchor === anchor && item.visible)
            return item;
        for (const child of item.children) {
            const found = root.findAnchor(child, anchor);
            if (found)
                return found;
        }
        return null;
    }

    function scrollToReveal() {
        const anchor = root.revealAnchor;
        const row = anchor !== "" ? (root.findAnchor(body, anchor) ?? Ui.named(body, "settings-row-" + anchor)) : null;
        if (!row)
            return;
        root.following = true;
        scroller.contentY = Math.max(0, Math.min(row.mapToItem(body.parent, 0, 0).y - root.pageInset, scroller.contentHeight - scroller.height));
        root.seenHeight = scroller.contentHeight;
        root.seenViewHeight = scroller.height;
        root.following = false;
    }

    function placed() {
        root.scrollToReveal();
    }

    Connections {
        target: scroller

        function onContentHeightChanged() {
            if (root.revealAnchor !== "")
                Qt.callLater(root.scrollToReveal);
        }

        // A page or a view that changes its size can pull the view to the new end: that move is
        // not the reader's. The scroll bar moves the view without `movementStarted`.
        function onContentYChanged() {
            const resized = scroller.contentHeight !== root.seenHeight || scroller.height !== root.seenViewHeight;
            const atEnd = scroller.contentY === Math.max(0, scroller.contentHeight - scroller.height);
            if (!root.following && !(resized && atEnd))
                root.revealAnchor = "";
        }
    }

    SettingsController {
        id: settings
        objectName: "settings-controller"
        onDataChanged: {
            const next = data === "" ? root.model : JSON.parse(data);
            Ui.redraw(body, () => {
                root.model = next;
                root.show(root.flatten(next.tree));
            });
            consent.visible = next.dialog !== null;
            if (next.editor && !next.dialog) {
                if (!editor.visible)
                    editor.open();
            } else {
                editor.close();
            }
            if (next.focus)
                Qt.callLater(() => {
                    const target = next.editor ? (root.find(editor.header, next.focus) ?? root.find(editor.contentItem, next.focus)) : root.find(body, next.focus);
                    // The view of a node carries the name of its control and is found first.
                    if (target?.focusControl)
                        target.focusControl();
                    else if (target)
                        target.forceActiveFocus();
                });
        }
    }

    Component.onCompleted: {
        Bus.attach();
        reload();
    }

    Connections {
        target: Bus
        function onRefresh() { root.reload(); }
        // The controller drew the page again (an edit, an answer, the follow of the session).
        function onRendered() { settings.render(); }
    }

    // One cell, drawn by the delegate of the key it is handed.
    Component {
        id: cellComponent

        SettingsCell {
            specs: root.specs
            drawn: root.drawn
            model: root.model
            pageCards: root.cards
            dark: root.dark
            controller: settings
        }
    }

    // The page of the tree: its padding, then its children `Spacing::Section` apart.
    Flickable {
        id: scroller
        objectName: "settings-scroller"
        anchors.fill: parent
        interactive: root.page && root.page.scrolls
        contentWidth: width
        contentHeight: body.implicitHeight + 2 * root.pageInset
        // The space the core keeps under the last row, less the padding that is already there.
        bottomMargin: root.host && root.host.pageTail !== undefined ? root.host.pageTail - root.pageInset : 0
        clip: true

    ColumnLayout {
        id: body
        // The page names its node only when every block above is drawn as the tree solves it.
        property string nodeId: root.page ? root.page.id : ""
        x: root.pageInset
        y: root.pageInset
        width: root.availableWidth - 2 * root.pageInset
        spacing: Translation.values.spacingSection

        Repeater {
            model: blockModel

            // A group is one block: the heading in the band the group reserves, then its card,
            // flush with the page (the model's cards keep no margin) and spaced `Spacing::Related`.
            ColumnLayout {
                id: block

                required property int index
                required property string group
                required property string members
                required property string card
                required property bool boxed
                required property int cardStart
                required property int cardEnd
                readonly property var keys: JSON.parse(members)
                readonly property bool grouped: group !== ""
                // The node this block draws, read by the peer-frame test.
                readonly property string nodeId: grouped ? group : ""

                objectName: "settings-block-" + index
                Layout.fillWidth: true
                spacing: Translation.spacingNone

                Repeater {
                    model: block.grouped ? block.keys.slice(0, block.cardStart) : block.keys
                    delegate: cellComponent
                }

                Item {
                    id: cardFrame

                    // The node this card draws, read by the peer-frame test.
                    readonly property string nodeId: block.card
                    objectName: block.boxed ? block.card : ""

                    visible: block.grouped && block.cardStart < block.cardEnd
                    Layout.fillWidth: true
                    // `.group>h3` leaves the heading gap above a flush list.
                    Layout.topMargin: root.cards && Ui.text(root.specs[block.keys[0]] ? root.specs[block.keys[0]].node : null) !== "" ? Translation.values.spacingHeading : 0
                    implicitHeight: rows.implicitHeight

                    CardSegment {
                        position: "only"
                        card: root.drawn ? root.drawn.card : null
                        visible: root.cards || block.boxed
                    }

                    // The card of the rows, without the heading the block puts above it.
                    FormListCard {
                        id: rows
                        width: cardFrame.width
                        spacing: root.cards ? Translation.values.measureHairline : Translation.spacingNone

                        Repeater {
                            model: block.grouped ? block.keys.slice(block.cardStart, block.cardEnd) : []
                            delegate: cellComponent
                        }
                    }
                }

                Repeater {
                    model: block.grouped ? block.keys.slice(block.cardEnd) : []
                    delegate: cellComponent
                }
            }
        }

        // The room of the restore under the blocks: the layout does not spread it between them.
        Item {
            Layout.fillHeight: true
        }
    }
    }

    // The question before an integration change: a button of the group only opens it, the
    // change starts from its confirm button.
    QQC2.Dialog {
        id: pageSheet
        parent: QQC2.Overlay.overlay
        anchors.centerIn: parent
        modal: true
        visible: !!root.model.sheet
        title: Ui.text(root.model.sheet)
        width: Math.min(parent.width, Kirigami.Units.gridUnit * 32)
        height: Math.min(parent.height, implicitHeight)
        closePolicy: QQC2.Popup.CloseOnEscape
        onRejected: settings.escape()
        contentItem: QQC2.ScrollView {
            contentWidth: availableWidth
            ColumnLayout {
                width: pageSheet.availableWidth
                Repeater {
                    model: root.model.sheet?.children.length ?? 0
                    TreeNodeView {
                        required property int index
                        node: root.model.sheet?.children[index] ?? null
                        controller: settings
                    }
                }
            }
        }
    }

    QuestionPrompt {
        id: consent
        objectName: "integration-consent"
        question: root.model.dialog
        actionPrefix: "integration-consent"
        onAnswered: name => root.answer(name)
    }

    OverlaySheet {
        id: editor
        node: root.model.editor ?? null
        focus: true
        onPressed: id => settings.press(id)
        // Escape can replace a confirmation with its editor.
        onClosed: {
            if (root.model.editor && !root.model.dialog)
                Qt.callLater(() => { if (editor.node && !root.model.dialog) editor.open(); });
        }

        readonly property var fields: node ? node.children.filter(child => child.kind !== "Button") : []
        onFieldsChanged: root.keep(fieldModel, fields.map(field => ({ key: field.id })))
        Repeater {
            // Updating a draft keeps the field and its caret, also when lines come or go.
            model: ListModel {
                id: fieldModel
            }
            delegate: ColumnLayout {
                required property string key
                readonly property var part: editor.fields.find(field => field.id === key) ?? null
                Layout.fillWidth: true
                QQC2.Label {
                    textFormat: Text.PlainText
                    visible: parent.part?.kind === "TextField"
                    text: Ui.text(parent.part)
                }
                TreeNodeView {
                    node: parent.part
                    controller: settings
                }
                Item {
                    id: editorPreview
                    readonly property var colors: root.drawn?.palette?.[root.dark ? "dark" : "light"]
                    readonly property var picture: parent.part?.preview
                    visible: parent.part?.kind === "Preview" && !!picture?.frames
                    implicitWidth: picture?.width ?? 0
                    implicitHeight: picture?.height ?? 0
                    Accessible.name: parent.part?.accessibleName ?? ""
                    Repeater {
                        model: editorPreview.colors && parent.picture?.frames ? JSON.parse(parent.picture.frames) : []
                        Rectangle {
                            required property var modelData
                            x: modelData.x
                            y: modelData.y
                            width: modelData.w
                            height: modelData.h
                            color: modelData.main ? editorPreview.colors.accent : editorPreview.colors.window
                            border.color: editorPreview.colors.windowStroke
                        }
                    }
                }
                QQC2.Button {
                    visible: parent.part?.kind === "Fold"
                    text: Ui.text(parent.part)
                    checked: parent.part?.checked === true
                    enabled: parent.part?.enabled ?? false
                    onClicked: settings.press(parent.part.id)
                }
                Repeater {
                    model: parent.part?.kind === "Fold" && parent.part.checked ? parent.part.children : []
                    TreeNodeView {
                        required property var modelData
                        node: modelData
                        controller: settings
                    }
                }
            }
        }
    }

    // The reader pressed the button `name` of the open question; with none open it is a stray call.
    function answer(name) {
        const node = Ui.part(root.model.dialog, name);
        if (node)
            settings.press(node.id);
    }
}
