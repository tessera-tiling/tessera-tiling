// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick
import app.tesseratiling.tessera

// What every panel of the preferences window shares: the catalog text, the translation of the
// names `tessera-ui` gave a gap and the compact form of the window.
QtObject {
    // The window a panel handed over: every panel sets it to the window it is in, so the panels
    // of one window hold the same one.
    property var host: null
    // Whether that window draws its compact form. Null and a window without it are wide.
    readonly property bool compact: !!(host && host.compact)
    // Whether that window draws its dark palette.
    readonly property bool dark: !!(host && host.dark)

    // KDE palette: every colour below is the live Plasma theme's own role, read through
    // `Translation` — no pinned light/dark literal anywhere. The two names only say which
    // role a surface follows, so both resolve to the same theme value.
    readonly property color surfaceDark: Translation.colorCard
    readonly property color surfaceLight: Translation.colorCard
    readonly property color textDark: Translation.colorText
    // Text on a window of the live theme.
    readonly property color windowTextDark: Translation.colorText
    readonly property color mutedDark: Translation.colorSecondaryText
    readonly property color controlHoverDark: Translation.colorHover
    readonly property color controlHoverLight: Translation.colorHover
    readonly property color controlPressedDark: Translation.colorFocus
    readonly property color controlPressedLight: Translation.colorFocus
    readonly property color windowBackgroundDark: Translation.colorWindowBackground
    readonly property color windowBackgroundLight: Translation.colorWindowBackground
    readonly property color windowBackground: Translation.colorWindowBackground
    readonly property color buttonBackgroundDark: Translation.colorWindowBackground
    readonly property color sidebarBackground: Translation.colorSidebar
    readonly property color surfaceBackground: Translation.colorCard
    readonly property color groupHeadingColor: Translation.colorText
    readonly property color textColor: Translation.colorText
    readonly property color accentColor: Translation.colorAccent
    // A hairline outline: the theme's own tint, on either scheme.
    function outline(onDark, alpha) {
        return Translation.colorOutline;
    }
    // A button face while hovered / pressed: the theme's own hover and focus roles.
    readonly property color controlHoverBackground: Translation.colorHover
    readonly property color controlPressedBackground: Translation.colorFocus
    readonly property color mutedText: Translation.colorSecondaryText
    // The selected and hovered fills: the live highlight at the prototype alphas, never a hex.
    readonly property color selectionColor: Qt.alpha(accentColor, Translation.opacitySelection)
    readonly property color hoverColor: Qt.alpha(accentColor, Translation.opacityNavHover)
    // A hairline border: the theme's outline role.
    readonly property color borderColor: outline(dark, Translation.opacityOutline)
    // Measures.
    readonly property real scaleBarHeight: 16
    readonly property real groupTitleLine: 19.56
    // A list row pads its content by the core's block padding above and below
    // (`DesignValues::LIST_ROW_PAD_BLOCK`), a form row too.
    readonly property real formRowPadding: 10
    // ...and by its inline padding left and right (`DesignValues::LIST_ROW_PAD_INLINE`).
    readonly property real formRowPaddingInline: 12

    // The catalog text of `id`; reads `Bus.revision` so a language switch re-evaluates it.
    function tr(id) {
        Bus.revision;
        return TextCatalog.tr(id);
    }

    // The native value of a spacing name `tessera-ui` gave a node (`Spacing`).
    function space(name) {
        if (!name)
            return Translation.spacingNone;
        switch (name) {
        case "page": return Translation.spacingPage;
        case "section": return Translation.spacingSection;
        case "related": return Translation.spacingRelated;
        case "tight": return Translation.spacingTight;
        case "head": return Translation.spacingHead;
        case "banner": return Translation.spacingBanner;
        case "belowpagepicture": return Translation.spacingBelowPagePicture;
        case "group": return Translation.spacingGroup;
        case "heading": return Translation.spacingHeading;
        case "row": return Translation.spacingRow;
        case "rowcompact": return Translation.spacingRowCompact;
        case "help": return Translation.spacingHelp;
        case "headingindent": return Translation.spacingHeadingIndent;
        case "rowpadh": return Translation.spacingRowPadH;
        case "rowpadv": return Translation.spacingRowPadV;
        case "rulerowpadh": return Translation.spacingRuleRowPadH;
        case "compactindent": return Translation.spacingCompactIndent;
        case "controlpadv": return Translation.spacingControlPadV;
        case "controlpadh": return Translation.spacingControlPadH;
        case "symbol": return Translation.spacingSymbol;
        case "panelinset": return Translation.spacingPanelInset;
        case "textinset": return Translation.spacingTextInset;
        case "float": return Translation.spacingFloat;
        case "navband": return Translation.spacingNavBand;
        case "listrowgap": return Translation.spacingListRowGap;
        case "inlineoption": return Translation.spacingInlineOption;
        case "inlineoptionline": return Translation.spacingInlineOptionLine;
        case "filterrow": return Translation.spacingFilterRow;
        case "caption": return Translation.spacingCaption;
        case "optioncolumn": return Translation.spacingOptionColumn;
        case "rowdescription": return Translation.spacingRowDescription;
        case "sheet": return Translation.spacingSheet;
        case "sheethead": return Translation.spacingSheetHead;
        default:
            console.error("Ui.space: the core names a spacing the table has no value for: " + name);
            return Translation.spacingNone;
        }
    }

    // The space the child `node` of a container whose gap is `gap` takes beyond that gap: the
    // lead the node names replaces the gap before it, so the child's margin is the difference.
    // Zero for a child that names no lead.
    function lead(node, gap) {
        return node && node.lead ? space(node.lead) - space(gap) : 0;
    }

    // The native value of a measure name `tessera-ui` gave a node (`Measure`): the width of a
    // card, of a field or of a dialog the node names. Zero when the node names no measure the
    // table holds: the node takes its content's extent.
    function measure(name) {
        if (!name)
            return 0;
        switch (name) {
        case "headergap": return Translation.measureHeaderGap;
        case "minrowheight": return Translation.measureMinRowHeight;
        case "describedrowheight": return Translation.measureDescribedRowHeight;
        case "singlerowheight": return Translation.measureSingleRowHeight;
        case "apptilesize": return Translation.measureAppTileSize;
        case "rulerowminheight": return Translation.measureRuleRowMinHeight;
        case "mintextwidth": return Translation.measureMinTextWidth;
        case "rowtextcompressionresistance": return Translation.measureRowTextCompressionResistance;
        case "rowminwidthpriority": return Translation.measureRowMinWidthPriority;
        case "buttoncompressionresistance": return Translation.measureButtonCompressionResistance;
        case "sidebarwidth": return Translation.measureSidebarWidth;
        case "footerheight": return Translation.measureFooterHeight;
        case "valuewidth": return Translation.measureValueWidth;
        case "numberboxwidth": return Translation.measureNumberBoxWidth;
        case "swatchwidth": return Translation.measureSwatchWidth;
        case "entryminwidth": return Translation.measureEntryMinWidth;
        case "filterfieldminwidth": return Translation.measureFilterFieldMinWidth;
        case "selectorwidth": return Translation.measureSelectorWidth;
        case "agentcommandminwidth": return Translation.measureAgentCommandMinWidth;
        case "sliderwidth": return Translation.measureSliderWidth;
        case "sliderpreferredwidth": return Translation.measureSliderPreferredWidth;
        case "slidernarrowwidth": return Translation.measureSliderNarrowWidth;
        case "popupmaxwidth": return Translation.measurePopupMaxWidth;
        case "formdialogwidth": return Translation.measureFormDialogWidth;
        case "formdialogminheight": return Translation.measureFormDialogMinHeight;
        case "widedialogwidth": return Translation.measureWideDialogWidth;
        case "compactinset": return Translation.measureCompactInset;
        case "cardradius": return Translation.measureCardRadius;
        case "cardborder": return Translation.measureCardBorder;
        case "cardminwidth": return Translation.measureCardMinWidth;
        case "gallerycardminwidth": return Translation.measureGalleryCardMinWidth;
        case "navrowheight": return Translation.measureNavRowHeight;
        case "naviconsize": return Translation.measureNavIconSize;
        case "brandmarksize": return Translation.measureBrandMarkSize;
        case "searchheight": return Translation.measureSearchHeight;
        case "searchpopupextra": return Translation.measureSearchPopupExtra;
        case "titlebarheight": return Translation.measureTitlebarHeight;
        case "searchresultrows": return Translation.measureSearchResultRows;
        case "navlabelchars": return Translation.measureNavLabelChars;
        case "searchentrychars": return Translation.measureSearchEntryChars;
        case "searchlabelchars": return Translation.measureSearchLabelChars;
        case "searchplacechars": return Translation.measureSearchPlaceChars;
        case "descriptionchars": return Translation.measureDescriptionChars;
        case "rowdescriptionchars": return Translation.measureRowDescriptionChars;
        case "statetextchars": return Translation.measureStateTextChars;
        case "pagefademillis": return Translation.measurePageFadeMillis;
        case "hudfadestepmillis": return Translation.measureHudFadeStepMillis;
        case "rowheight": return Translation.measureRowHeight;
        case "charpx": return Translation.measureCharPx;
        case "areacardminwidth": return Translation.measureAreaCardMinWidth;
        case "monitornameminwidth": return Translation.measureMonitorNameMinWidth;
        case "mintarget": return Translation.measureMinTarget;
        case "pagecolumnmaxwidth": return Translation.measurePageColumnMaxWidth;
        case "hairline": return Translation.measureHairline;
        case "paragraphmaxwidth": return Translation.measureParagraphMaxWidth;
        case "bannerbar": return Translation.measureBannerBar;
        case "dropline": return Translation.measureDropLine;
        case "iconside": return Translation.measureIconSide;
        case "statusitemside": return Translation.measureStatusItemSide;
        case "toastmaxwidth": return Translation.measureToastMaxWidth;
        case "controlheight": return Translation.measureControlHeight;
        case "sidebarmaxpercent": return Translation.measureSidebarMaxPercent;
        case "formlabelpercent": return Translation.measureFormLabelPercent;
        case "headingtitlemaxpercent": return Translation.measureHeadingTitleMaxPercent;
        case "markradiuspercent": return Translation.measureMarkRadiusPercent;
        case "radiotitleinset": return Translation.measureRadioTitleInset;
        case "sidebarrowinset": return Translation.measureSidebarRowInset;
        case "sidebarinset": return Translation.measureSidebarInset;
        case "sidebaricongap": return Translation.measureSidebarIconGap;
        case "grouptitleband": return Translation.measureGroupTitleBand;
        default:
            console.error("Ui.measure: the core names a measure the table has no value for: " + name);
            return 0;
        }
    }

    // The glyph of a symbol the core names beside a node's text (`Symbol`), as the look draws
    // it; empty for a symbol the look has no glyph for.
    function symbol(name) {
        switch (name) {
        case "brandmark":
        case "ownapplication":
            return "app.tesseratiling.Tessera";
        // The state of a listener or a permission, `⊘` and `✓`.
        case "statusdenied": return "action-unavailable-symbolic";
        case "statusgranted": return "object-select-symbolic";
        case "copy": return "edit-copy-symbolic";
        // The rule controls: the bridge names a `Symbol` by its lowercased variant name.
        case "target": return "find-location-symbolic";
        case "grip": return "handle-sort-symbolic";
        // The handle where the icon theme has no Breeze `handle-sort` (Adwaita, Yaru).
        case "gripfallback": return "list-drag-handle-symbolic";
        case "remove": return "edit-delete-symbolic";
        case "edit": return "document-edit-symbolic";
        case "moveearlier": return "go-up-symbolic";
        case "movelater": return "go-down-symbolic";
        // The chevron of a fold, as it points while the fold is closed.
        case "disclosure": return "go-down-symbolic";
        case "search": return "edit-find-symbolic";
        case "clear": return "edit-clear-symbolic";
        // The kinds of `AppGlyph` (the bridge names one `application(<kind>)`): the line glyphs of
        // `assets/icons`, which every look shares.
        case "application(browser)": return "tessera-app-browser-symbolic";
        case "application(terminal)": return "tessera-app-terminal-symbolic";
        case "application(editor)": return "tessera-app-editor-symbolic";
        case "application(calculator)": return "tessera-app-calculator-symbolic";
        case "application(folder)": return "tessera-app-folder-symbolic";
        case "application(music)": return "tessera-app-music-symbolic";
        case "application(window)": return "tessera-app-window-symbolic";
        // The `</>` of a regular expression is the editor's line glyph.
        case "regex": return "tessera-app-editor-symbolic";
        // A failed listener, `McpListenerState::Failed`: Breeze's warning glyph.
        case "warning": return "dialog-warning-symbolic";
        // A state the session has not read yet (`StatusUnknown`): Breeze information glyph.
        case "statusunknown": return "dialog-information-symbolic";
        // A sidebar section (`Symbol::Section`): the same symbolic name the Qt sidebar paints
        // (`SectionId::icon_name`), from the bundled `assets/icons` set; a contributed section
        // arrives as `icon:<name>`, an icon its extension registered.
        case "section(application)": return "app.tesseratiling.Tessera-application-symbolic";
        case "section(session)": return "app.tesseratiling.Tessera-areas-symbolic";
        case "section(layouts)": return "app.tesseratiling.Tessera-layouts-symbolic";
        case "section(rules)": return "app.tesseratiling.Tessera-rules-symbolic";
        case "section(spacing)": return "app.tesseratiling.Tessera-spacing-symbolic";
        case "section(shortcuts)": return "app.tesseratiling.Tessera-shortcuts-symbolic";
        case "section(mouse)": return "app.tesseratiling.Tessera-mouse-symbolic";
        case "section(about)": return "app.tesseratiling.Tessera-about-symbolic";
        default: return name.startsWith("icon:") ? name.slice(5) : "";
        }
    }

    // The child of `node` the tree calls `name`, `null` when it has none.
    function part(node, name) {
        return node ? (node.children.find(child => child.name === name) ?? null) : null;
    }

    // Every child of `node` the tree calls `name`, in tree order.
    function parts(node, name) {
        return node ? node.children.filter(child => child.name === name) : [];
    }

    // The text of `node`, empty for none.
    function text(node) {
        return node && node.text ? node.text : "";
    }

    // What a reader hears after the name of `node`, empty for none.
    function spoken(node) {
        return node && node.description ? node.description : "";
    }

    // The weight of the text of `node`, as the core declares it (a CSS number, which `font.weight` takes).
    function weight(node) {
        return node && node.weight ? node.weight : Font.Normal;
    }

    // The level a heading draws at on the scale of the QML headings (`Kirigami.Heading`): the
    // level the tree declares one up (the title of a group, `HeadingLevel::Two`, draws at 3; a
    // heading inside a group, `Three`, at 4), and a surface's own title, which declares no
    // level and is the one a reader hears first, at 2.
    function heading(node) {
        return node && node.headingLevel ? node.headingLevel + 1 : 2;
    }

    // The Qt alignment of the `align` the core declares for `node`, as a layout child takes it.
    // `vertical` names the axis the alignment runs along: the vertical one for the children of
    // a horizontal node (the cross axis), the horizontal one otherwise. Zero (the layout's own
    // choice) for stretch, which the layout does by filling.
    function alignment(node, vertical) {
        const flags = vertical
            ? { "start": Qt.AlignTop, "center": Qt.AlignVCenter, "end": Qt.AlignBottom }
            : { "start": Qt.AlignLeading, "center": Qt.AlignHCenter, "end": Qt.AlignTrailing };
        return node ? (flags[node.align] ?? 0) : 0;
    }
}
