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

    // The `panel` role of the rules section: an id, not text.
    readonly property string rulesRole: "rules"

    // The rich panel open over the section page: the `panel` role of its section, "" when none.
    property string panel: ""

    // Whether the open panel is the page itself (About) or the whole page, rows included
    // (Layouts): it has no way back and leaves the heading of the page where it is.
    readonly property bool inlinePanel: ShellActions.inlinePanel(panel)

    // Whether a rich panel covers the section page (its heading and feedback line included).
    readonly property bool panelOpen: panel !== "" && !inlinePanel

    // Whether the window draws the live dark theme.
    readonly property bool dark: Kirigami.Theme.backgroundColor.hslLightness < 0.5
    Kirigami.Theme.colorSet: Kirigami.Theme.Window
    Kirigami.Theme.inherit: false

    // The padding of a page (`Spacing::Page`, the compact inset when the window is compact): the
    // chrome above the rows draws it; a page drawn from its tree (`panel` "settings") pads itself.
    readonly property real compactPageInset: Translation.measureCompactInset
    // `.page-head p { margin-top: 4px }`: the gap between the stacked parts of a page head.
    readonly property real pageGap: Translation.spacingBand
    readonly property real pageInset: compact ? compactPageInset : Translation.spacingPage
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

    // The `panel` role of the section at `index`, "" when the section has no panel.
    function panelOf(index) {
        const item = sectionRoles.itemAt(index);
        return item ? item.panel : "";
    }

    // The position of the section whose `panel` role is `name`; the open section when none is.
    function sectionOfPanel(name) {
        for (let index = 0; index < sectionRoles.count; index++) {
            if (panelOf(index) === name) {
                return index;
            }
        }
        return window.section;
    }

    // Whether the panel of the section at `index` is part of its page (no button opens it).
    function inlinePanelOf(index) {
        // ShellActions.inlinePanel decides by the Rust `Panel` table.
        return ShellActions.inlinePanel(panelOf(index));
    }

    // The catalog id of the rich panel with the role `name`, empty when there is none.
    function panelTitle(name) {
        return ShellActions.panelTitle(name);
    }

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
        sidebar.searchField.text = "";
        sidebar.reload();
        sectionModel.load();
        rows.showSection(section);
    }

    // Opens `index`; a search answer also names the control to scroll to.
    function open(index, anchor) {
        window.section = index;
        sidebar.dismissSearch();
        // A rich panel opens when the reader asks for it; About is the page itself.
        const role = window.panelOf(index);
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
        } else {
            pageBox.list.positionViewAtBeginning();
        }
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
                found.push({ id: item.nodeId, x: at.x, y: at.y, w: w, h: h, iw: item.implicitWidth, ih: item.implicitHeight });
            }
            for (const child of item.children)
                walk(child);
        };
        const anchor = page.mapToItem(null, 0, 0);
        found.push({ id: "@anchor", x: anchor.x, y: anchor.y, w: page.availableWidth ?? page.width, h: page.availableHeight ?? page.height, iw: 0, ih: 0 });
        walk(window.contentItem);
        frames = JSON.stringify(found);
        const values = {};
        // Qt6 QML singletons return {} for `for..in`, so list Translation's numeric keys explicitly.
        const names = [
            "spacingPage", "spacingSection", "spacingRelated", "spacingTight",
            "spacingComfortable", "spacingGutter", "spacingNone", "spacingHairline",
            "spacingBand", "spacingHead", "spacingBanner", "spacingGroup",
            "spacingHeading", "spacingRow", "spacingRowCompact", "spacingHelp", "spacingHeadingIndent",
            "spacingRowPadH", "spacingRowPadV", "spacingRuleRowPadH", "spacingCompactIndent",
            "spacingControlPadV", "spacingControlPadH", "spacingSymbol", "spacingPanelInset",
            "spacingTextInset", "spacingFloat", "spacingNavBand", "spacingListRowGap",
            "spacingInlineOption", "spacingInlineOptionLine", "spacingSheet", "spacingSheetHead",
            "spacingStacked", "spacingBelowPagePicture", "spacingFilterRow", "spacingCaption", "spacingOptionColumn", "spacingRowDescription", "spacingKeycap",
            "controlRegular", "controlCompact",
            "iconSmall", "iconRegular", "iconLarge",
            "textTitle", "textBrand", "textHeading", "textBody", "textCaption", "textMono",
            "textHint", "textNote", "textStatus", "textSubhead", "textCardTitle", "textSheetTitle",
            "measureHeaderGap", "measureMinRowHeight", "measureDescribedRowHeight", "measureSingleRowHeight", "measureAppTileSize", "measureSidebarWidth",
            "measureFooterHeight", "measureValueWidth", "measureSwatchWidth", "measureEntryMinWidth", "measureFilterFieldMinWidth",
            "measureNumberBoxWidth", "measureSelectorWidth",
            "measureAgentCommandMinWidth", "measureSliderWidth", "measureSliderPreferredWidth",
            "measurePopupMaxWidth", "measureCompactInset", "measureCardRadius",
            "measureCardBorder", "measureGroupTitleBand", "measureCaptionWidthHold",
            "measureKnobWidthPriority", "measureNavRowHeight", "measureNavIconSize",
            "measureSearchHeight", "measureTitlebarHeight", "measureSearchResultRows",
            "measureNavLabelChars", "measureSearchEntryChars", "measureSearchLabelChars", "measureSearchPlaceChars",
            "measureDescriptionChars", "measureIntroChars", "measureRowDescriptionChars",
            "measureStateTextChars", "measurePageFadeMillis", "measureHudFadeStepMillis",
            "measureRowHeight", "measureCharPx", "measureRuleRowMinHeight",
            "measureIdentityCardMinHeight", "measureLicenseSummaryMinHeight",
            "measureMinTextWidth", "measureRowTextCompressionResistance",
            "measureRowMinWidthPriority", "measureButtonCompressionResistance",
            "measureSliderNarrowWidth", "measureCardMinWidth", "measureGalleryCardMinWidth",
            "measureFormDialogWidth", "measureFormDialogMinHeight", "measureWideDialogWidth",
            "measureMonitorNameMinWidth", "measureMinTarget", "measurePageColumnMaxWidth",
            "measureHairline", "measureParagraphMaxWidth", "measureHealthBar", "measureDropLine",
            "measureIconSide", "measureStatusItemSide", "measureControlHeight",
            "measureSidebarMaxPercent", "measureFormLabelPercent",
            "measureHeadingTitleMaxPercent", "measureMarkRadiusPercent",
            "measureRadioTitleInset", "measureSidebarRowInset", "measureSidebarInset", "measureSidebarIconGap",
            "measureBrandMarkSize", "measureControlRadius", "measureFieldWidth",
            "measureFieldMinWidth", "measureFieldNarrowWidth", "measureAreaCardMinWidth",
            "measureAreaGlyphSize", "measureSearchWidth", "measureCompactIndent",
            "measureNavigationWidth", "measureHeaderStateMaxWidth", "measureNoticeMaxWidth",
            "measureToastMaxWidth", "measureOrdinalWidth", "measureThumbWidth",
            "measureThumbHeight", "measureWhereThumbHeight", "measureAddCardWidth",
            "measureAddCardImageHeight", "measureNoMatchInset", "measureKeyHintRadius",
            "measureSearchPopupExtra", "measureOrigin", "measureSharpRadius",
            "measureNoMatchPadding", "measureBandBlockInset", "measureBandInlineInset",
            "measureKeyHintInlineInset", "measureKeyHintBlockInset", "measureNoMatchLineInset",
            "measureResultBlockInset", "measureResultInlineInset", "measureStatusBarWidth",
            "measureStatusBarRadius", "measureDescriptionMaxWidth",
            "opacityHint", "opacityOutline", "opacityOutlineSoft", "opacityOutlineMid",
            "opacityHover", "opacitySelection",
            "opacityDescription", "opacityPillOutline", "opacityCardOutline"
        ];
        for (const name of names) {
            if (typeof Translation[name] === "number")
                values[name] = Translation[name];
        }
        translation = JSON.stringify(values);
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
        if (visibility === Window.Maximized || visibility === Window.FullScreen)
            showNormal();
    }
    title: trForPage("ui-preferences-window-title", rows.headerTitle)
    // The window's colours are the live system theme's roles, so the theme itself resolves them.
    color: Kirigami.Theme.backgroundColor
    palette.window: color
    palette.windowText: Kirigami.Theme.textColor
    palette.base: Kirigami.Theme.backgroundColor
    palette.text: Kirigami.Theme.textColor
    palette.placeholderText: Kirigami.Theme.disabledTextColor
    palette.button: Kirigami.Theme.backgroundColor
    palette.buttonText: Kirigami.Theme.textColor

    header: QQC2.ToolBar {
        objectName: "title-bar"
        position: QQC2.ToolBar.Header
        implicitHeight: Translation.measureTitlebarHeight

        RowLayout {
            anchors.fill: parent
            spacing: Translation.spacingRelated

            QQC2.Label {
                objectName: "titlebar.caption"
                text: window.title
                elide: Text.ElideRight
                Layout.fillWidth: true
                Layout.minimumWidth: 48

                MouseArea {
                    anchors.fill: parent
                    onPressed: window.startSystemMove()
                }
            }

            RowLayout {
                objectName: "header.row"
                Layout.fillWidth: true
                spacing: Translation.spacingRelated

            // The spacer before the line takes the room when the core trails the switch;
            // the one after it takes the room when the core packs the line at the start.
            Item {
                objectName: "header.lead-spacer"
                visible: window.headerTrail
                Layout.fillWidth: true
            }

            QQC2.Label {
                id: tilingState

                objectName: "header.tiling-state"
                visible: !window.compact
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

            QQC2.ToolButton {
                objectName: "titlebar.minimize"
                text: "–"
                Accessible.name: Ui.tr("ui-macos-menu-minimize")
                onClicked: window.showMinimized()
            }

            QQC2.ToolButton {
                objectName: "titlebar.close"
                text: "×"
                Accessible.name: Ui.tr("ui-button-close")
                onClicked: window.close()
            }
        }
    }

    RowsModel {
        id: rows
    }

    SectionsModel {
        id: sectionModel
    }

    // One invisible item per section, carrying the `panel` role the window picks the panel by.
    Repeater {
        id: sectionRoles

        model: sectionModel

        Item {
            required property string panel

            visible: false
        }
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
            sectionModel.refreshNav();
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

        function onToast(message, error) {
            window.say({ text: message, undo: "", failure: error, undoId: "" }, null);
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
        window.panel = window.panelOf(window.section);
    }

    // Reads the session's organization state into the switch of the title bar and its line.
    function readTiling() {
        tiling.checked = ShellActions.tilingEnabled();
        tilingState.text = ShellActions.tilingStateText();
    }

    // Ctrl+K takes the reader to the search field, as in the other providers.
    Shortcut {
        objectName: "search-shortcut"
        sequence: "Ctrl+K"
        onActivated: sidebar.searchField.forceActiveFocus()
    }

    // The compact window has no sidebar and, as in the prototype, no search: Ctrl+K has no
    // field to reach there.

    ColumnLayout {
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
                Layout.preferredWidth: Translation.measurePageColumnMaxWidth + 2 * window.pageInset + window.scrollGutter
                Layout.maximumWidth: Translation.measurePageColumnMaxWidth + 2 * window.pageInset + window.scrollGutter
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

                QQC2.Label {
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

                // A write that failed: the native error message, its text the write failure's line
                // (title, then detail) and the retry its action.
                Rectangle {
                    id: feedback
                    readonly property var metrics: rows.drawn ? JSON.parse(rows.drawn).notice : null
                    readonly property color tone: Kirigami.Theme.negativeTextColor
                    radius: metrics?.radius ?? 0
                    color: Qt.tint(Kirigami.Theme.backgroundColor, Qt.alpha(tone, metrics?.fill ?? 0))
                    border.width: metrics?.width ?? 0
                    border.color: Qt.alpha(tone, metrics?.outline ?? 0)
                    implicitHeight: content.implicitHeight + 2 * (metrics?.block ?? 0)
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                    objectName: "feedback"
                    readonly property string text: rows.feedback
                    Layout.leftMargin: window.pageInset
                    Layout.rightMargin: window.pageInset
                    visible: !window.panelOpen && text !== ""
                    Accessible.role: Accessible.AlertMessage
                    Accessible.name: text
                    RowLayout {
                        id: content
                        anchors.centerIn: parent
                        width: Math.max(0, parent.width - 2 * (feedback.metrics?.inlinePad ?? 0))
                        spacing: feedback.metrics?.gap ?? 0
                        Kirigami.Icon {
                            source: "dialog-error"
                            color: feedback.tone
                            isMask: true
                            Accessible.ignored: true
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            Repeater {
                                model: rows.feedbackLines ? JSON.parse(rows.feedbackLines) : []
                                QQC2.Label {
                                    required property var modelData
                                    required property int index
                                    objectName: "feedback-line-" + index
                                    color: modelData[2] ? Kirigami.Theme.textColor : Ui.mutedText
                                    readonly property string nodeId: modelData[0]
                                    text: modelData[1]
                                    font.weight: modelData[2] ? Font.DemiBold : Font.Normal
                                    wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                    Accessible.ignored: true
                                }
                            }
                            QQC2.Button {
                                objectName: "feedback-retry"
                                text: rows.feedbackAction
                                visible: text !== ""
                                onClicked: rows.retry()
                            }
                        }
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
                    role: window.panelOf(window.section)
                    Layout.leftMargin: window.pageInset
                    Layout.rightMargin: window.pageInset
                    panel: window.panel
                    panelOpen: window.panelOpen
                    inline: window.inlinePanelOf(window.section)
                    title: window.panelTitle(window.panelOf(window.section))
                    onPanelChosen: role => window.panel = role
                }

                // The rows scroll under the title and the description, which stay in place: a
                // rule above the box says so once the rows have moved.
                Kirigami.Separator {
                    objectName: "page-header-rule"
                    Layout.leftMargin: window.pageInset
                    Layout.rightMargin: window.pageInset
                    Layout.fillWidth: true
                    visible: window.panel === "" && pageBox.list.contentY > pageBox.list.originY + 1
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
                    Layout.leftMargin: window.treeDrawn ? 0 : window.pageInset
                    Layout.rightMargin: window.treeDrawn ? 0 : window.pageInset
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
