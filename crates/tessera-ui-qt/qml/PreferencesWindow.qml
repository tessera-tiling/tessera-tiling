// SPDX-License-Identifier: GPL-3.0-or-later
// The preferences window: the sections and their search on the left, the rows of the open
// section on the right, the line that reports a refused edit under them. Every text comes from
// the shared catalog through `TextCatalog.tr`; every row is built by the shared factory and handed to
// this file as `RowsModel`.
import QtQuick
import QtQml
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import QtQuick.Window
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

QQC2.ApplicationWindow {
    id: window

    // The section the page shows, an index into the sidebar's sections.
    property int section: 0

    // The rich panel open over the section page: the `panel` role of its section, "" when none.
    property string panel: ""

    // Whether the open panel is the page itself (About) or the whole page, rows included
    // (Layouts): it has no way back and leaves the heading of the page where it is.
    readonly property bool inlinePanel: ShellActions.inlinePanel(panel)

    // Whether a rich panel covers the section page (its heading and feedback line included).
    readonly property bool panelOpen: panel !== "" && !inlinePanel

    // Whether the window draws the live dark theme.
    readonly property bool dark: ShellActions.panelDark(false, Kirigami.Theme.backgroundColor.hslLightness)
    Kirigami.Theme.colorSet: Kirigami.Theme.Window
    Kirigami.Theme.inherit: false

    // The padding of a page (`Spacing::Page`, the compact inset when the window is compact): the
    // chrome above the rows draws it; a page drawn from its tree (`panel` "settings") pads itself.
    readonly property real compactPageInset: Translation.values.measureCompactInset
    // A band made by a Repeater would read its own `rows` property under that name.
    readonly property var pageRows: rows
    readonly property int leadingBands: JSON.parse(rows.bands || "[]").filter(b => b.beforeDescription).length
    // `.page-head p { margin-top: 4px }`: the gap between the stacked parts of a page head.
    readonly property real pageGap: Translation.spacingBand
    readonly property real pageInset: compact ? compactPageInset : Translation.values.spacingPage
    // The scroll bar overlays the page's inset, as the prototype's does: only the part of it that
    // is wider than the inset takes room off the rows (`scrollGutter`), the part of the inset the
    // bar does not fill stays at the page's right (`barFreeInset`), so both sides keep the inset.
    readonly property real scrollGutter: Math.max(0, gutterProbe.implicitWidth - pageInset)
    readonly property real barFreeInset: Math.max(0, pageInset - gutterProbe.implicitWidth)
    readonly property bool treeDrawn: panel === "settings"
    // The space under the last row of the page shown, the core's in both forms. The scroll runs that
    // far past the last card, inside its range: a margin outside the scroll would shrink the
    // viewport and clip the page above the window's edge.
    property real pageTail: ShellActions.pageFoot()

    // The catalog text of `id` naming `page` as its `page` argument; re-evaluates on a language switch.
    function trForPage(id, page) {
        Bus.revision;
        return TextCatalog.trForPage(id, page);
    }

    // Shows the window and brings it to the front, wherever it was.
    function present() {
        visible = true;
        raise();
        requestActivate();
    }

    // The state was replaced: list the sections and show the open one again.
    function reload() {
        sidebar.reload();
        sectionModel.load();
        window.section = ShellActions.initialSection();
        rows.showSection(section);
    }

    // Opens `index`; a search answer also names the control to scroll to.
    function open(index, anchor) {
        window.section = index;
        sidebar.dismissSearch();
        // A rich panel opens when the reader asks for it; About is the page itself.
        const role = ShellActions.panelRole(index);
        window.panel = ShellActions.inlinePanel(role) ? role : "";
        rows.showSection(index);
        if (anchor !== "") {
            // About and Layouts draw their rows in the panel (a folded help group, the last
            // cards of the page), which scrolls to them; the list of rows is hidden there.
            if (window.panel !== "" && panelHost.item && panelHost.item.reveal) {
                panelHost.item.reveal(anchor);
            } else {
                const row = rows.rowOfAnchor(anchor);
                if (row >= 0) {
                    pageBox.list.positionViewAtIndex(row, ListView.Contain);
                }
            }
            window.resultOpened(index, anchor);
        } else {
            pageBox.list.positionViewAtBeginning();
        }
    }

    // A search result opened on a page whose panel reveals nothing: the core empties the
    // query and focuses its control, the library only shows it.
    function resultOpened(index, anchor) {
        sidebar.dismissSearch();
        ShellActions.openResult(index, anchor);
    }

    // `open` for a caller that passes text first (the shim calls `method(text, number)`).
    function selectSection(anchor, index) {
        open(index, anchor);
    }

    // Floats the Toast node `notice` over the window for a few seconds; `undoAction` runs the
    // action that node carries (none offers no button), named `undoName` for the tests.
    function say(notice, undoAction, undoName, pageId) {
        toast.show(notice, undoAction, undoName, pageId);
    }

    // A page's own notice left its page: the core expired it.
    function closePageToast() {
        toast.closePageToast();
    }

    // What `tests/qt_ui/peer_frames.rs` reads: after `collectFrames()`, `frames` holds the place of
    // every visible item that names the node it draws (`nodeId`) in the window's coordinates,
    // with its implicit size; `translation` holds the live values of `Translation.qml`.
    property string frames: ""
    property string translation: ""
    property string itemBounds: ""

    function measureItem(name, _unused) {
        const find = item => {
            if (!item)
                return null;
            if (item.objectName === name)
                return item;
            for (const child of item.children ?? []) {
                const hit = find(child);
                if (hit)
                    return hit;
            }
            return null;
        };
        const hit = find(window.contentItem);
        if (!hit) {
            itemBounds = "";
            return;
        }
        const at = hit.mapToItem(null, 0, 0);
        itemBounds = at.x + "," + at.y + "," + hit.width + "," + hit.height;
    }

    function collectFrames() {
        // The page the tree is drawn in: the room its root node is solved in.
        const page = panelHost.item ?? pageColumn;
        const found = [];
        const walk = item => {
            if (item.visible === false)
                return;
            if (item.nodeId) {
                const at = item.mapToItem(null, 0, 0);
                // The page root (ScrollView) reserves rightPadding for its scrollbar; its solved room is availableWidth.
                const w = item === page ? (page.availableWidth ?? item.width) : item.width;
                const h = item === page ? (page.availableHeight ?? item.height) : item.height;
                found.push({ id: item.nodeId, whole: Ui.placesItself(item), wraps: !!item.wrapMode, step: item.numberStep, x: at.x, y: at.y, w: w, h: h, iw: item.implicitWidth, ih: item.implicitHeight });
            }
            if (Ui.placesItself(item))
                return;
            for (const child of item.children)
                walk(child);
        };
        const anchor = page.mapToItem(null, 0, 0);
        found.push({ id: "@anchor", compact: window.compact, x: anchor.x, y: anchor.y, w: page.availableWidth ?? page.width, h: page.availableHeight ?? page.height, iw: 0, ih: 0 });
        walk(window.contentItem);
        frames = JSON.stringify(found);
        translation = JSON.stringify(Object.assign({}, Translation.values, { units: Translation.units }));
    }

    // The footer belongs to the scrolling page. PanelLayout measures and
    // places both peers like the controls above them, including compact pages.
    Item {
        id: restoreFooter
        parent: (panelHost.item?.scroller ?? panelHost.item?.contentItem)?.contentItem ?? null
        readonly property var page: panelHost.item?.page ?? null
        readonly property var group: Ui.part(page, "undo-setting-foot")
        readonly property var help: Ui.part(group, "restore-help")
        readonly property var action: Ui.part(group, "restore-page")
        readonly property string nodeId: group?.id ?? ""
        objectName: "undo-setting-foot"
        visible: !!action
        // The core keeps the room of this line above the group.
        Kirigami.Separator {
            objectName: "restore-divider"
            visible: restoreFooter.group?.divider === true
            width: parent.width
            height: Translation.values.measureHairline
            y: -height - Ui.space(restoreFooter.group?.dividerPad)
        }
        QQC2.Label {
            objectName: "restore-help"
            textFormat: Text.PlainText
            readonly property string nodeId: restoreFooter.help?.id ?? ""
            wrapMode: Text.Wrap
            text: Ui.text(restoreFooter.help)
        }
        QQC2.Button {
            objectName: "restore-page"
            readonly property string nodeId: restoreFooter.action?.id ?? ""
            text: Ui.text(restoreFooter.action)
            Accessible.name: text
            enabled: !!restoreFooter.action?.enabled
            onClicked: Bus.history("restore", nodeId, false)
        }
    }

    PanelLayout {
        id: panelLayout
        panel: panelHost.item
        compact: window.compact
    }

    objectName: "preferences"
    // The measures of `tessera_ui::preferences` (the window size is `WindowSpec::fit` of the work
    // area), set by `runtime::load_preferences`.
    property int fixedWidth: 0
    property int openHeight: 0
    property int minHeight: 0
    property int compactWidth: 0
    // The narrow form comes from the core: WindowSpec derives it from width and threshold.
    readonly property bool compact: ShellActions.isCompact(width, compactWidth)
    // Where the header's switch packs comes from the core's header node (its layout trail).
    readonly property bool headerTrail: ShellActions.headerTrail()
    // The work area of the screen, a fact the runtime hands to `WindowSpec::fit`; 0 until the
    // window has a screen. The reader cannot change the width (minimum == maximum); long text
    // wraps or elides instead of widening it.
    readonly property int workAreaWidth: Screen.desktopAvailableWidth
    readonly property int workAreaHeight: Screen.desktopAvailableHeight
    width: fixedWidth
    minimumWidth: fixedWidth
    maximumWidth: fixedWidth
    // A compositor may activate the window with a configure of its old size (KWin does), which
    // Qt applies past the maximum: put the fixed width back.
    onActiveChanged: if (active && fixedWidth > 0)
        Qt.callLater(function () {
            if (width !== fixedWidth) {
                width = fixedWidth;
                width = Qt.binding(function () { return fixedWidth; });
            }
        })
    height: openHeight
    minimumHeight: minHeight
    // KWin draws the server-side decoration, so a toolbar under it is a second strip.
    // This window draws its own title bar (caption, organization switch, window buttons)
    // and asks for no server decoration.
    flags: Qt.Window | Qt.FramelessWindowHint
    onVisibleChanged: if (!visible)
        ShellActions.windowClosed()
    onVisibilityChanged: function (visibility) {
        if ((visibility === Window.Maximized && !ShellActions.windowMaximizable()) || visibility === Window.FullScreen)
            showNormal();
    }
    title: trForPage("ui-preferences-window-title", rows.windowTitleName)
    // The window's colours are the live system theme's roles, so the theme itself resolves them.
    color: Kirigami.Theme.backgroundColor
    palette.window: color
    palette.windowText: Kirigami.Theme.textColor
    palette.base: Kirigami.Theme.backgroundColor
    palette.text: Kirigami.Theme.textColor
    palette.placeholderText: Kirigami.Theme.disabledTextColor
    palette.button: Kirigami.Theme.backgroundColor
    palette.buttonText: Kirigami.Theme.textColor

    component CaptionButton: QQC2.ToolButton {
        implicitWidth: Translation.values.measureCaptionButtonWidth
        implicitHeight: Translation.values.measureCaptionButtonHeight
    }

    header: QQC2.ToolBar {
        objectName: "title-bar"
        position: QQC2.ToolBar.Header
        // The least height of the row; the texts of a large font make it higher.
        implicitHeight: Math.max(Translation.values.measureTitlebarHeight, caption.implicitHeight, tilingRow.implicitHeight)
        topPadding: Translation.spacingNone
        bottomPadding: Translation.spacingNone

        Item {
            id: titleRow

            readonly property real gap: Translation.values.spacingRelated
            // The title takes the centre of the bar and gives it up only to stay clear of the icon
            // and of the organization line.
            readonly property real captionStart: titleIcon.width + gap
            readonly property real captionEnd: controls.x - gap - tilingRow.implicitWidth - gap

            anchors.fill: parent

            MouseArea {
                anchors.fill: parent
                onPressed: window.startSystemMove()
            }

            Kirigami.Icon {
                id: titleIcon

                objectName: "titlebar.icon"
                source: ShellActions.applicationIcon()
                width: Translation.iconSmall
                height: Translation.iconSmall
                anchors.verticalCenter: parent.verticalCenter
                Accessible.ignored: true
            }

            QQC2.Label {
                id: caption

                textFormat: Text.PlainText
                objectName: "titlebar.caption"
                text: window.title
                elide: Text.ElideRight
                width: Math.max(0, Math.min(implicitWidth, titleRow.captionEnd - titleRow.captionStart))
                x: Math.max(titleRow.captionStart, Math.min((titleRow.width - width) / 2, titleRow.captionEnd - width))
                anchors.verticalCenter: parent.verticalCenter
            }

            RowLayout {
                id: tilingRow

                objectName: "header.row"
                x: caption.x + caption.width + titleRow.gap
                width: controls.x - titleRow.gap - x
                anchors.verticalCenter: parent.verticalCenter
                spacing: titleRow.gap

                // The spacer before the line takes the room when the core trails the switch;
                // the one after it takes the room when the core packs the line at the start.
                Item {
                    objectName: "header.lead-spacer"
                    visible: window.headerTrail
                    Layout.fillWidth: true
                }

                QQC2.Label {
                    textFormat: Text.PlainText
                    id: tilingState

                    objectName: "header.tiling-state"
                    visible: ShellActions.showOrganizationStatus(window.compact)
                    elide: Text.ElideRight
                    Layout.maximumWidth: Translation.measureHeaderStateMaxWidth
                }

                PillSwitch {
                    id: tiling

                    objectName: "header.tiling"
                    Accessible.name: Ui.tr("ui-header-tiling-switch")
                    QQC2.ToolTip.text: Accessible.name
                    QQC2.ToolTip.visible: hovered
                    onToggled: ShellActions.setTiling(checked)
                }

                Item {
                    objectName: "header.tail-spacer"
                    visible: !window.headerTrail
                    Layout.fillWidth: true
                }
            }

            RowLayout {
                id: controls

                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                spacing: Translation.spacingNone

                CaptionButton {
                    objectName: "titlebar.minimize"
                    text: "–"
                    Accessible.name: Ui.tr("ui-window-minimize")
                    onClicked: window.showMinimized()
                }

                CaptionButton {
                    objectName: "titlebar.maximize"
                    text: "□"
                    enabled: ShellActions.windowMaximizable()
                    Accessible.name: Ui.tr("ui-window-maximize")
                    onClicked: window.visibility === Window.Maximized ? window.showNormal() : window.showMaximized()
                }

                CaptionButton {
                    objectName: "titlebar.close"
                    text: "×"
                    Accessible.name: Ui.tr("ui-button-close")
                    onClicked: window.close()
                }
            }
        }
    }

    RowsModel {
        id: rows
    }

    SectionsModel {
        id: sectionModel
    }

    Component {
        id: rulesPanel

        RulesPagePanel {
            headerSlot: pageHeader.trailing
        }
    }

    Component {
        id: shortcutsPanel

        ShortcutsPanel {
            // The guide button moves into the title row's slot while the window is wide.
            headerSlot: pageHeader.trailing
        }
    }

    Component {
        id: settingsPanel

        SettingsPanel {
            section: window.section
        }
    }

    Component {
        id: layoutsPanel

        LayoutGalleryPanel {
            rowsModel: rows
        }
    }

    Component {
        id: aboutPanel

        AboutPanel {
            rowsModel: rows
        }
    }

    Component {
        id: areasPanel

        AreasPanel {}
    }

    Connections {
        target: Bus

        function onRefresh() {
            window.reload();
            window.readTiling();
        }

        // A link of a page ("Keyboard commands" on Mouse) opens another page.
        function onOpenSection(position) {
            if (window.section !== position) {
                window.open(position, "");
            }
        }

        // The controller put the focus on a row of the sidebar.
        function onFocusSection(position) {
            sidebar.focusRow(position);
        }

        // The controller drew a page: the notices may have changed with it.
        function onRendered() {
            window.pageTail = ShellActions.pageFoot();
            rows.refresh();
            const previousCount = sectionModel.count;
            sectionModel.refreshNav();
            if (sectionModel.count !== previousCount) {
                // Resolve the controller's page against the new rows without dismissing search.
                window.section = ShellActions.initialSection();
                const role = ShellActions.panelRole(window.section);
                window.panel = ShellActions.inlinePanel(role) ? role : "";
            }
        }
        // The controller closed the window: an Escape no page and no search took.
        function onCloseWindow() {
            window.close();
        }
    }

    Toast {
        id: toast
    }

    Connections {
        target: Bus

        function onAlert(words) {
            toast.Accessible.announce(words, Accessible.Assertive);
        }

        function onToast(message, error) {
            const info = JSON.parse(Bus.history("read", "", false) || "{}");
 window.say({ text: message, spoken: info.spoken, undo: info.undo || "", failure: error, undoId: info.undoId || "" },
                       () => Bus.history("press", info.undoId, false));
        }

        // The controller's timer ended: the window's own toast goes.
        function onToastHidden() {
            toast.hideWindowToast();
        }
    }

    Component.onCompleted: {
        // The text scale of `Translation` is measured in this window's items.
        Translation.host = window.contentItem;
        Bus.attach();
        window.section = ShellActions.initialSection();
        window.reload();
        window.readTiling();
        // A window that opens on a section with a rich panel (About, the page itself)
        // shows the panel at once.
        window.panel = ShellActions.panelRole(window.section);
    }

    // Reads the session's organization state into the switch of the title bar and its line.
    function readTiling() {
        const reason = ShellActions.tilingReason();
        tiling.enabled = reason.length === 0;
        tiling.checked = tiling.enabled && ShellActions.tilingEnabled();
        tiling.Accessible.description = reason;
        tilingState.text = ShellActions.tilingStateText();
    }

    // Let the page finish placing its delegates. Read the current focus again in
    // case a row was replaced or another key arrived before the layout settled.
    onActiveFocusItemChanged: Qt.callLater(window.revealFocus)

    function revealFocus() {
        const item = window.activeFocusItem;
        const page = panelHost.item;
        const view = page ? (page.scroller ?? page.contentItem) : pageBox.list;
        if (!view || !view.visible || view.height <= 0)
            return;

        // Only descendants of the scrolling content move with it. Leave the
        // sidebar, scroll bars and overlays alone.
        let ancestor = item;
        while (ancestor && ancestor !== view.contentItem)
            ancestor = ancestor.parent;
        if (!ancestor)
            return;

        const top = item.mapToItem(view, 0, 0).y;
        const overflow = top + item.height - view.height;
        if (top >= 0 && overflow <= 0)
            return;

        // Move just the clipped edge into view, immediately even with reduced motion.
        const first = view.originY - view.topMargin;
        const last = view.originY + view.contentHeight + view.bottomMargin - view.height;
        const delta = top < 0 ? top : overflow;
        view.contentY = Math.max(first, Math.min(last, view.contentY + delta));
    }

    // A recorder can give focus to one of its internal buttons.
    function recording(item) {
        for (let current = item; current; current = current.parent) {
            if (current.recording)
                return true;
        }
        return false;
    }

    // Leave the shortcut with the editor even when its text buffer is empty.
    function editing(item) {
        for (let current = item; current; current = current.parent) {
            if (current instanceof TextInput || current instanceof TextEdit)
                return true;
        }
        return window.recording(item);
    }

    Shortcut {
        id: undoShortcut
        objectName: "undo-shortcut"
        sequence: ShellActions.undoSequence()
        enabled: ShellActions.undoAllowed(window.editing(window.activeFocusItem))
        onActivated: Bus.history("undo", "", toast.undoFocused)
    }
    // The core says which keys take the reader to the search field, and when.
    Shortcut {
        objectName: "search-shortcut"
        sequence: ShellActions.searchSequence()
        onActivated: {
            if (ShellActions.searchListens(window.recording(window.activeFocusItem)))
                sidebar.searchField.forceActiveFocus();
        }
    }

    // The compact window has no sidebar and, as in the prototype, no search: Ctrl+K has no
    // field to reach there.

    ColumnLayout {
        // A direct key event can reach the focus chain without passing
        // through Qt's shortcut map. Only claim it after the child declined.
        Keys.priority: Keys.AfterItem
        Keys.onPressed: event => {
            if (undoShortcut.enabled && event.key === Qt.Key_Z && event.modifiers === Qt.ControlModifier) {
                event.accepted = true;
                Bus.history("undo", "", toast.undoFocused);
            }
        }
        anchors.fill: parent
        spacing: Translation.spacingNone

        // The compact window: the search field and the selector of the sections, in a band
        // under the header (the sidebar is gone).
        CompactBand {
            id: band

            sections: sectionModel
            section: window.section
            compact: window.compact
            onSectionChosen: index => window.open(index, "")
        }

        Kirigami.Separator {
            visible: window.compact
            Layout.fillWidth: true
        }

        RowLayout {
            objectName: "body"
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: Translation.spacingNone

            Sidebar {
                id: sidebar

                objectName: "sidebar"
                // The compact window has no room for the sidebar: the selector of the sections
                // takes its place.
                visible: !window.compact
                Layout.preferredWidth: Translation.measureNavigationWidth
                // One width for every page: a RowLayout grows or shrinks an item that only states a
                // preferred width by what the page beside it asks for, and the divider moved with
                // every section.
                Layout.minimumWidth: Translation.measureNavigationWidth
                Layout.maximumWidth: Translation.measureNavigationWidth
                Layout.fillHeight: true
                current: window.section

                onOpened: (index, anchor) => window.open(index, anchor)
            }

            Kirigami.Separator {
                visible: !window.compact
                Layout.fillHeight: true
            }

            // The page column keeps the width the core caps it at (`Measure::PageColumnMaxWidth`, the
            // column inside the padding, so the page inset stands outside it);
            // these two spacers take the room a wider window leaves, so it stays centred.
            Item {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
            }

            ColumnLayout {
                id: pageColumn
                objectName: "page-column"

                QQC2.ScrollBar {
                    id: gutterProbe

                    visible: false
                    Layout.preferredWidth: 0
                    Layout.preferredHeight: 0
                }
                // A stated width, not a grown one: the spacers beside it take the surplus and the
                // column shrinks under a narrow window.
                // The scroll-bar gutter the pages take off their rows (`PageList`, `SettingsPanel`)
                // is added here, so the rows keep the 704 the core names.
                Layout.preferredWidth: Translation.values.measurePageColumnMaxWidth + 2 * window.pageInset + window.scrollGutter
                Layout.maximumWidth: Translation.values.measurePageColumnMaxWidth + 2 * window.pageInset + window.scrollGutter
                Layout.minimumWidth: 0
                Layout.fillHeight: true
                // The page pads itself (`pageInset`): the chrome above the rows and the pages
                // not drawn from a tree carry it as their own margin.
                spacing: window.pageGap

                // The title row: the title of the page. The rules page's New rule button is right
                // of the title in the wide window (and under the description in the compact one,
                // below); a loader holds it so that exactly one control of that name exists.
                PageHeader {
                    id: pageHeader

                    Layout.fillWidth: true
                    Layout.topMargin: window.compact ? Translation.spacingCompactPageTop : window.pageInset
                    Layout.leftMargin: window.pageInset
                    Layout.rightMargin: window.pageInset
                    title: rows.headerTitle
                    panelOpen: window.panelOpen
                }

                Repeater {
                    model: window.leadingBands

                    FailureBand {
                        required property int index
                        place: index
                        rows: window.pageRows
                        inset: window.pageInset
                        panelOpen: window.panelOpen
                    }
                }

                QQC2.Label {
                    textFormat: Text.PlainText
                    objectName: "page-description"
                    Layout.fillWidth: true
                    Layout.maximumWidth: Translation.measureDescriptionMaxWidth
                    Layout.minimumWidth: 0
                    Layout.leftMargin: window.pageInset
                    Layout.rightMargin: window.pageInset
                    visible: !window.panelOpen && text !== ""
                    font.pointSize: Translation.fontPointSizeBody
                    text: rows.description
                    wrapMode: Text.Wrap
                    color: Ui.mutedText
                }

                Repeater {
                    model: 3 - window.leadingBands

                    FailureBand {
                        required property int index
                        place: window.leadingBands + index
                        rows: window.pageRows
                        inset: window.pageInset
                        panelOpen: window.panelOpen
                    }
                }

                StyleRestart {
                    rows: rows
                    Layout.leftMargin: window.pageInset
                    Layout.rightMargin: window.pageInset
                    panelOpen: window.panelOpen
                }

                // A nested layout fills the height by default, and with no visible child its
                // maximum height is unbounded: empty, this row would take half the page's height.
                // The condition repeats the buttons' own: a child's `visible` follows its parent's,
                // so the row cannot be shown by reading it.
                PanelButtons {
                    role: ShellActions.panelRole(window.section)
                    Layout.leftMargin: window.pageInset
                    Layout.rightMargin: window.pageInset
                    panel: window.panel
                    panelOpen: window.panelOpen
                    inline: ShellActions.inlinePanel(role)
                    title: ShellActions.panelTitle(role)
                    onPanelChosen: role => window.panel = role
                }

                // The rows scroll under the title and the description, which stay in place: a
                // rule above the box says so once the rows have moved.
                Kirigami.Separator {
                    objectName: "page-header-rule"
                    Layout.leftMargin: window.pageInset
                    Layout.rightMargin: window.pageInset
                    Layout.fillWidth: true
                    visible: ShellActions.pageHeaderSeparator(window.panel !== "", pageBox.list.contentY, pageBox.list.originY)
                }

                // The rows, in a box of their own: the scroll bar sits at its right edge and the
                // rows keep a constant gutter for it (a margin that followed the overflow would
                // loop: it changes the width, the width the content height), so it never covers
                // the border of a card. The header of the list is the Shortcuts page's own filter.
                PageList {
                    id: pageBox

                    rowsModel: rows
                    Layout.leftMargin: window.pageInset
                    Layout.rightMargin: window.barFreeInset
                    Layout.bottomMargin: window.pageInset
                    panel: window.panel
                    list.bottomMargin: window.pageTail
                }

                Loader {
                    id: panelHost

                    objectName: "panel-host"
                    // The solver includes the page inset in the panel viewport.
                    Layout.leftMargin: 0
                    Layout.rightMargin: 0
                    // The panel pads itself by its inset, so the margin is the lead's gap less the column's own gap and that inset.
                    Layout.topMargin: item && item.lead !== undefined ? item.lead + Ui.space("section") - window.pageGap - item.pageInset : 0
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    // A panel taller than the window shrinks here and scrolls inside: its
                    // implicit height (the content height) must not become the layout's minimum
                    // or the column runs past the window's bottom edge.
                    Layout.minimumHeight: 0
                    active: window.panel !== ""
                    visible: active
                    sourceComponent: window.panel === "rules" ? rulesPanel : window.panel === "layouts" ? layoutsPanel : window.panel === "about" ? aboutPanel : window.panel === "areas" ? areasPanel : window.panel === "shortcuts" ? shortcutsPanel : window.panel === "settings" ? settingsPanel : null
                    onLoaded: item.objectName = "panel"
                }
                // Every panel is a ScrollView over a Flickable: the tail is that Flickable's bottom
                // margin. A page drawn from its tree has a Flickable of its own, which keeps it.
                Binding {
                    target: panelHost.item ? panelHost.item.contentItem : null
                    property: "bottomMargin"
                    value: window.treeDrawn ? 0 : window.pageTail
                }
            }

            Item {
                Layout.fillWidth: true
                Layout.minimumWidth: 0
            }
        }
    }
}
