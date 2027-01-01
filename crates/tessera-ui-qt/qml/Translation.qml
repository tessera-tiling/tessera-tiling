// SPDX-License-Identifier: GPL-3.0-or-later
pragma Singleton
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera
import org.kde.kirigami as Kirigami

// Keep the live inputs separate from the resolved table so the text probes cannot
// depend on their own line heights.
QtObject {
    // The colour sets of the live theme that the surfaces stand on: Kirigami resolves a set for an
    // item, so each set has one, in the window the text scale is measured in.
    readonly property Item windowSurface: Item {
        parent: Translation.host
        visible: false
        Kirigami.Theme.colorSet: Kirigami.Theme.Window
        Kirigami.Theme.inherit: false
    }
    readonly property Item viewSurface: Item {
        parent: Translation.host
        visible: false
        Kirigami.Theme.colorSet: Kirigami.Theme.View
        Kirigami.Theme.inherit: false
    }

    readonly property int longDuration: Kirigami.Units.longDuration

    readonly property bool lessMotion: StyleCatalog.reducedMotionForLongDuration(longDuration)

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
    // The sidebar rule, as DrawnValues::sidebar_separator draws it on KDE (the default
    // 10 above the line, 4 below, a line of 1). Not the list gap.
    readonly property real spacingSidebarSepAbove: values.spacingSidebarSepAbove
    readonly property real spacingSidebarSepBelow: values.spacingSidebarSepBelow
    readonly property real measureSidebarSep: values.measureSidebarSep
    // The line over the untitled last group stops this far from each end of its row
    // (`.nav-sep`); the rule over a caption spans the row.
    readonly property real spacingSidebarSepInset: values.spacingSidebarSepInset
    readonly property real spacingCaptionRuleAbove: values.spacingCaptionRuleAbove
    readonly property real spacingCaptionPadTop: values.spacingCaptionPadTop
    readonly property real spacingCaptionPadBottom: values.spacingCaptionPadBottom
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
    readonly property var typography: values.typography
    readonly property real fontPointSizeBody: StyleCatalog.bodyPoints()
    readonly property real fontPointSizeBrand: typography.brand
    readonly property real fontPointSizeNav: fontPointSizeBody
    readonly property real fontPointSizeNavCaption: typography.navCaption
    readonly property real fontPointSizeTitle: typography.title
    readonly property real fontPointSizeCardTitle: typography.cardTitle
    readonly property real fontPointSizeCaption: typography.caption
    readonly property real fontPointSizeKey: typography.key
    readonly property real fontPointSizeHealthTitle: typography.caption
    readonly property real fontPointSizeHealthStatus: typography.healthStatus
    readonly property real fontPointSizeTag: typography.tag
    readonly property real fontPointSizeEffect: typography.effect

    // The height in pixels of a line of `pointSize` text (`Text::BODY_LINE`, 1.45).
    function textLineHeight(pointSize) {
        return StyleCatalog.textLineHeight(pointSize);
    }

    // Colour (the theme's own roles)
    readonly property color colorWindowBackground: windowSurface.Kirigami.Theme.backgroundColor
    readonly property color colorText: Kirigami.Theme.textColor
    // What text stands on, as the core lists it.
    readonly property var textGrounds: StyleCatalog.textGrounds(String(colorWindowBackground), String(colorCard), String(colorInset), String(colorAccent), opacitySelection)
    // The theme's own secondary ink, laid on the window when it is translucent, as readable as the core asks.
    readonly property color colorSecondaryText: StyleCatalog.secondaryTextInk(String(Qt.tint(colorWindowBackground, Kirigami.Theme.disabledTextColor)), String(colorText), String(colorWindowBackground), textGrounds, moreContrast)
    readonly property color colorOutline: Qt.tint(colorWindowBackground, Qt.rgba(colorText.r, colorText.g, colorText.b, opacityOutlineSoft))
    readonly property color colorSeparator: Kirigami.Theme.alternateBackgroundColor
    readonly property color colorAccent: Kirigami.Theme.highlightColor
    readonly property color colorLink: Kirigami.Theme.linkColor
    readonly property color colorDanger: Kirigami.Theme.negativeTextColor
    readonly property color colorOnAccent: Kirigami.Theme.highlightedTextColor
    readonly property color colorField: Kirigami.Theme.backgroundColor
    readonly property color colorCard: viewSurface.Kirigami.Theme.backgroundColor
    readonly property color colorSidebar: viewSurface.Kirigami.Theme.backgroundColor
    readonly property color colorInset: Kirigami.Theme.alternateBackgroundColor
    readonly property color colorOnSelection: Kirigami.Theme.highlightedTextColor
    readonly property color colorSurface: Kirigami.Theme.backgroundColor
    readonly property color colorOverlayAccent: Kirigami.Theme.highlightColor
    readonly property color colorToastFill: values.colorToastFill
    readonly property color colorToastErrorFill: values.colorToastErrorFill
    readonly property color colorToastOsdFill: values.colorToastOsdFill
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
    function rowFloor(described) {
        return ShellActions.formRowFloor(described, values.measureSingleRowHeight, values.measureDescribedRowHeight)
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
    readonly property real measureSearchRadius: values.measureSearchRadius
    // `.page-head p`: 62ch.
    // The widest the description under a page title runs before it wraps.
    readonly property real measureDescriptionMaxWidth: values.measureDescriptionMaxWidth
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
    // The indent of the second line of a row in the compact form: the core names it
    // `Spacing::CompactIndent`, so the number lives there.
    readonly property real measureCompactIndent: values.measureCompactIndent
    readonly property real measureNavigationWidth: values.measureNavigationWidth
    readonly property real measureHeaderStateMaxWidth: values.measureHeaderStateMaxWidth
    readonly property real measureOrdinalWidth: values.measureOrdinalWidth
    readonly property real measureThumbWidth: values.measureThumbWidth
    readonly property real measureKeyHintRadius: values.measureKeyHintRadius
    readonly property real measureOrigin: values.measureOrigin
    readonly property real opacityHint: values.opacityHint
    readonly property bool moreContrast: StyleCatalog.highContrast
    onMoreContrastChanged: StyleCatalog.refreshContrast()
    Component.onCompleted: {
        StyleCatalog.watchContrast()
        StyleCatalog.refreshContrast()
    }
    // The least share of an outline: a colour scheme of high contrast asks for that of the
    // desktop's own frames.
    readonly property real opacityOutlineFloor: StyleCatalog.outlineFloor(String(colorText), String(colorWindowBackground), [String(colorCard), String(colorInset), String(Qt.tint(colorWindowBackground, Qt.alpha(colorAccent, opacitySelection)))], Kirigami.Theme.frameContrast, moreContrast)
    readonly property real opacityOutline: Math.max(values.opacityOutline, opacityOutlineFloor)
    readonly property real opacityOutlineSoft: Math.max(values.opacityOutlineSoft, opacityOutlineFloor)
    readonly property real opacityOutlineMid: Math.max(values.opacityOutlineMid, opacityOutlineFloor)
    readonly property real opacityHover: values.opacityHover
    readonly property real opacitySelection: values.opacitySelection
    // `--hover` of the KDE sidebar row: the accent at 15 %.
    readonly property real opacityNavHover: values.opacityNavHover
    // The one place that colours text in a state colour: the core says how much of the text colour
    // it takes to read on the window and on a card, or on `fill` laid on each. Icons and fills keep
    // the state colour.
    function stateText(tone, fill = "transparent") {
        const grounds = [colorWindowBackground, colorCard].map(ground => String(Qt.tint(ground, fill)));
        return Qt.tint(tone, Qt.alpha(colorText, StyleCatalog.stateTextShare(String(tone), String(colorText), grounds)));
    }
    // The failure tag (`.tag.err`): the core's tint of the danger colour, and the ink that reads on it.
    readonly property color failureTagFill: Qt.alpha(colorDanger, StyleCatalog.failureTagOpacity())
    readonly property color failureTagInk: StyleCatalog.failureTagInk(String(colorDanger), String(colorCard), String(colorWindowBackground), String(colorInset))

    // A colour scheme of high contrast fades secondary text no further than the core allows.
    readonly property real opacitySecondaryFloor: StyleCatalog.secondaryTextFloor(String(colorText), String(colorWindowBackground), textGrounds, moreContrast)
    // A muted icon: the share of the text colour that is as strong as the secondary ink.
    readonly property real opacitySecondaryText: StyleCatalog.secondaryTextShare(String(colorSecondaryText), String(colorText), String(colorWindowBackground))
    readonly property real opacityDescription: Math.max(values.opacityDescription, opacitySecondaryFloor)
    readonly property real opacityPillOutline: Math.max(values.opacityPillOutline, opacityOutlineFloor)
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
    readonly property var measureRecordDash: values.measureRecordDash
    // The least height of a row that only says something, and of a text-entry row.
    // The least height of a fold's summary (`.fold > summary { min-height: 50px }`).
    readonly property real measureFoldMinHeight: values.measureFoldMinHeight
    readonly property real measureInfoRowMinHeight: values.measureInfoRowMinHeight
    readonly property real measureEntryRowMinHeight: values.measureEntryRowMinHeight
    // The insets the search band, the shortcut hint of the search field, the no-match line and
    // the rows of the search popup keep.
    readonly property real measureBandBlockInset: values.measureBandBlockInset
    readonly property real measureBandInlineInset: values.measureBandInlineInset
    readonly property real measureKeyHintInlineInset: values.measureKeyHintInlineInset
    readonly property real measureKeyHintBlockInset: values.measureKeyHintBlockInset
    readonly property real measureNoMatchLineInset: values.measureNoMatchLineInset
    readonly property real measureResultBlockInset: values.measureResultBlockInset
    readonly property real measureResultInlineInset: values.measureResultInlineInset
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
}
