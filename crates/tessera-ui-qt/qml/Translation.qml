// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera
import org.kde.kirigami as Kirigami

// Keep the live inputs separate from the resolved table so the text probes cannot
// depend on their own line heights.
QtObject {
    // Whether the desktop asks for less motion: Kirigami's long duration is then 0 or 1 ms.
    readonly property bool lessMotion: Kirigami.Units.longDuration <= 1

    readonly property var units: ({
        grid: Kirigami.Units.gridUnit,
        small: Kirigami.Units.smallSpacing,
        large: Kirigami.Units.largeSpacing,
        icon: Kirigami.Units.iconSizes.small,
        body: bodyLine.implicitHeight,
        caption: captionLine.implicitHeight,
        mono: monoLine.implicitHeight
    })
    readonly property var values: JSON.parse(StyleCatalog.styleValues(JSON.stringify(units)))
    readonly property var byName: {
        const result = {};
        for (const key of Object.keys(values))
            result[key.toLowerCase()] = values[key];
        return result;
    }
    // Compact pages have a separate block-start inset from their inline inset.
    readonly property real spacingCompactPageTop: values.spacingCompactPageTop
    // The health card's own vertical padding (`.health-card` 10px 12px).
    readonly property real spacingHealthCardV: values.spacingHealthCardV
    readonly property real spacingComfortable: values.spacingComfortable
    readonly property real spacingGutter: values.spacingGutter
    readonly property real spacingNone: values.spacingNone
    readonly property real spacingHairline: values.spacingHairline
    readonly property real spacingBand: values.spacingBand
    // `.group>h3 { margin: 0 0 8px 2px }`: the space under a group's title.
    readonly property real spacingTitleBelow: values.spacingTitleBelow
    // The inset of a keycap's words (`.key`).
    readonly property real spacingKeyCapH: values.spacingKeyCapH
    // The sidebar rule, as DrawnValues::sidebar_separator draws it on KDE (the default
    // 10 above the line, 4 below, a line of 1). Not the list gap.
    readonly property real spacingSidebarSepAbove: values.spacingSidebarSepAbove
    readonly property real spacingSidebarSepBelow: values.spacingSidebarSepBelow
    readonly property real measureSidebarSep: values.measureSidebarSep
    // The line over the untitled last group stops this far from each end of its row
    // (`.nav-sep`); the rule over a caption spans the row.
    readonly property real spacingSidebarSepInset: 10
    // Horizontal inset Kirigami.PromptDialog applies around its body on each side.
    readonly property real spacingPromptBodyInset: values.spacingPromptBodyInset


    // Icon sizes
    readonly property real iconSmall: Kirigami.Units.iconSizes.small
    readonly property real iconRegular: Kirigami.Units.iconSizes.smallMedium
    readonly property real iconLarge: Kirigami.Units.iconSizes.medium

    // Kirigami names the fixed-width font of the desktop from 6.14 on.
    readonly property font fontFixedWidth: Kirigami.Theme.fixedWidthFont ?? Qt.font({ family: "monospace", pointSize: Kirigami.Theme.defaultFont.pointSize })

    // The item the text scale is measured in: the window sets its content item, so the Labels
    // below read the theme a Label of that window reads (read outside an item, the small font is
    // another one and its line is 4 px taller).
    property Item host: null
    // Text scale: the line height of each role, in px (`TranslationTable::text`), as a Label of
    // the role's font measures it.
    readonly property QQC2.Label bodyLine: QQC2.Label {
        textFormat: Text.PlainText
        parent: Translation.host
        visible: false
        // The size every row draws its text in.
        font.family: Kirigami.Theme.defaultFont.family
        font.pointSize: Translation.fontPointSizeBody
        text: "Ag"
    }
    readonly property QQC2.Label captionLine: QQC2.Label {
        textFormat: Text.PlainText
        parent: Translation.host
        visible: false
        font: Kirigami.Theme.smallFont
        text: "Ag"
    }
    readonly property QQC2.Label monoLine: QQC2.Label {
        textFormat: Text.PlainText
        parent: Translation.host
        visible: false
        font: fontFixedWidth
        text: "Ag"
    }
    readonly property real fontPointSizeBrand: fontPointSizeBody * 1.3 // `Text::BRAND_EM`
    readonly property real fontPointSizeBody: StyleCatalog.bodyPoints()
    // The item name (13.5 px) and the group caption (11 px) of the sidebar, in points.
    readonly property real fontPointSizeNav: fontPointSizeBody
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

    // Floor of a settings row, mirroring the core's `row_size`: a description selects the
    // core's described-row height, a row with none keeps the one-line floor, in a fold or out.
    function rowFloor(described, inFold) {
        if (described)
            return values.measureDescribedRowHeight
        return values.measureSingleRowHeight
    }
    // The knob and groove of the prototype's range input (16 px and 7 px).
    readonly property real measureSliderHandle: values.measureSliderHandle
    readonly property real measureSliderGroove: values.measureSliderGroove
    readonly property real measureNumericWidth: values.measureNumericWidth
    readonly property real measureSwitchWidth: values.measureSwitchWidth
    readonly property real measureSwitchHeight: values.measureSwitchHeight
    // Native Kirigami corner radius for form delegate backgrounds.
    readonly property real measureCornerRadius: Kirigami.Units.cornerRadius
    readonly property real measureControlBorder: values.measureControlBorder
    readonly property real measureCaptionWidthHold: values.measureCaptionWidthHold
    readonly property real measureKnobWidthPriority: values.measureKnobWidthPriority
    readonly property real measureSearchRadius: values.measureSearchRadius
    // `.page-head p`: 62ch.
    // The widest the description under a page title runs before it wraps.
    readonly property real measureDescriptionMaxWidth: values.measureDescriptionMaxWidth
    readonly property real measureRowMinWidthPriority: values.measureRowMinWidthPriority
    readonly property real measureRatioSliderWidth: values.measureRatioSliderWidth
    // The title line of a window in the spacing picture (`PreviewValues::title_bar`, logical
    // units from its top): the core names no `Measure` for it.
    readonly property real measurePreviewTitleLine: values.measurePreviewTitleLine
    readonly property real measurePreviewTitleThickness: values.measurePreviewTitleThickness
    // The colour swatch of a colour row: the width the core names (`Measure::SwatchWidth`, 50 on
    // KDE) and the height of the prototype's colour input.
    readonly property real measureSwatchHeight: values.measureSwatchHeight
    // The height of a button of a segmented filter (`.segc button`).
    readonly property real measureSegmentHeight: values.measureSegmentHeight
    readonly property real measureControlRadius: values.measureControlRadius
    readonly property real measureFieldWidth: values.measureFieldWidth
    readonly property real measureFieldMinWidth: values.measureFieldMinWidth
    readonly property real measureFieldNarrowWidth: values.measureFieldNarrowWidth
    readonly property real measureAreaGlyphSize: values.measureAreaGlyphSize
    readonly property real measureSearchWidth: values.measureSearchWidth
    // The indent of the second line of a row in the compact form: the core names it
    // `Spacing::CompactIndent`, so the number lives there.
    readonly property real measureCompactIndent: values.measureCompactIndent
    readonly property real measureNavigationWidth: values.measureNavigationWidth
    readonly property real measureHeaderStateMaxWidth: values.measureHeaderStateMaxWidth
    readonly property real measureNoticeMaxWidth: values.measureNoticeMaxWidth
    readonly property real measureOrdinalWidth: values.measureOrdinalWidth
    readonly property real measureThumbWidth: values.measureThumbWidth
    readonly property real measureThumbHeight: values.measureThumbHeight
    readonly property real measureWhereThumbHeight: values.measureWhereThumbHeight
    readonly property real measureAddCardWidth: values.measureAddCardWidth
    readonly property real measureAddCardImageHeight: values.measureAddCardImageHeight
    readonly property real measureNoMatchInset: values.measureNoMatchInset
    readonly property real measureKeyHintRadius: values.measureKeyHintRadius
    readonly property real measureOrigin: values.measureOrigin
    readonly property real measureSharpRadius: values.measureSharpRadius
    readonly property real measureNoMatchPadding: values.measureNoMatchPadding
    readonly property real opacityHint: values.opacityHint
    // The least share of an outline: a colour scheme of high contrast asks for that of the
    // desktop's own frames.
    readonly property real opacityOutlineFloor: StyleCatalog.outlineFloor(String(colorText), String(colorWindowBackground), Kirigami.Theme.frameContrast)
    readonly property real opacityOutline: Math.max(values.opacityOutline, opacityOutlineFloor)
    readonly property real opacityOutlineSoft: Math.max(values.opacityOutlineSoft, opacityOutlineFloor)
    readonly property real opacityOutlineMid: Math.max(values.opacityOutlineMid, opacityOutlineFloor)
    readonly property real opacityHover: values.opacityHover
    readonly property real opacitySelection: values.opacitySelection
    // `--hover` of the KDE sidebar row: the accent at 15 %.
    readonly property real opacityNavHover: values.opacityNavHover
    readonly property real opacitySecondaryText: values.opacitySecondaryText
    readonly property real opacityDescription: values.opacityDescription
    // The title line of a window in the spacing picture (`TitleBarValues::line_opacity`).
    readonly property real opacityPreviewTitle: values.opacityPreviewTitle
    readonly property real opacityPillOutline: Math.max(values.opacityPillOutline, opacityOutlineFloor)
    readonly property real opacityCardOutline: values.opacityCardOutline
    // The dimmed control: a disabled button of a row.
    readonly property real opacityDisabled: values.opacityDisabled
    // Disabled text keeps this share of the text colour (`Color::DisabledText`, 50%).
    readonly property real opacityDisabledText: opacityDisabled
    // The selected chip's fill: the accent at the core's `Tint::CHIP_ON_FILL` percent.
    readonly property real opacityChipOnFill: values.opacityChipOnFill
    // The row that records a shortcut wears the accent over its card.
    readonly property real opacityRecordingTint: values.opacityRecordingTint
    // The feedback of the stock form-delegate background: pressed, focused, hovered.
    readonly property real opacityFoldPressed: values.opacityFoldPressed
    readonly property real opacityFoldFocus: values.opacityFoldFocus
    readonly property real opacityFoldHover: values.opacityFoldHover
    // The dashed field that waits for a shortcut: its stroke and its dash and gap.
    readonly property real measureRecordStroke: values.measureRecordStroke
    readonly property var measureRecordDash: [3, 2]
    // The least height of a row that only says something, and of a text-entry row.
    // The least height of a fold's summary (`.fold > summary { min-height: 50px }`).
    readonly property real measureFoldMinHeight: values.measureFoldMinHeight
    readonly property real measureInfoRowMinHeight: values.measureInfoRowMinHeight
    readonly property real measureEntryRowMinHeight: values.measureEntryRowMinHeight
    // The insets the search band, the shortcut hint of the search field, the no-match line and
    // the rows of the search popup keep, and the bar of a status band.
    readonly property real measureBandBlockInset: values.measureBandBlockInset
    readonly property real measureBandInlineInset: values.measureBandInlineInset
    readonly property real measureKeyHintInlineInset: values.measureKeyHintInlineInset
    readonly property real measureKeyHintBlockInset: values.measureKeyHintBlockInset
    readonly property real measureNoMatchLineInset: values.measureNoMatchLineInset
    readonly property real measureResultBlockInset: values.measureResultBlockInset
    readonly property real measureResultInlineInset: values.measureResultInlineInset
    readonly property real measureStatusBarWidth: values.measureStatusBarWidth
    readonly property real measureStatusBarRadius: values.measureStatusBarRadius
    // The map of monitors on the Areas page: a node's border, its gap to the next, its padding
    // and the gap between its two lines; the scope band's padding; the fills as fractions of
    // the hairline colour (node, band) or the brand colour (the active node); and the type
    // scales of the node's name and connector and of the band against the body size.
    readonly property real measureMonitorBorder: values.measureMonitorBorder
    readonly property real measureMonitorGap: values.measureMonitorGap
    readonly property real measureMonitorNodePadV: values.measureMonitorNodePadV
    readonly property real measureMonitorNodePadH: values.measureMonitorNodePadH
    readonly property real measureMonitorNodeLineGap: values.measureMonitorNodeLineGap
    readonly property real measureMonitorHeadPadV: values.measureMonitorHeadPadV
    readonly property real measureMonitorHeadPadH: values.measureMonitorHeadPadH
    readonly property real opacityMonitorNode: values.opacityMonitorNode
    readonly property real opacityMonitorActive: values.opacityMonitorActive
    readonly property real opacityMonitorHead: values.opacityMonitorHead
    readonly property real scaleMonitorName: values.scaleMonitorName
    readonly property real scaleMonitorConnector: values.scaleMonitorConnector
    readonly property real scaleMonitorHead: values.scaleMonitorHead
    readonly property real measureAreaBoardGap: values.measureAreaBoardGap

    // The tint behind a chip (a rule's key hint), which the colour roles above do not name.
    readonly property color chipBackground: Kirigami.Theme.alternateBackgroundColor
}
