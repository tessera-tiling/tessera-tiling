// SPDX-License-Identifier: GPL-3.0-or-later
// AboutPanel.qml
// The About and diagnostics page: what Tessera is in one card (its version and license and the
// environment it runs in), whether the snapshot was read, what this system does not offer, the
// problems the session found, then the help, one card of four folds, each folded until asked
// for (the report to share, the recovery commands, the log rows of the page, the license). The
// cards, the facts, the warnings and the buttons are the tree `tessera_ui` declares for the page
// (`pages::about`), drawn: `AboutController` hands it over and carries the button a reader
// pressed back. The page is realized in the order of the tree: the items of `flatten` go to the
// delegate of their type, with the gap the page node declares between them, and the QML picks
// only the native component of each. What the tree does not model stays here: the integration
// panel's question, the report, the log rows (`rowsModel`) and the question before the layouts
// are restored. The cards of the identity, of the session, of the problems and of the help are
// components of their own.
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import Qt.labs.qmlmodels
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

QQC2.ScrollView {
    id: root
    objectName: "about-page"

    // compact window has no room for wide form card: parts stack.
    readonly property bool compact: Ui.compact
    readonly property bool dark: Ui.dark
    // What the controller hands over: the page's tree, the drawn values of the realization, the
    // question the controller holds open, and whether an integration change runs and what it said.
    property var model: ({ tree: null, drawn: null, dialog: null, busy: false, result: "" })
    readonly property var page: model.tree
    readonly property string nodeId: page ? page.id.substring(0, page.id.lastIndexOf("/")) : ""
    readonly property var drawn: model.drawn
    readonly property var sessionGroup: keyed(page, "group", "session")
    readonly property var session: Ui.part(sessionGroup, "card")
    readonly property var help: Ui.part(page, "help")
    readonly property var helpCard: Ui.part(help, "card")
    readonly property var report: Ui.part(helpCard, "report")
    readonly property var recovery: Ui.part(helpCard, "recovery")
    readonly property var buttons: Ui.part(Ui.part(recovery, "body"), "buttons")
    readonly property var license: Ui.part(helpCard, "license")
    readonly property var advanced: Ui.part(helpCard, "advanced")
    readonly property var hiddenGroup: keyed(page, "group", "hidden")
    readonly property var hidden: Ui.part(hiddenGroup, "card")
    // Whether the "Restore layouts?" question is open: the change is sent only while it is.
    // The question is the node the state holds; the page asks and answers it.
    readonly property bool resetAsked: root.resetQuestion !== null
    // The question the state holds, if any: the page's own ("Restore layouts?") or the consent
    // of an integration change. The key of the node says which one it is.
    readonly property var question: model.dialog ?? null
    readonly property var consentQuestion: question && question.key === "consent" ? question : null
    readonly property var resetQuestion: question && question.key === "reset-layouts" ? question : null
    // The window's rows of this section (the log switch and the language note), drawn in the
    // log group so they follow the help order instead of sitting above the page.
    property var rowsModel: null
    // The card a search answer scrolled to; the view stays on it while the page lays out.
    property Item revealCard: null
    // Whether `scrollTo` is moving the view: any other move is the reader's and lets go of the card.
    property bool following: false
    // The page and view heights `scrollTo` last saw: a move to the end while either differs is
    // the Flickable's fixup of a resize; the same move at these heights is the reader's.
    property real seenHeight: -1
    property real seenViewHeight: -1
    // The items of the page in the core's order and what each draws (`flatten`), and the folds of
    // the Help group, once they exist.
    property var specs: ({})
    property Item folds: null
    ListModel {
        id: order
    }

    Layout.fillWidth: true
    Layout.fillHeight: true
    contentWidth: availableWidth
    // Room under the last card, so the page's end is not flush with the window's edge.
    contentHeight: column.implicitHeight + Ui.space("related")

    // The page as one list of items in the core's order. A card the tree states unfolds into its
    // title, its button and its lines, and its rows are drawn together, by the place of the first
    // of them. `order` holds the keys and changes only when an item comes or goes, so a delegate
    // that stays keeps the focus; `specs` holds what each draws.
    function flatten(tree) {
        const items = [];
        // `holder` is the group the node stands in, whose `align` places it on its line.
        const add = (type, node, name, holder) => items.push({ type: type, node: node, name: name ?? "", holder: holder ?? null, key: type + "|" + node.id });
        // The title of a headed group is its first child, a heading of its own level.
        const titleOf = group => group.children.find(child => child.name === "heading") ?? group;
        const unfoldSession = group => {
            add("heading", titleOf(group), "diag-session-heading");
            let hasCard = false;
            for (const child of group.children) {
                if (child.name === "actions" && child.children.length > 0) {
                    add("refresh", child.children[0], "", child);
                } else if (child.name === "card") {
                    add("session-rows", child);
                    hasCard = true;
                } else if (child.name === "snapshot") {
                    add("note", child, "diag-snapshot");
                }
            }
            if (!hasCard)
                add("session-rows", group);
        };
        const unfoldHidden = group => {
            add("heading", titleOf(group), "diag-hidden-title");
            for (const child of group.children) {
                if (child.name === "hint") {
                    add("note", child, "diag-hidden-hint");
                } else if (child.name === "card") {
                    add("hidden-rows", child);
                }
            }
        };
        for (const node of tree ? tree.children : []) {
            if (node.kind === "Banner") {
                add("banner", node);
            } else if (node.name === "card" && node.key === "identity") {
                add("identity", node);
            } else if (node.name === "health") {
                add("heading", node, "diag-health-heading");
                add("health", node);
            } else if (node.name === "group" && node.key === "session") {
                unfoldSession(node);
            } else if (node.name === "group" && node.key === "hidden") {
                unfoldHidden(node);
            } else if (node.name === "group" && node.key === "warnings") {
                add("warnings", node);
            } else if (node.name === "integration") {
                add("integration", node);
            } else if (node.name === "help") {
                add("heading", node, "diag-help-title");
                add("folds", node);
            }
        }
        // The line of what the last button did stands at the end; it has no node while the
        // page has nothing to say.
        const status = tree ? (tree.children.find(child => child.name === "status") ?? null) : null;
        items.push({ type: "status", node: status, name: "", holder: null, key: "status" });
        return items;
    }

    // Shows `items`: the list keeps the delegates of the items that stay.
    function show(items) {
        // Preserve the declared containers around the flattened delegate model.
        const blocks = [];
        for (const item of items) {
            const group = [sessionGroup, hiddenGroup, help].find(part => part && (part === item.node || item.node?.id.startsWith(part.id + "/")));
            const key = group ? group.id : item.key;
            if (!blocks.length || blocks[blocks.length - 1].key !== key)
                blocks.push({ key, groupId: group?.id ?? "", parts: [] });
            blocks[blocks.length - 1].parts.push({ key: item.key, type: item.type });
        }
        const keys = blocks.map(block => block.key);
        const specs = {};
        items.forEach(item => { specs[item.key] = item; });
        root.specs = specs;
        for (let at = order.count - 1; at >= 0; at--) {
            if (!keys.includes(order.get(at).key))
                order.remove(at);
        }
        blocks.forEach((block, at) => {
            // A block that stays can have another place: it moves with its controls.
            let from = at;
            while (from < order.count && order.get(from).key !== block.key)
                ++from;
            if (from >= order.count)
                order.insert(at, block);
            else {
                if (from !== at)
                    order.move(from, at, 1);
                const parts = order.get(at).parts;
                block.parts.forEach((part, i) => {
                    if (i >= parts.count || parts.get(i).key !== part.key)
                        parts.insert(i, part);
                });
                if (parts.count > block.parts.length)
                    parts.remove(block.parts.length, parts.count - block.parts.length);
            }
        });
    }

    // The child of `node` the tree calls `name` under `key`, `null` when it has none.
    function keyed(node, name, key) {
        return node ? (node.children.find(child => child.name === name && child.key === key) ?? null) : null;
    }

    // Tells the controller the reader pressed the button `node`.
    function press(node) {
        if (node)
            about.press(node.id);
    }

    // `text` as rich text with every `command` set in monospace; the rest is escaped, so a
    // catalog sentence never reads as markup.
    function withCode(text, command) {
        const escape = part => part.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
        return text.split(command).map(escape).join("<code>" + command + "</code>");
    }

    // Unfolds the help fold that holds `anchor` and scrolls it into view, so a search answer
    // lands on a shown control.
    function reveal(anchor) {
        // The core opens the fold that holds the anchor and says which fold it was.
        const fold = about.reveal(anchor);
        const card = root.folds ? root.folds.cardFor(fold) : null;
        if (card) {
            // A page just opened has not laid its cards out yet, and the cards above this one
            // still grow as the page fills: the view follows the card until the reader scrolls.
            root.revealCard = card;
            Qt.callLater(root.scrollTo, card);
        }
    }

    function placed() {
        if (root.revealCard)
            root.scrollTo(root.revealCard);
    }

    // Scrolls the page so `card` (a card or a fold of the help card) starts at the top of the
    // view, or as far as the page goes; either way its top is in view.
    function scrollTo(card) {
        // A follow queued before the reader let go of the card.
        if (card !== root.revealCard)
            return;
        column.ensurePolished();
        const view = root.contentItem;
        root.following = true;
        const top = card.mapToItem(view.contentItem, 0, 0).y;
        view.contentY = Math.max(0, Math.min(top, view.contentHeight - view.height));
        root.seenHeight = view.contentHeight;
        root.seenViewHeight = view.height;
        root.following = false;
    }

    // Answers the open question with the button `name` of its node: the controller decides what
    // the answer does. A question that is not open has no button to press.
    function answer(name) {
        const node = Ui.part(root.question, name);
        if (node)
            about.press(node.id);
    }

    // Reads the session facts again from the application's current snapshot.
    function reload() {
        about.load();
        // A card that the facts show or hide moves the cards after it: lay the column out now,
        // not at a polish a page without a window never gets.
        column.ensurePolished();
    }

    AboutController {
        id: about
        objectName: "about-controller"
        onDataChanged: {
            root.model = JSON.parse(data);
            root.show(root.flatten(root.page));
            // The state holds the question that is asked; the page shows it while it is.
            if (root.consentQuestion && !consentPrompt.opened)
                consentPrompt.open();
            else if (!root.consentQuestion && consentPrompt.opened)
                consentPrompt.close();
            if (root.resetQuestion && !resetPrompt.opened)
                resetPrompt.open();
            else if (!root.resetQuestion && resetPrompt.opened)
                resetPrompt.close();
        }
    }

    // The page lays out as it fills: the view follows the revealed card until the reader scrolls
    // (a flick, the scroll bar, Page Up or Down: whatever moves the view but `scrollTo`).
    Connections {
        target: root.revealCard
        ignoreUnknownSignals: true

        function onYChanged() {
            Qt.callLater(root.scrollTo, root.revealCard);
        }
    }

    Connections {
        target: root.revealCard ? root.contentItem : null
        ignoreUnknownSignals: true

        function onContentHeightChanged() {
            Qt.callLater(root.scrollTo, root.revealCard);
        }

        // A viewport that grows or shrinks (the window settles, a bar above it changes) moves
        // the view the same way: follow the card again at the new size.
        function onHeightChanged() {
            Qt.callLater(root.scrollTo, root.revealCard);
        }

        // A page that shrinks below the view, or a view that resizes, pulls it to the new end
        // (the Flickable's fixup): the page moved, not the reader. A move to the end at the
        // sizes `scrollTo` saw (Page Down, the bar dragged to the end) is the reader's,
        // however it lands.
        function onContentYChanged() {
            const view = root.contentItem;
            const resized = view.contentHeight !== root.seenHeight || view.height !== root.seenViewHeight;
            const atEnd = view.contentY === Math.max(0, view.contentHeight - view.height);
            if (!root.following && !(resized && atEnd))
                root.revealCard = null;
        }
    }

    Component.onCompleted: {
        Ui.host = QQC2.ApplicationWindow.window ?? Ui.host;
        // The ScrollView's own Flickable, named so the tests read where the page is scrolled.
        root.contentItem.objectName = "about-view";
        Bus.attach();
        root.reload();
    }

    Connections {
        target: Bus

        function onRefresh() {
            root.reload();
        }

        function onRendered() {
            about.render();
        }
    }

    // The page, realized in the order the core gives it: every item of `order` is drawn by the
    // delegate its type names, with the gap the page node declares between them.
    ColumnLayout {
        id: column
        objectName: "about-body"
        readonly property string nodeId: root.page ? root.page.id : ""
        width: root.availableWidth
        spacing: Ui.space(root.page ? root.page.gap : null)
        readonly property real tightTop: Translation.values.spacingRelated - column.spacing

        Repeater {
            model: order

            ColumnLayout {
                required property string groupId
                required property var parts
                readonly property string nodeId: groupId
                Layout.fillWidth: true
                spacing: column.spacing
                Repeater {
                    model: parts
                    delegate: partsChooser
                }
            }
        }

        DelegateChooser {
            id: partsChooser
            role: "type"

            DelegateChoice {
                roleValue: "banner"

                StatusBand {
                    required property string key
                    readonly property var node: root.specs[key]?.node ?? null
                    readonly property var lines: Ui.parts(Ui.part(node, "text"), "line")
                    readonly property var bannerAction: node?.children.find(child => child.kind === "Button") ?? null
                    readonly property string nodeId: node?.id ?? ""
                    objectName: "about-banner-" + (node?.key ?? "")
                    Layout.fillWidth: true
                    text: Ui.text(lines[0] ?? null)
                    textWeight: Ui.weight(lines[0] ?? null)
                    detail: lines.slice(1).map(line => Ui.text(line)).join("\n")
                    symbol: node?.symbol ?? ""
                    art: node?.symbolArt ?? null
                    actionText: Ui.text(bannerAction)
                    onActionClicked: if (bannerAction) about.press(bannerAction.id)
                }
            }

            // The product at a glance, in one card: its mark, name, version and license, the
            // environment as chips, and the copy of all of it at the right.
            DelegateChoice {
                roleValue: "identity"

                IdentityCard {
                    required property string key
                    identity: root.specs[key]?.node ?? null
                    drawn: root.drawn
                    compact: root.compact
                    controller: about
                }
            }

            // The strip of four cards under the identity: what the session reads, each with its level.
            DelegateChoice {
                roleValue: "health"

                HealthStrip {
                    required property string key
                    strip: root.specs[key]?.node ?? null
                    drawn: root.drawn
                }
            }

            // What the last button did (a copy, the refresh), as the line the tree declares.
            DelegateChoice {
                roleValue: "status"

                QQC2.Label {
                    textFormat: Text.PlainText
                    readonly property string nodeId: node?.id ?? ""
                    required property string key
                    readonly property var node: root.specs[key]?.node ?? null
                    objectName: "about-status"
                    visible: node !== null
                    Layout.fillWidth: true
                    Layout.margins: Translation.values.spacingTight
                    text: Ui.text(node)
                    wrapMode: Text.Wrap
                    color: node && node.level === "failure" ? Translation.stateText(Kirigami.Theme.negativeTextColor, Kirigami.Theme.backgroundColor) : Kirigami.Theme.textColor
                    Accessible.name: text
                    Accessible.role: Accessible.StatusBar
                }
            }

            // The title of a group the tree states (Session, what is not offered, Help).
            DelegateChoice {
                roleValue: "heading"

                GroupHeading {
                    readonly property string nodeId: spec.node?.name === "heading" ? spec.node.id : ""
                    // The title a group carries itself has no node of its own.
                    readonly property string titleOf: nodeId === "" ? spec.node?.id ?? "" : ""
                    required property string key
                    readonly property var spec: root.specs[key] ?? ({ name: "", node: null })
                    objectName: spec.name
                    Layout.fillWidth: true
                    // The title's own band is the whole gap under it: the page's spacing
                    // stays between the groups.
                    Layout.bottomMargin: -column.spacing
                    title: Ui.text(spec.node)
                }
            }

            DelegateChoice {
                roleValue: "refresh"

                RowLayout {
                    required property string key
                    readonly property string nodeId: root.specs[key]?.holder?.id ?? ""
                    Layout.alignment: Ui.alignment(root.specs[key]?.holder ?? null, false)
                    OutlineButton {
                        readonly property string nodeId: node?.id ?? ""
                        objectName: "diag-refresh"
                        readonly property var node: root.specs[key]?.node ?? null
                        Layout.alignment: Ui.alignment(root.specs[key]?.holder ?? null, false)
                        text: Ui.text(node)
                        Accessible.name: text
                        onClicked: root.press(node)
                    }
                }

            }

            // What the snapshot holds: the layout, the monitors and the windows, one row each.
            // The tree has no row without a snapshot, and the card goes with them.
            DelegateChoice {
                roleValue: "session-rows"

                SessionCard {
                    session: root.session
                    Layout.topMargin: column.tightTop
                    drawn: root.drawn
                    compact: root.compact
                }
            }

            // A line of a card the tree states under its title: the state of the snapshot, the
            // hint of what the system does not offer.
            DelegateChoice {
                roleValue: "note"

                QQC2.Label {
                    readonly property string nodeId: spec.node?.id ?? ""
                    required property string key
                    readonly property var spec: root.specs[key] ?? ({ name: "", node: null })
                    objectName: spec.name
                    Layout.fillWidth: true
                    Layout.topMargin: spec.name === "diag-hidden-hint" ? 0 : column.tightTop
                    text: spec.name === "diag-hidden-hint" ? root.withCode(Ui.text(spec.node), spec.node.code) : Ui.text(spec.node)
                    textFormat: spec.name === "diag-hidden-hint" ? Text.RichText : Text.PlainText
                    wrapMode: Text.Wrap
                    font.pointSize: Translation.fontPointSizeBody
                    color: Qt.alpha(Ui.textColor, Translation.opacityDescription)
                    Accessible.name: text
                }
            }

            // The opt-in integration of the session: what it is, the state it is in and the
            // changes that state offers. A button asks the controller, and the controller asks
            // the reader before anything changes.
            DelegateChoice {
                roleValue: "integration"

                IntegrationGroup {
                    required property string key
                    integration: root.specs[key]?.node ?? null
                    result: root.model.result
                    drawn: root.drawn
                    controller: about
                }
            }

            // What this system does not support, and why: the only page that says it. The card
            // is the one the tree declares.
            DelegateChoice {
                roleValue: "hidden-rows"

                Item {
                    readonly property string nodeId: root.hidden?.id ?? ""
                    id: hiddenCard
                    objectName: "diag-hidden"
                    Layout.fillWidth: true
                    Layout.topMargin: column.tightTop
                    implicitHeight: hiddenBody.implicitHeight

                    CardSegment {
                        position: "only"
                        card: root.drawn ? root.drawn.card : null
                    }

                    ColumnLayout {
                        readonly property string nodeId: Ui.part(root.hidden, "none")?.id ?? ""
                        id: hiddenBody
                        anchors.fill: parent
                        spacing: Translation.values.spacingRelated

                        QQC2.Label {
                            textFormat: Text.PlainText
                            readonly property string nodeId: Ui.part(noneNode, "title")?.id ?? ""
                            objectName: "diag-hidden-none"
                            readonly property var noneNode: Ui.part(root.hidden, "none")
                            Layout.fillWidth: true
                            visible: noneNode !== null
                            text: Ui.text(Ui.part(noneNode, "title")) || Ui.text(noneNode)
                            font.pointSize: Translation.fontPointSizeBody
                            wrapMode: Text.Wrap
                            Accessible.name: text
                        }

                        Repeater {
                            model: Ui.parts(root.hidden, "row")

                            ColumnLayout {
                                readonly property string nodeId: modelData?.id ?? ""
                                required property int index
                                required property var modelData
                                objectName: "diag-hidden-" + index
                                readonly property string text: Ui.part(modelData, "title").value ?? ""
                                readonly property string description: Ui.part(modelData, "reason").value ?? ""
                                Layout.fillWidth: true
                                spacing: Translation.spacingHairline
                                Accessible.name: text
                                Accessible.description: description

                                QQC2.Label {
                                    textFormat: Text.PlainText
                                    readonly property string nodeId: Ui.part(parent.modelData, "title")?.id ?? ""
                                    Layout.fillWidth: true
                                    text: parent.text
                                    font.pointSize: Translation.fontPointSizeBody
                                    font.weight: Ui.weight(Ui.part(parent.modelData, "title"))
                                    wrapMode: Text.Wrap
                                    Accessible.ignored: true
                                }

                                QQC2.Label {
                                    textFormat: Text.PlainText
                                    readonly property string nodeId: Ui.part(parent.modelData, "reason")?.id ?? ""
                                    Layout.fillWidth: true
                                    text: parent.description
                                    font.pointSize: Translation.fontPointSizeBody
                                    color: Qt.alpha(Ui.textColor, Translation.opacityDescription)
                                    wrapMode: Text.Wrap
                                    Accessible.ignored: true
                                }
                            }
                        }
                    }
                }
            }

            // The notices of the page, as the banner the tree declares: the problems of the
            // snapshot, the saved area rules that cannot act, the conflicts under their count
            // and the failed save.
            DelegateChoice {
                roleValue: "warnings"

                ProblemsCard {
                    required property string key
                    warnings: root.specs[key]?.node ?? null
                    drawn: root.drawn
                    controller: about
                }
            }

            // The four folds of the Help group, each folded until asked for.
            DelegateChoice {
                roleValue: "folds"

                HelpFolds {
                    nodeId: root.helpCard?.id ?? ""
                    report: root.report
                    recovery: root.recovery
                    buttons: root.buttons
                    license: root.license
                    advanced: root.advanced
                    rowsModel: root.rowsModel
                    controller: about
                    Component.onCompleted: root.folds = this
                    Component.onDestruction: root.folds = null
                }
            }
        }
    }

    // The question before the integration changes; the change runs only on a yes.
QuestionPrompt {
        id: consentPrompt
        objectName: "about-consent"
        question: root.consentQuestion
        actionPrefix: "about-consent"
        onAnswered: name => root.answer(name)
    }

    // The question before the layouts are restored; closing it any other way is a no.
    ResetPrompt {
        id: resetPrompt
        question: root.resetQuestion
        onAnswered: name => root.answer(name)
    }
}
