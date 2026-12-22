// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera
import org.kde.kirigami as Kirigami

// The one table of the Qt provider: each semantic name `tessera-ui` gives chrome
// (`toolkit/names.rs`: Spacing, ControlSize, Text, Color, Measure) becomes its native value
// here, in `Kirigami.Units` and `Kirigami.Theme`. No other QML file names `Kirigami.Units`, and
// no panel fixes a spacing, margin, size or radius of its own. A name below the `tessera-ui`
// enums is one the panels need that the toolkit has not named yet; it is named by its role.
QtObject {
    // Spacing
    // `.page { padding: 22px }`; the name does not go through `Ui.space`, which would loop back here.
    readonly property real spacingPage: 22
    // Compact pages have a separate block-start inset from their inline inset.
    readonly property real spacingCompactPageTop: 16
    // The gap between the groups of a page: `.group { margin-bottom: 22px }`.
    readonly property real spacingSection: 22
    readonly property real spacingRelated: 12
    readonly property real spacingTight: 6
    // The health card's own vertical padding (`.health-card` 10px 12px).
    readonly property real spacingHealthCardV: 10
    readonly property real spacingComfortable: Kirigami.Units.smallSpacing * 2
    readonly property real spacingGutter: Kirigami.Units.gridUnit
    readonly property real spacingNone: 0
    readonly property real spacingHairline: 2
    readonly property real spacingBand: 4
    // The gaps of the pages: under the head of a page, under a banner, between the groups,
    // under a heading, inside a row, under a title, the inset of a heading, the padding of a
    // row, the padding of a rule row and the second line of a row in the compact form.
    // `.page-head { margin-bottom: 18px }`.
    readonly property real spacingHead: 18
    // `.group>h3 { margin: 0 0 8px 2px }`: the space under a group's title.
    readonly property real spacingTitleBelow: 8
    readonly property real spacingBanner: 16
    readonly property real spacingGroup: 22
    readonly property real spacingHeading: Kirigami.Units.largeSpacing
    readonly property real spacingRow: 16
    readonly property real spacingRowCompact: 10
    readonly property real spacingHelp: Kirigami.Units.smallSpacing
    readonly property real spacingHeadingIndent: Kirigami.Units.smallSpacing
    readonly property real spacingRowPadH: Kirigami.Units.largeSpacing
    readonly property real spacingRowPadV: Kirigami.Units.largeSpacing
    readonly property real spacingRuleRowPadH: Kirigami.Units.largeSpacing
    readonly property real spacingCompactIndent: Kirigami.Units.gridUnit * 2.5
    readonly property real spacingControlPadV: 10
    readonly property real spacingControlPadH: 12
    // Pixels: the symbol gap, the inset of a pill and of a side panel, and the
    // distance a floating bar keeps from the edge it sticks to (`.toast`, `.bulk`).
    readonly property real spacingSymbol: 6
    readonly property real spacingPanelInset: 10
    readonly property real spacingTextInset: 9
    readonly property real spacingFloat: 14
    // The inset of a keycap's words (`.key`).
    readonly property real spacingKeyCapH: 7
    readonly property real spacingNavBand: 4
    // The sidebar rule, as DrawnValues::sidebar_separator draws it on KDE (the default
    // 10 above the line, 4 below, a line of 1). Not the list gap.
    readonly property real spacingSidebarSepAbove: 10
    readonly property real spacingSidebarSepBelow: 4
    readonly property real measureSidebarSep: 1
    // The line over the untitled last group stops this far from each end of its row
    // (`.nav-sep`); the rule over a caption spans the row.
    readonly property real spacingSidebarSepInset: 10
    // The panels spaced the rows of a group by `Spacing::Related` before this name; unmeasured
    // against a Kirigami list, which puts none, so QtLib sets it when it measures.
    readonly property real spacingListRowGap: spacingRelated
    // The options of a choice on one line (`.radios.inline`).
    readonly property real spacingInlineOption: Kirigami.Units.gridUnit
    // The lines of a wrapped `.radios.inline` choice (its row gap).
    readonly property real spacingInlineOptionLine: Kirigami.Units.smallSpacing
    // A sheet is padded and heads its body as a dialog does until QtLib measures it.
    readonly property real spacingSheet: spacingRelated
    readonly property real spacingSheetHead: spacingHeading
    readonly property real spacingStacked: Kirigami.Units.largeSpacing
    // Below the picture at the top of a page (Appearance), before the first group.
    readonly property real spacingBelowPagePicture: 14
    // Between the filter row of a page and what follows it (`.sc-filter { margin-bottom: 14px }`).
    readonly property real spacingFilterRow: 14
    // A caption follows its label flush; the options of a column of radios stand 8 px apart.
    readonly property real spacingCaption: 0
    readonly property real spacingOptionColumn: 8
    // The title line of a row to the description under it.
    readonly property real spacingRowDescription: 2
    // Between the key caps of a combination and the sign that joins them (`.keys`).
    readonly property real spacingKeycap: 4
    // Horizontal inset Kirigami.PromptDialog applies around its body on each side.
    readonly property real spacingPromptBodyInset: Kirigami.Units.largeSpacing

    // ControlSize: the dense size is the regular one tightened by one step.
    readonly property real controlRegular: Kirigami.Units.gridUnit * 2
    readonly property real controlCompact: Kirigami.Units.gridUnit * 1.5

    // Icon sizes
    readonly property real iconSmall: Kirigami.Units.iconSizes.small
    readonly property real iconRegular: Kirigami.Units.iconSizes.smallMedium
    readonly property real iconLarge: Kirigami.Units.iconSizes.medium

    // The item the text scale is measured in: the window sets its content item, so the Labels
    // below read the theme a Label of that window reads (read outside an item, the small font is
    // another one and its line is 4 px taller).
    property Item host: null
    // Text scale: the line height of each role, in px (`TranslationTable::text`), as a Label of
    // the role's font measures it.
    readonly property QQC2.Label bodyLine: QQC2.Label {
        parent: Translation.host
        visible: false
        // The size every row draws its text in.
        font.family: Kirigami.Theme.defaultFont.family
        font.pointSize: Translation.fontPointSizeBody
        text: "Ag"
    }
    readonly property QQC2.Label captionLine: QQC2.Label {
        parent: Translation.host
        visible: false
        font: Kirigami.Theme.smallFont
        text: "Ag"
    }
    readonly property QQC2.Label monoLine: QQC2.Label {
        parent: Translation.host
        visible: false
        font: Kirigami.Theme.fixedWidthFont
        text: "Ag"
    }
    // `h1` of the KDE page head: 1.35em, line-height 1.2.
    readonly property real textTitle: Math.ceil(fontPointSizeTitle * 4 / 3 * 1.2)
    readonly property real textBrand: Math.ceil(bodyLine.implicitHeight * 1.3)
    readonly property real fontPointSizeBrand: fontPointSizeBody * 1.3 // `Text::BRAND_EM`
    readonly property real textHeading: Math.ceil(bodyLine.implicitHeight * 1.25)
    readonly property real textBody: bodyLine.implicitHeight
    readonly property real textCaption: captionLine.implicitHeight
    readonly property real textMono: monoLine.implicitHeight
    readonly property real textHint: Math.ceil(bodyLine.implicitHeight * 0.833)
    readonly property real textNote: Math.ceil(bodyLine.implicitHeight * 0.93)
    readonly property real textStatus: Math.ceil(bodyLine.implicitHeight * 0.85)
    readonly property real textSubhead: Math.ceil(bodyLine.implicitHeight * 0.88)
    readonly property real textCardTitle: Math.ceil(bodyLine.implicitHeight * 1.15)
    readonly property real textSheetTitle: Math.ceil(bodyLine.implicitHeight * 1.2)
    readonly property real fontPointSizeBody: 10.125
    // The item name (13.5 px) and the group caption (11 px) of the sidebar, in points.
    readonly property real fontPointSizeNav: 10.125
    readonly property real fontPointSizeNavCaption: 8.25
    // The keycap of a combination (`.key`, 0.85em).
    // Page title (`h1`, 1.35em) and description (14 px), in points.
    readonly property real fontPointSizeTitle: fontPointSizeBody * 1.35
    readonly property real fontPointSizeDescription: 10.5
    readonly property real fontPointSizeCardTitle: fontPointSizeBody * 1.15 // `Text::CARD_TITLE_EM`
    readonly property real fontPointSizeCaption: fontPointSizeBody * 0.9 // `Text::CAPTION_EM`
    readonly property real fontPointSizeKey: fontPointSizeBody * 0.85
    // The mark of a regular expression (`.tag`, 0.78em) and the effect of a rule (`.fx`, 0.88em).
    readonly property real fontPointSizeHealthTitle: fontPointSizeBody * 0.9 // `.health-card strong`
    readonly property real fontPointSizeHealthStatus: fontPointSizeBody * 0.82 // `.health-card small`
    readonly property real fontPointSizeTag: fontPointSizeBody * 0.78
    readonly property real fontPointSizeEffect: fontPointSizeBody * 0.88

    // The height in pixels of a line of `pointSize` text (`Text::BODY_LINE`, 1.45).
    function textLineHeight(pointSize) {
        return Math.round(pointSize * 4 / 3 * 1.45);
    }

    // Colour (the theme's own roles)
    readonly property color colorWindowBackground: Kirigami.Theme.backgroundColor
    readonly property color colorText: Kirigami.Theme.textColor
    readonly property color colorSecondaryText: Qt.rgba(colorText.r, colorText.g, colorText.b, opacitySecondaryText)
    readonly property color colorOutline: Qt.tint(colorWindowBackground, Qt.rgba(colorText.r, colorText.g, colorText.b, opacityOutlineSoft))
    readonly property color colorSeparator: Kirigami.Theme.alternateBackgroundColor
    readonly property color colorAccent: Kirigami.Theme.highlightColor
    readonly property color colorDanger: Kirigami.Theme.negativeTextColor
    readonly property color colorOnAccent: Kirigami.Theme.highlightedTextColor
    readonly property color colorField: Kirigami.Theme.backgroundColor
    readonly property color colorCard: Kirigami.Theme.backgroundColor
    readonly property color colorSidebar: Kirigami.Theme.backgroundColor
    readonly property color colorInset: Kirigami.Theme.alternateBackgroundColor
    readonly property color colorOnSelection: Kirigami.Theme.highlightedTextColor
    readonly property color colorSurface: Kirigami.Theme.backgroundColor
    readonly property color colorOverlayAccent: Kirigami.Theme.highlightColor
    readonly property color colorToastFill: Qt.rgba(38 / 255, 38 / 255, 43 / 255, 1)
    readonly property color colorToastErrorFill: Qt.rgba(92 / 255, 31 / 255, 27 / 255, 1)
    readonly property color colorToastOsdFill: Qt.rgba(34 / 255, 34 / 255, 34 / 255, 1)
    readonly property color colorSelection: Kirigami.Theme.highlightColor
    readonly property color colorHover: Kirigami.Theme.hoverColor
    readonly property color colorFocus: Kirigami.Theme.focusColor
    readonly property color colorDisabledText: Qt.rgba(colorText.r, colorText.g, colorText.b, opacityDisabledText)
    readonly property color colorSuccess: Kirigami.Theme.positiveTextColor
    readonly property color colorWarning: Kirigami.Theme.neutralTextColor
    readonly property color colorOnDanger: Kirigami.Theme.highlightedTextColor
    readonly property color colorOverlay: Kirigami.Theme.textColor
    readonly property color colorOnOverlay: Kirigami.Theme.backgroundColor

    // Measure
    readonly property real measureHeaderGap: Kirigami.Units.largeSpacing
    // The core's least row height (`Measure::MinRowHeight`): a provider table repeats it.
    readonly property real measureMinRowHeight: 69
    // The core's height of a row that carries a description note. Read from the core, not copied.
    readonly property real measureDescribedRowHeight: StyleCatalog.describedRowHeight()
    // A row with no description is one line (`Measure::SingleRowHeight`).
    readonly property real measureSingleRowHeight: 50
    // Floor of a settings row, mirroring the core's `row_size`: a description selects the
    // core's described-row height, a row with none keeps the one-line floor, in a fold or out.
    function rowFloor(described, inFold) {
        if (described)
            return measureDescribedRowHeight
        return measureSingleRowHeight
    }
    // `.app-ic`: a 32 px square for the icon of an application.
    readonly property real measureAppTileSize: 32
    readonly property real measureIdentityCardMinHeight: 130
    readonly property real measureLicenseSummaryMinHeight: 113
    readonly property real measureSidebarWidth: Ui.measure("sidebarwidth")
    readonly property real measureFooterHeight: Kirigami.Units.gridUnit * 2
    readonly property real measureValueWidth: Kirigami.Units.gridUnit * 20
    readonly property real measureNumberBoxWidth: StyleCatalog.numberBoxWidth()
    readonly property real measureSwatchWidth: 50
    readonly property real measureEntryMinWidth: Kirigami.Units.gridUnit * 8
    readonly property real measureFilterFieldMinWidth: 180
    // The core owns this width; this library does not pick another.
    readonly property real measureSelectorWidth: 158
    readonly property real measureAgentCommandMinWidth: Kirigami.Units.gridUnit * 9
    readonly property real measureSliderWidth: 150
    // The knob and groove of the prototype's range input (16 px and 7 px).
    readonly property real measureSliderHandle: 16
    readonly property real measureSliderGroove: 7
    readonly property real measureNumericWidth: 76
    readonly property real measureSwitchWidth: 36
    readonly property real measureSwitchHeight: 18
    readonly property real measureSliderPreferredWidth: Kirigami.Units.gridUnit * 5
    readonly property real measurePopupMaxWidth: Kirigami.Units.gridUnit * 24
    // The prototype's compact page padding (14 px); the name only reaches `Ui.measure` for the core's nodes, which would loop back here.
    readonly property real measureCompactInset: 14
    readonly property real measureCardRadius: 5
    // Native Kirigami corner radius for form delegate backgrounds.
    readonly property real measureCornerRadius: Kirigami.Units.cornerRadius
    readonly property real measureCardBorder: 1
    readonly property real measureControlBorder: 1
    // The band a group reserves above its card for its own title: the line of the bold system
    // font the heading draws with, and the space under it.
    readonly property real measureGroupTitleBand: Math.ceil(headingFont.height) + spacingTitleBelow
    readonly property real measureCaptionWidthHold: Kirigami.Units.gridUnit
    readonly property real measureKnobWidthPriority: Kirigami.Units.gridUnit
    readonly property FontMetrics headingMetrics: FontMetrics {
        id: headingFont

        font.family: Kirigami.Theme.defaultFont.family
        font.pointSize: Kirigami.Theme.defaultFont.pointSize
        font.weight: Font.DemiBold
    }
    // Sidebar (KDE): an item 36 px from the next, a field 32 px high set 8 px in from the column.
    readonly property real measureNavRowHeight: 36
    readonly property real measureNavIconSize: Kirigami.Units.iconSizes.small
    readonly property real measureSearchHeight: 32
    readonly property real measureSearchRadius: 8
    readonly property real measureSidebarInset: 8
    readonly property real measureTitlebarHeight: Kirigami.Units.gridUnit * 2.5
    readonly property real measureSearchResultRows: 8
    readonly property real measureNavLabelChars: 30
    readonly property real measureSearchEntryChars: 12
    readonly property real measureSearchLabelChars: 22
    readonly property real measureSearchPlaceChars: 16
    // `.page-head p`: 62ch.
    // The widest the description under a page title runs before it wraps.
    readonly property real measureDescriptionMaxWidth: 510
    readonly property real measureDescriptionChars: 62
    readonly property real measureIntroChars: 62
    // `.copy>p`: 64ch.
    readonly property real measureRowDescriptionChars: 64
    readonly property real measureStateTextChars: 24
    readonly property real measurePageFadeMillis: 160
    readonly property real measureHudFadeStepMillis: 16
    // The row of a single-line control, and an average character of the body font: half the
    // grid unit (one line of that font), only to estimate how many characters fit.
    readonly property real measureRowHeight: Kirigami.Units.gridUnit * 2
    readonly property real measureCharPx: Kirigami.Units.gridUnit / 2
    // The sizes: the least height of a rule row, the least width of the text of a row, how hard
    // a label resists being squeezed, the priority of the rule that keeps that width, the
    // width of the slider of a narrow column and the least width of a card.
    readonly property real measureRuleRowMinHeight: Kirigami.Units.gridUnit * 2
    readonly property real measureMinTextWidth: Kirigami.Units.gridUnit * 4
    readonly property real measureRowTextCompressionResistance: Kirigami.Units.gridUnit
    readonly property real measureRowMinWidthPriority: Kirigami.Units.gridUnit
    readonly property real measureButtonCompressionResistance: Kirigami.Units.gridUnit
    readonly property real measureSliderNarrowWidth: Kirigami.Units.gridUnit * 6
    readonly property real measureRatioSliderWidth: Kirigami.Units.gridUnit * 8
    readonly property real measureCardMinWidth: Kirigami.Units.gridUnit * 10
    readonly property real measureGalleryCardMinWidth: 130
    // The width a form dialog opens with, the least height it takes
    // whatever its form shows, and the width of a wide sheet: Own pixels.
    readonly property real measureFormDialogWidth: 520
    readonly property real measureFormDialogMinHeight: 648
    readonly property real measureWideDialogWidth: 640
    readonly property real measureMonitorNameMinWidth: 64
    readonly property real measureMinTarget: 24
    readonly property real measurePageColumnMaxWidth: 704
    // The title line of a window in the spacing picture (`PreviewValues::title_bar`, logical
    // units from its top): the core names no `Measure` for it.
    readonly property real measurePreviewTitleLine: 8
    readonly property real measurePreviewTitleThickness: 0.5
    readonly property real measureHairline: 1
    // No cap: a paragraph of a card wraps at the width of its card; Kirigami gives no figure.
    readonly property real measureParagraphMaxWidth: Infinity
    readonly property real measureBannerBar: 4
    // The insertion line a drag draws between two rows.
    readonly property real measureDropLine: 2
    readonly property real measureIconSide: Kirigami.Units.iconSizes.small
    // The side of the tray mark: the smallest StatusNotifierItem pixmap a panel draws
    // (`tessera_ui::tray::ICON_SIZES`, published by `tessera-ui-platform-freedesktop`), not the icon
    // that stands beside a line of text.
    readonly property real measureStatusItemSide: Kirigami.Units.iconSizes.small
    readonly property real measureControlHeight: 32
    // The colour swatch of a colour row: the width the core names (`Measure::SwatchWidth`, 50 on
    // KDE) and the height of the prototype's colour input.
    readonly property real measureSwatchHeight: 27
    // The height of a button of a segmented filter (`.segc button`).
    readonly property real measureSegmentHeight: 28
    // Shares of a row and of a side, in percent: the labels of a form row, the title of a group
    // heading, the corner of the application mark, and how far the sidebar may grow.
    readonly property real measureSidebarMaxPercent: 140
    readonly property real measureFormLabelPercent: 40
    readonly property real measureHeadingTitleMaxPercent: 50
    readonly property real measureMarkRadiusPercent: 25
    readonly property real measureRadioTitleInset: 20
    readonly property real measureSidebarRowInset: 16
    readonly property real measureSidebarIconGap: 10
    // The side of the square mark of the application, in the identity card.
    readonly property real measureBrandMarkSize: 56
    readonly property real measureControlRadius: 5
    readonly property real measureFieldWidth: Kirigami.Units.gridUnit * 10
    readonly property real measureFieldMinWidth: Kirigami.Units.gridUnit * 4
    readonly property real measureFieldNarrowWidth: Kirigami.Units.gridUnit * 5
    readonly property real measureAreaCardMinWidth: 170
    readonly property real measureAreaGlyphSize: Kirigami.Units.gridUnit * 0.8
    readonly property real measureSearchWidth: Kirigami.Units.gridUnit * 14
    // The indent of the second line of a row in the compact form: the core names it
    // `Spacing::CompactIndent`, so the number lives there.
    readonly property real measureCompactIndent: spacingCompactIndent
    readonly property real measureNavigationWidth: 214
    readonly property real measureHeaderStateMaxWidth: Kirigami.Units.gridUnit * 14
    readonly property real measureNoticeMaxWidth: Kirigami.Units.gridUnit * 21
    readonly property real measureToastMaxWidth: Kirigami.Units.gridUnit * 30
    readonly property real measureOrdinalWidth: Kirigami.Units.gridUnit
    readonly property real measureThumbWidth: Kirigami.Units.gridUnit * 2.4
    readonly property real measureThumbHeight: Kirigami.Units.gridUnit * 1.5
    readonly property real measureWhereThumbHeight: Kirigami.Units.gridUnit * 1.6
    readonly property real measureAddCardWidth: Kirigami.Units.gridUnit * 9
    readonly property real measureAddCardImageHeight: Kirigami.Units.gridUnit * 5
    readonly property real measureNoMatchInset: 40
    readonly property real measureKeyHintRadius: 3
    readonly property real measureSearchPopupExtra: 140
    readonly property real measureOrigin: 0
    readonly property real measureSharpRadius: 0
    readonly property real measureNoMatchPadding: 56
    readonly property real opacityHint: 0.3
    readonly property real opacityOutline: 0.2
    readonly property real opacityOutlineSoft: 0.12
    readonly property real opacityOutlineMid: 0.18
    readonly property real opacityHover: 0.06
    readonly property real opacitySelection: 0.3
    // `--hover` of the KDE sidebar row: the accent at 15 %.
    readonly property real opacityNavHover: 0.15
    readonly property real opacitySecondaryText: 0.66
    readonly property real opacityDescription: 0.75
    // The title line of a window in the spacing picture (`TitleBarValues::line_opacity`).
    readonly property real opacityPreviewTitle: 0.45
    readonly property real opacityPillOutline: 0.25
    readonly property real opacityCardOutline: 0.18
    // The dimmed control: a disabled button of a row.
    readonly property real opacityDisabled: 0.45
    // Disabled text keeps this share of the text colour (`Color::DisabledText`, 50%).
    readonly property real opacityDisabledText: 0.5
    // The selected chip's fill: the accent at the core's `Tint::CHIP_ON_FILL` percent.
    readonly property real opacityChipOnFill: 0.25
    // The row that records a shortcut wears the accent over its card.
    readonly property real opacityRecordingTint: 0.09
    // The feedback of the stock form-delegate background: pressed, focused, hovered.
    readonly property real opacityFoldPressed: 0.2
    readonly property real opacityFoldFocus: 0.1
    readonly property real opacityFoldHover: 0.07
    // The dashed field that waits for a shortcut: its stroke and its dash and gap.
    readonly property real measureRecordStroke: 1.5
    readonly property var measureRecordDash: [3, 2]
    // The least height of a row that only says something, and of a text-entry row.
    // The least height of a fold's summary (`.fold > summary { min-height: 50px }`).
    readonly property real measureFoldMinHeight: 50
    readonly property real measureInfoRowMinHeight: 47.25
    readonly property real measureEntryRowMinHeight: 63.63
    // The insets the search band, the shortcut hint of the search field, the no-match line and
    // the rows of the search popup keep, and the bar of a status band.
    readonly property real measureBandBlockInset: 10
    readonly property real measureBandInlineInset: 12
    readonly property real measureKeyHintInlineInset: 5
    readonly property real measureKeyHintBlockInset: 1
    readonly property real measureNoMatchLineInset: 8
    readonly property real measureResultBlockInset: 7
    readonly property real measureResultInlineInset: 9
    readonly property real measureStatusBarWidth: 4
    readonly property real measureStatusBarRadius: 2
    // The map of monitors on the Areas page: a node's border, its gap to the next, its padding
    // and the gap between its two lines; the scope band's padding; the fills as fractions of
    // the hairline colour (node, band) or the brand colour (the active node); and the type
    // scales of the node's name and connector and of the band against the body size.
    readonly property real measureMonitorBorder: 1.5
    readonly property real measureMonitorGap: 10
    readonly property real measureMonitorNodePadV: 6
    readonly property real measureMonitorNodePadH: 10
    readonly property real measureMonitorNodeLineGap: 2
    readonly property real measureMonitorHeadPadV: 8
    readonly property real measureMonitorHeadPadH: 14
    readonly property real opacityMonitorNode: 0.22
    readonly property real opacityMonitorActive: 0.14
    readonly property real opacityMonitorHead: 0.14
    readonly property real scaleMonitorName: 0.88
    readonly property real scaleMonitorConnector: 0.78
    readonly property real scaleMonitorHead: 0.88
    readonly property real measureAreaBoardGap: 10

    // The tint behind a chip (a rule's key hint), which the colour roles above do not name.
    readonly property color chipBackground: Kirigami.Theme.alternateBackgroundColor
}
