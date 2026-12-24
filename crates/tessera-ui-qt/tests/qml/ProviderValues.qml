// SPDX-License-Identifier: GPL-3.0-or-later
// ProviderValues.qml
// The nodes the test hands over (`trees`, the factory's JSON of each node), each drawn by the
// settings page's own cell as a note: `provided-<n>` is the cell of the n-th node, and its
// properties are what the live cell holds and draws of the node. A question, a sheet or a dialog
// is opened in the page's own prompt, sheet or editor too: its default button is the one the
// opened dialog draws highlighted.
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera

Window {
    id: probe
    objectName: "provider-values"
    width: 700
    height: 900
    visible: true

    // Mount the contributed levels in a row so the production delegate paints them.
    readonly property string colorCard: Translation.colorCard.toString()
    readonly property string colorAccent: Translation.colorAccent.toString()
    readonly property string colorOnAccent: Translation.colorOnAccent.toString()
    readonly property var levels: nodes.find(n => n.name === "level" && n.kind === "Group")
    function levelButton(item, selected) {
        if (item instanceof QQC2.Button && item.checkable && item.checked === selected)
            return item;
        for (const child of item.children) {
            const found = levelButton(child, selected);
            if (found) return found;
        }
        return null;
    }
    readonly property var selectedLevel: levels ? levelButton(levelRow, true) : null
    readonly property var otherLevel: levels ? levelButton(levelRow, false) : null
    readonly property string levelTrack: otherLevel?.background.color.toString() ?? ""
    readonly property string levelFill: selectedLevel?.background.color.toString() ?? ""
    readonly property string levelInk: selectedLevel?.contentItem.color.toString() ?? ""
    SettingsCell {
        id: levelRow
        modelData: "levels"
        index: 0
        width: 600
        specs: probe.levels ? ({ levels: { type: "row", node: { id: "row", children: [probe.levels] } } }) : ({})
        drawn: ({})
        model: ({ actions: {} })
        pageCards: false
        dark: false
        controller: null
    }

    property string trees: "[]"
    readonly property var nodes: JSON.parse(probe.trees)
    readonly property real secondaryTextAlpha: Translation.colorSecondaryText.a
    readonly property int count: nodes.length
    // A row with no control of its own draws an empty choice, so the cell draws the row's box; a
    // link, or a button that opens a page, is the control of a row of its own, so the cell draws
    // it as the page does. Every other node is drawn as a note.
    readonly property var specs: {
        const specs = {};
        probe.nodes.forEach((node, index) => {
            const bare = node.kind === "ListRow" && !node.children.some(child => child.name === "control");
            const row = bare
                ? Object.assign({}, node, { children: node.children.concat([{ id: node.id + "/control", kind: "Group", name: "control", children: [], enabled: true }]) })
                : node.kind === "Link" || (node.kind === "Button" && node.link === true)
                ? { id: node.id, key: node.key, kind: "ListRow", children: [Object.assign({}, node, { name: "control" })] }
                : null;
            specs[String(index)] = row ? { type: "row", node: row, given: node } : { type: "note", node: node, given: node };
        });
        return specs;
    }

    Column {
        Repeater {
            model: probe.nodes.map((_, index) => String(index))

            SettingsCell {
                id: cell
                objectName: "provided-" + index
                width: 600
                specs: probe.specs
                drawn: ({})
                model: ({ actions: {} })
                pageCards: false
                dark: false
                controller: null

                // The node the factory handed over: its kind is the factory's record.
                readonly property var given: cell.spec.given ?? ({})
                readonly property string givenId: node ? node.id : ""
                readonly property string nodeKind: given.kind ?? ""
                readonly property string keyOf: cell.anchor
                // The id of the button the opened dialog draws highlighted, read again while the
                // probe runs (a prompt dresses its buttons once they exist).
                property string defaultButton: ""
                property var dialog: null
                // True once `defaultButton` was sampled while the dialog was open: a prompt
                // dresses its default button for good only once opened. The rule editor is no
                // popup (it has no `opened`), so it counts as open.
                property bool settled: dialog === null
                Instantiator {
                    model: cell.nodeKind === "Question" ? 1 : 0
                    delegate: QuestionPrompt {
                        actionPrefix: "probe-" + index
                        // A delegate has no parent item: without the window a popup never opens.
                        parent: probe.contentItem
                        question: cell.given
                        Component.onCompleted: open()
                        function highlightedId() {
                            for (let at = 0; at < footerActions.count; ++at) {
                                const action = footerActions.objectAt(at);
                                const button = customFooterButton(action);
                                if (button && button.highlighted)
                                    return action.nodeId;
                            }
                            return "";
                        }
                    }
                    onObjectAdded: (at, object) => cell.dialog = object
                }
                Instantiator {
                    model: cell.nodeKind === "Sheet" ? 1 : 0
                    delegate: OverlaySheet {
                        parent: probe.contentItem
                        node: cell.given
                        Component.onCompleted: open()
                        function highlightedId() {
                            const button = header.children.find(child => child instanceof QQC2.Button && child.highlighted);
                            return button ? button.objectName : "";
                        }
                    }
                    onObjectAdded: (at, object) => cell.dialog = object
                }
                Instantiator {
                    model: cell.nodeKind === "Dialog" ? 1 : 0
                    delegate: RuleEditor {
                        parent: QQC2.Overlay.overlay
                        node: cell.given
                        controller: ({ choose() {}, edit() {}, escape() {}, press() {}, toggle() {} })
                        Component.onCompleted: open()
                        function highlightedId() {
                            const button = footer.children.find(child => child instanceof QQC2.Button && child.highlighted);
                            return button && button.actionNode ? button.actionNode.id : "";
                        }
                    }
                    onObjectAdded: (at, object) => cell.dialog = object
                }
                Timer {
                    interval: 50
                    repeat: true
                    running: cell.dialog !== null
                    // Settled before the sample, in the same handler, so a sample that throws
                    // (the rule editor's has no `footer`) still lets the test read the cell.
                    onTriggered: {
                        if (cell.dialog.opened !== false)
                            cell.settled = true;
                        cell.defaultButton = cell.dialog.highlightedId();
                    }
                }
                // What the cell drew (its loader is the cell's only child item).
                readonly property var drawnItem: cell.children[0] ? cell.children[0].item : null
                // The body the drawn item shows: a choice in a box of its own, a button with the
                // chevron of a link, or the control alone.
                readonly property string body: drawnItem && drawnItem.boxed === true ? "boxed" : (drawnItem && drawnItem.link === true ? "link" : "plain")
                readonly property string shown: !drawnItem ? "" : (drawnItem.boxed !== undefined ? drawnItem.title : drawnItem.text)
                // The index the choice box the cell draws shows; empty when it draws none.
                // A choice node draws as a note with no box, so the factory record the
                // provider kept (`given.selected`) is what the probe reports for it.
                readonly property string chosen: {
                    const box = findBox(drawnItem);
                    if (box)
                        return String(box.currentIndex);
                    if (given && given.kind === "Choice" && given.selected !== undefined && given.selected !== null)
                        return String(given.selected);
                    return "";
                }
                // The first item below `item` that is a choice box: a count, a model and an index.
                function findBox(item) {
                    if (!item)
                        return null;
                    if (item.count !== undefined && item.model !== undefined && item.currentIndex !== undefined)
                        return item;
                    for (let at = 0; at < item.children.length; ++at) {
                        const found = findBox(item.children[at]);
                        if (found)
                            return found;
                    }
                    return null;
                }
            }
        }
    }
}
