// SPDX-License-Identifier: GPL-3.0-or-later
// The sections of the window, grouped as the other providers group them, under the search field
// (its answers float over the page in a popup; the sections stay in view while the reader types).
import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import app.tesseratiling.tessera

Rectangle {
    id: root

    implicitWidth: Translation.values.measureSidebarWidth
    Layout.preferredWidth: implicitWidth
    Layout.minimumWidth: implicitWidth
    Layout.maximumWidth: implicitWidth
    color: Ui.sidebarBackground

    // The accent colour of the theme: the open section's border is drawn with it.
    readonly property color accent: Kirigami.Theme.highlightColor

    // The section the page shows.
    property int current: 0

    // The reader chose `section`; `anchor` is empty for a plain section.
    signal opened(int section, string anchor)

    readonly property alias sections: sections

    // The search field at the top of the sidebar (the compact window has no sidebar and no
    // search, as in the prototype).
    readonly property alias searchField: field

    // Whether the field holds something to look for.
    readonly property bool searching: results.searchHasQuery

    Connections {
        target: Bus
        function onRendered() {
            sections.refreshNav();
            if (root.searching) {
                results.search(field.text);
            }
        }
    }

    // Lists the sections again (the window was rebuilt).
    function reload() {
        const current = list.currentIndex;
        sections.load();
        list.currentIndex = current;
        field.Accessible.name = Ui.tr("ui-nav-search-label");
    }

    // Closes the popup of answers (the window opened a page).
    function dismissSearch() {
        resultsPopup.close();
    }

    // Puts the keyboard on the row at `position`: the list is the focus stop, the row its current one.
    function focusRow(position) {
        list.forceActiveFocus();
        list.currentIndex = position;
    }

    // Return: the core says which answer opens.
    function openAnswer() {
        const row = results.answerToOpen(resultList.currentIndex);
        if (row < 0) {
            return;
        }
        resultList.currentIndex = row;
        resultList.currentItem.clicked();
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: Translation.values.spacingTight

    SectionsModel {
        id: sections
    }

    SectionsModel {
        id: results
    }

    Item {
        id: searchHome

        objectName: "search-home"
        Layout.fillWidth: true
        Layout.margins: Translation.values.measureSidebarInset
        implicitHeight: Translation.values.measureSearchHeight

        Item {
            id: searchBox

            objectName: "search-box"
            anchors.fill: parent
            implicitHeight: Translation.values.measureSearchHeight

                Kirigami.SearchField {
                    id: field

                    objectName: "search"
                    anchors.fill: parent
                    placeholderText: (Bus.revision, sections.searchPlaceholder())
                    // `accepted` is Enter (it opens an answer), not a pause in typing.
                    autoAccept: false
                    Accessible.name: Ui.tr("ui-nav-search-label")
                    Component.onCompleted: Accessible.name = Ui.tr("ui-nav-search-label")
                    // Box: the surface fill and a hairline, the accent border while it has focus.
                    background: Rectangle {
                        radius: Translation.measureSearchRadius
                        color: Ui.surfaceBackground
                        border.width: Translation.values.measureHairline
                        border.color: field.activeFocus ? root.accent : Ui.borderColor
                    }
                    font.pointSize: Translation.fontPointSizeBody
                    placeholderTextColor: Ui.mutedText
                    leftPadding: Translation.spacingComfortable + Translation.values.measureNavIconSize + Translation.values.spacingRelated
                    // The key cap sits inside the field: the text stops before it.
                    rightPadding: hint.width + 2 * Translation.spacingComfortable
                    // The theme's own magnifier goes with the background this field replaces, so the field draws its own.
                    Kirigami.Icon {
                        objectName: "search-icon"
                        anchors.left: parent.left
                        anchors.leftMargin: Translation.spacingComfortable
                        anchors.verticalCenter: parent.verticalCenter
                        source: Ui.symbol("search")
                        color: Ui.textColor
                        opacity: Ui.mutedText.a
                        isMask: true
                        implicitWidth: Translation.values.measureNavIconSize
                        implicitHeight: Translation.values.measureNavIconSize
                    }
                // The popup leaves focus here. Orca needs an explicit announcement.
                property string lastStatus: ""
                function chooseAnswer(index) {
                    if (index === resultList.currentIndex)
                        return;
                    resultList.currentIndex = index;
                    const answer = resultList.currentItem;
                    if (answer) {
                        lastStatus = "";
                        Accessible.announce(answer.Accessible.name + ". " + answer.Accessible.description, Accessible.Polite);
                    }
                }
                Connections {
                    target: Bus
                    // The core emptied the query: the field shows it, and the answers with it.
                    function onClearSearch() {
                        field.text = "";
                    }
                }
                onTextChanged: {
                    results.search(text);
                    if (results.searchHasQuery) {
                        resultList.currentIndex = -1;
                        resultsPopup.open();
                        const status = results.count > 0 ? countLabel.text : emptyLabel.text;
                        if (status !== lastStatus) {
                            lastStatus = status;
                            Accessible.announce(status, Accessible.Polite);
                        }
                    } else {
                        lastStatus = "";
                        resultsPopup.close();
                    }
                }
                // A press outside closed the popup: coming back to the field shows it again.
                onActiveFocusChanged: {
                    if (activeFocus && root.searching) {
                        resultsPopup.open();
                    }
                }
                onAccepted: root.openAnswer()
                // The core answers: a typed query is cleared (it says what the field then shows),
                // otherwise the Escape goes on and the window closes.
                Keys.onEscapePressed: {
                    if (results.escape())
                        text = results.searchText();
                    else
                        QQC2.ApplicationWindow.window.close();
                }
                // Tab leaves the field, and the answers with it.
                Keys.onTabPressed: event => leave(event)
                Keys.onBacktabPressed: event => leave(event)
                function leave(event) {
                    resultsPopup.close();
                    event.accepted = false;
                }
                Keys.onDownPressed: {
                    if (results.count > 0) {
                        chooseAnswer(Math.min(resultList.currentIndex + 1, results.count - 1));
                    }
                }
                Keys.onUpPressed: {
                    if (results.count > 0) {
                        chooseAnswer(Math.max(resultList.currentIndex - 1, 0));
                    }
                }

                // The shortcut key hint stays visible inside the search field.
                QQC2.Label {
                    textFormat: Text.PlainText
                    id: hint

                    objectName: "search-hint"
                    anchors.right: parent.right
                    anchors.rightMargin: Translation.spacingComfortable
                    anchors.verticalCenter: parent.verticalCenter
                    text: Ui.tr("ui-nav-search-shortcut")
                    color: StyleCatalog.keyHintInk(Ui.dark)
                    font.pointSize: Translation.fontPointSizeKey
                    leftPadding: Translation.measureKeyHintInlineInset
                    rightPadding: Translation.measureKeyHintInlineInset
                    topPadding: Translation.measureKeyHintBlockInset
                    bottomPadding: Translation.measureKeyHintBlockInset
                    Accessible.ignored: true
                    background: Rectangle {
                        radius: Translation.measureKeyHintRadius
                        Kirigami.Theme.colorSet: Kirigami.Theme.View
                        Kirigami.Theme.inherit: false
                        color: Kirigami.Theme.backgroundColor
                        border.width: Translation.values.measureCardBorder
                        border.color: Qt.alpha(Ui.textColor, Translation.opacityHint)
                    }
                }
            }
        }
    }

    // The answers, in a box that floats under the field: it moves neither the sidebar nor the
    // page. At most eight answers (the shared search stops there); none says so in one paragraph.
    QQC2.Popup {
        id: resultsPopup

        objectName: "search-popup"
        parent: field
        y: field.height + Translation.spacingBand
        // A little wider than the field; the compact window has no room to the right.
        width: Math.min(field.width + Translation.values.measureSearchPopupExtra, root.Window.width - field.mapToItem(null, Translation.measureOrigin, Translation.measureOrigin).x - Translation.values.spacingTight)
        padding: Translation.spacingBand
        focus: false
        closePolicy: QQC2.Popup.CloseOnEscape | QQC2.Popup.CloseOnPressOutsideParent

        contentItem: ColumnLayout {
            spacing: Translation.spacingNone

            // How many answers: said to a screen reader, never drawn. Zero height keeps it in the accessibility tree.
            QQC2.Label {
                textFormat: Text.PlainText
                id: countLabel
                objectName: "search-count"
                visible: results.count > 0
                Layout.fillWidth: true
                Layout.preferredHeight: 0
                Layout.maximumHeight: 0
                opacity: 0
                text: TextCatalog.searchCountText(results.count)
                Accessible.role: Accessible.StatusBar
                Accessible.name: text
            }

            QQC2.Label {
                textFormat: Text.PlainText
                id: emptyLabel
                objectName: "no-results"
                visible: results.count === 0
                Layout.fillWidth: true
                text: Ui.tr("ui-nav-search-no-results")
                wrapMode: Text.Wrap
                color: Ui.mutedText
                font: Kirigami.Theme.smallFont
                padding: Translation.measureNoMatchLineInset
                Accessible.role: Accessible.StatusBar
            }

            QQC2.Label {
                textFormat: Text.PlainText
                objectName: "no-results-hint"
                visible: results.count === 0
                Layout.fillWidth: true
                text: Ui.tr("ui-nav-search-no-results-hint")
                wrapMode: Text.Wrap
                color: Ui.mutedText
                font: Kirigami.Theme.smallFont
                padding: Translation.measureNoMatchLineInset
                Accessible.role: Accessible.StatusBar
            }

            ListView {
                id: resultList

                objectName: "search-results"
                visible: results.count > 0
                Layout.fillWidth: true
                Layout.preferredHeight: contentHeight
                spacing: Translation.spacingHairline
                interactive: false
                currentIndex: -1
                model: results
                Accessible.role: Accessible.List
                Accessible.name: sections.searchLabel()

                delegate: QQC2.ItemDelegate {
                    id: answer

                    required property var model
                    required property int index

                    objectName: "search-result-" + index
                    width: ListView.view.width
                    highlighted: ListView.isCurrentItem
                    topPadding: Translation.measureResultBlockInset
                    bottomPadding: Translation.measureResultBlockInset
                    leftPadding: Translation.measureResultInlineInset
                    rightPadding: Translation.measureResultInlineInset
                    text: model.title
                    Accessible.role: Accessible.ListItem
                    Accessible.name: model.title
                    // "In <section>": the row shows the section's bare name.
                    Accessible.description: model.description

                    contentItem: RowLayout {
                        spacing: Translation.values.spacingTight

                        QQC2.Label {
                            textFormat: Text.PlainText
                            objectName: "search-result-" + answer.index + "-title"
                            Layout.fillWidth: true
                            text: answer.model.title
                            elide: Text.ElideRight
                        }

                        QQC2.Label {
                            textFormat: Text.PlainText
                            objectName: "search-result-" + answer.index + "-section"
                            text: answer.model.subtitle
                            elide: Text.ElideRight
                            font: Kirigami.Theme.smallFont
                            color: answer.highlighted ? (Ui.freeAccent ? answer.palette.highlightedText : Kirigami.Theme.highlightedTextColor) : Ui.mutedText
                        }
                    }

                    onClicked: root.opened(answer.model.section, answer.model.anchor)
                }
            }
        }
    }

    ListView {
        id: list

        objectName: "sections"
        Layout.fillWidth: true
        Layout.fillHeight: true
        clip: true
        model: sections
        currentIndex: -1
        Accessible.role: Accessible.List
        Accessible.name: Ui.tr("ui-nav-sections-label")

        // One focus stop for the whole list: Tab enters it, the arrows move the current row and
        // Enter or Space opens it; the rows themselves are not stops.
        activeFocusOnTab: true
        keyNavigationEnabled: true
        Keys.onReturnPressed: openCurrent()
        Keys.onEnterPressed: openCurrent()
        Keys.onSpacePressed: openCurrent()

        // Whether the pointer, not the keyboard, last drove the list; any key clears it.
        property bool byMouse: false
        // Tab comes in at the open page.
        onActiveFocusChanged: {
            if (activeFocus)
                currentIndex = root.current;
            else
                byMouse = false;
        }
        Keys.onPressed: event => {
            byMouse = false;
            event.accepted = false;
        }

        // Makes `position` the row that Enter opens. `Qt.callLater` takes this function: a function
        // written in a row no longer finds the list when it is called later.
        function stopAt(position) {
            list.currentIndex = position;
        }

        // Opens the row the arrows stopped on.
        function openCurrent() {
            if (list.currentItem) {
                list.currentItem.clicked();
            }
        }

        // The first row of each titled group carries its caption and rule; the untitled last group
        // has a line instead, when a group comes before it.
        section.property: "group"

        delegate: QQC2.ItemDelegate {
            id: item

            required property var model
            required property int index

            objectName: "section-" + index
            activeFocusOnTab: false
            width: list.width

            // The caption of the group this row opens; the untitled last group has none.
            readonly property string group: item.ListView.section
            readonly property bool opensGroup: item.group !== "" && item.group !== item.ListView.previousSection
            readonly property bool opensUntitled: item.group === "" && item.ListView.previousSection !== ""
            readonly property real captionHeight: item.opensGroup ? caption.implicitHeight : (item.opensUntitled ? Translation.spacingSidebarSepAbove + Translation.measureSidebarSep + Translation.spacingSidebarSepBelow : 0)
            implicitHeight: Math.max(Translation.values.measureNavRowHeight + item.captionHeight, contentItem.implicitHeight + topPadding + bottomPadding)
            topPadding: item.captionHeight + item.verticalPadding
            // The control puts its background below this inset. A style sets the place and size
            // of the background, so it does not keep a `y` that the background sets.
            topInset: item.captionHeight
            highlighted: item.model.section === root.current
            icon.name: item.model.icon
            onPressed: list.byMouse = true

            text: item.model.title
            Accessible.role: Accessible.PageTab
            Accessible.selected: item.highlighted
            Accessible.name: item.model.choice
            // The core's words for the badge, which the pill does not speak.
                    Accessible.description: [item.model.subtitle, item.model.badgeLook !== "" ? JSON.parse(item.model.badgeLook).spoken : ""].filter(part => part !== "").join(", ")
            Accessible.onPressAction: item.clicked()
            // A screen reader puts the focus on the row itself: it goes to the list, with this row
            // as the one that Enter opens.
            onActiveFocusChanged: {
                if (activeFocus) {
                    // The list goes to the open page in this same change of the focus, and its view
                    // then focuses the row of that page too. That row must not take the place of the
                    // row that the reader chose, so only another row comes after the list.
                    if (item.index === root.current)
                        list.currentIndex = item.index;
                    else
                        Qt.callLater(list.stopAt, item.index);
                    // The list is a focus scope: without this the row would keep the focus in it.
                    item.focus = false;
                }
            }

            // The row that Enter opens, while the keyboard is in the list.
            readonly property bool place: list.activeFocus && !list.byMouse && ListView.isCurrentItem

            // `.nav-item[aria-current=page]` on KDE: the accent at the selection opacity with a
            // 1 px accent outline, square corners; hover is the accent at the hover opacity.
            background: Rectangle {
                objectName: "section-" + item.index + "-row"
                color: Qt.alpha(Kirigami.Theme.highlightColor, item.highlighted ? Translation.opacitySelection : (item.hovered ? Translation.opacityNavHover : 0))
                border.width: item.place ? Translation.spacingHairline : item.highlighted ? Translation.values.measureHairline : 0
                border.color: Kirigami.Theme.highlightColor
            }

            // The caption follows the catalog's case and carries the KDE rule above it.
            QQC2.Label {
                textFormat: Text.PlainText
                id: caption

                objectName: item.opensGroup ? "group-header-" + item.group : ""
                visible: item.opensGroup
                y: 0
                width: item.width
                height: item.opensGroup ? implicitHeight : 0
                text: item.group
                font.pointSize: Translation.fontPointSizeNavCaption
                font.weight: Font.DemiBold
                // The theme's disabled ink is too faint for a caption on the light sidebar.
                color: Ui.mutedText
                leftPadding: Translation.values.spacingRelated
                topPadding: Translation.values.spacingRelated
                bottomPadding: Translation.values.spacingNavBand
                // The caption names its group for a screen reader.
                Accessible.role: Accessible.Heading
                Accessible.name: item.group
                Accessible.ignored: !item.opensGroup
            }

            // A group caption or the untitled last group gets a decorative, inaccessible line.
            Kirigami.Separator {
                id: rule

                objectName: item.opensGroup ? "group-rule-" + item.index : (item.opensUntitled ? "group-separator" : "")
                visible: item.opensGroup || item.opensUntitled
                y: Translation.spacingSidebarSepAbove
                height: Translation.measureSidebarSep
                x: item.opensUntitled ? Translation.spacingSidebarSepInset : 0
                width: item.width - 2 * x
                activeFocusOnTab: false
                Accessible.ignored: true
            }
            contentItem: RowLayout {
                objectName: "section-" + item.index + "-content"
                spacing: Translation.values.spacingTight

                Kirigami.Icon {
                    objectName: "section-" + item.index + "-icon"
                    visible: item.model.icon !== ""
                    source: item.model.icon
                    // The theme's ink goes dark on the sidebar in the dark scheme: the icon is a
                    // mask painted by the window's own text colour, as the title beside it is.
                    color: Ui.textColor
                    opacity: Ui.mutedText.a
                    isMask: true
                    implicitWidth: Translation.values.measureNavIconSize
                    implicitHeight: Translation.values.measureNavIconSize
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: Translation.spacingNone

                    QQC2.Label {
                        textFormat: Text.PlainText
                        objectName: "section-" + item.index + "-title"
                        Layout.fillWidth: true
                        text: item.model.title
                        // A long title (the German tabs) wraps: the sidebar keeps its resolved
                        // column, and the row grows with the line instead of cutting the words.
                        wrapMode: Text.Wrap
                        font.pointSize: Translation.fontPointSizeNav
                        font.bold: item.highlighted
                        color: Ui.textColor
                    }

                    QQC2.Label {
                        textFormat: Text.PlainText
                        Layout.fillWidth: true
                        visible: item.model.subtitle !== "" && item.model.anchor !== ""
                        text: item.model.subtitle
                        elide: Text.ElideRight
                        font: Kirigami.Theme.smallFont
                        color: Ui.mutedText
                    }
                }

                // The badge the core declares for the row (shortcut collisions): a filled pill
                // at the row's end, its shape, text and level colour the core's (`.nav-badge`).
                QQC2.Label {
                    textFormat: Text.PlainText
                    id: badge

                    readonly property var look: item.model.badgeLook !== "" ? JSON.parse(item.model.badgeLook) : null
                    readonly property color ink: !look ? Ui.accentColor
                        : look.inkLight ? (Ui.dark ? look.inkDark : look.inkLight)
                        : look.ink === "danger" ? Translation.colorDanger
                        : look.ink === "success" ? Translation.colorSuccess
                        : Translation.colorAccent

                    objectName: "section-" + item.index + "-badge"
                    visible: item.model.badge !== "" && look !== null
                        Accessible.ignored: true
                    text: item.model.badge
                    Layout.alignment: Qt.AlignVCenter | Qt.AlignRight
                    topPadding: look ? look.paddingBlock : 0
                    bottomPadding: look ? look.paddingBlock : 0
                    leftPadding: look ? look.paddingInline : 0
                    rightPadding: look ? look.paddingInline : 0
                    font.pointSize: Kirigami.Theme.defaultFont.pointSize * (look ? look.textPercent : 100) / 100
                    font.weight: look ? look.weight : Font.Normal
                    color: ink
                    background: Rectangle {
                        objectName: "section-" + item.index + "-badge-fill"
                        // Qt caps the radius at half the height: the core's 99 draws a full pill.
                        radius: badge.look ? badge.look.radius : 0
                        color: badge.look ? (Ui.dark ? badge.look.fillDark : badge.look.fillLight) : "transparent"
                        border.width: badge.look ? badge.look.borderWidth : 0
                        border.color: badge.ink

                        // On the selected row, outside the pill, in the colour of the row's text.
                        Rectangle {
                            objectName: "section-" + item.index + "-badge-outline"
                            readonly property int outline: badge.look ? badge.look.outlineWidth : 0
                            visible: item.highlighted && outline > 0
                            anchors.fill: parent
                            anchors.margins: -outline
                            radius: parent.radius + outline
                            color: "transparent"
                            border.width: outline
                            // The role is the core's (`badge_outline_ink`); QML only resolves it.
                            border.color: !badge.look ? "transparent"
                                : badge.look.outlineInk === "onselection" || badge.look.outlineInk === "onaccent" ? Kirigami.Theme.highlightedTextColor
                                : badge.look.outlineInk === "secondarytext" ? Ui.mutedText
                                : Ui.textColor
                        }
                    }
                }
            }

            onClicked: root.opened(item.model.section, item.model.anchor)
        }
    }
    }
}
