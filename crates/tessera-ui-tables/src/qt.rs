// SPDX-License-Identifier: GPL-3.0-or-later
//! Kirigami lengths in logical pixels, with the font measurements of the current window.
use tessera_ui::provider::Design;
use tessera_ui::toolkit::{
    component::{Look, NodeKind},
    design_values::DesignValues,
    drawn::DrawnValues,
    layout::{LayoutSpec, ShellFrame, TranslationTable, container_form, number_box_width},
    names::{ControlSize, Measure, Spacing, Text},
};

#[derive(Debug, Clone, Copy)]
pub struct QtTable {
    pub grid: f64,
    pub small: f64,
    pub large: f64,
    pub icon: f64,
    pub body: f64,
    pub caption: f64,
    pub mono: f64,
}

impl QtTable {
    /// Representative inputs for display-free conformance tests.
    pub const REFERENCE: Self = Self {
        grid: 18.,
        small: 4.,
        large: 8.,
        icon: 16.,
        body: 19.,
        caption: 15.,
        mono: 18.,
    };
    pub const BODY_POINTS: f64 = DesignValues::QT_BODY_POINTS;
    /// The icon margin in the desktop StyleItem's native push-button content measurement.
    pub const NATIVE_BUTTON_ICON_GAP: f64 = 4.0;

    /// Reconstruct from the native inputs alone, independently of the exported values.
    pub fn from_units(units: &std::collections::BTreeMap<String, f64>) -> Self {
        Self {
            grid: units["grid"],
            small: units["small"],
            large: units["large"],
            icon: units["icon"],
            body: units["body"],
            caption: units["caption"],
            mono: units["mono"],
        }
    }
    /// The least share of the text colour `ink` that an outline on `ground` keeps: `frame`, the
    /// share in the frames of the desktop, in a colour scheme of high contrast, and none in any
    /// other. Plasma has no switch for more contrast; its colour scheme is the one sign.
    #[must_use]
    pub fn outline_floor(ink: [u8; 3], ground: [u8; 3], frame: f64) -> f64 {
        let ratio = tessera_ui::wcag::contrast_ratio(ink.map(f64::from), ground.map(f64::from));
        if ratio >= tessera_ui::wcag::HIGH_CONTRAST_PALETTE_RATIO {
            frame
        } else {
            0.0
        }
    }

    /// The line of a group title and the space under it, as `GroupHeading.qml` draws them.
    const TITLE_LINE: f64 = 19.56;
    const TITLE_BELOW: f64 = 8.0;

    /// KDE-specific chrome beyond the semantic names. Fractional lengths stay unrounded.
    pub fn chrome(&self, drawn: &DrawnValues) -> [(&'static str, f64); 116] {
        use tessera_ui::toolkit::{layout::Weight, names::Tint};
        let weight = |weight: Weight| f64::from(weight.css());
        [
            (
                "buttonPaddingInline",
                f64::from(drawn.button_padding_inline),
            ),
            ("buttonIconSize", f64::from(drawn.button_icon_size)),
            (
                "spacingCompactPageTop",
                f64::from(DesignValues::PAGE_TOP_COMPACT),
            ),
            (
                "spacingFormRowStack",
                f64::from(
                    container_form(
                        &LayoutSpec::of(NodeKind::ListRow),
                        Look::FormRow,
                        true,
                        drawn,
                    )
                    .resolved_gap(self),
                ),
            ),
            ("spacingHealthCardV", 10.0),
            ("spacingComfortable", self.small * 2.0),
            ("spacingGutter", self.grid),
            ("spacingNone", 0.0),
            ("spacingHairline", 2.0),
            ("spacingBand", 4.0),
            ("measureGroupTitleLine", Self::TITLE_LINE),
            ("spacingTitleBelow", Self::TITLE_BELOW),
            ("spacingKeyCapH", 7.0),
            ("spacingSidebarSepAbove", 10.0),
            ("spacingSidebarSepBelow", 4.0),
            (
                "measureSidebarSep",
                f64::from(self.metric(Measure::Hairline)),
            ),
            ("spacingPromptBodyInset", self.large),
            ("measureSliderHandle", 16.0),
            ("measureSliderGroove", 7.0),
            (
                "measureNumericWidth",
                f64::from(number_box_width(
                    self.metric(Measure::NumberBoxWidth),
                    self.body / Self::REFERENCE.body,
                )),
            ),
            ("measureSwitchWidth", 36.0),
            ("measureSwitchHeight", 18.0),
            (
                "measureControlBorder",
                f64::from(self.metric(Measure::Hairline)),
            ),
            ("measureCaptionWidthHold", self.grid),
            ("measureKnobWidthPriority", self.grid),
            ("measureSearchRadius", 8.0),
            ("measureDescriptionMaxWidth", 510.0),
            ("measureRowMinWidthPriority", self.grid),
            ("measureRatioSliderWidth", self.grid * 8.0),
            ("measurePreviewTitleLine", drawn.preview.title_bar.line_y),
            (
                "measurePreviewTitleThickness",
                drawn.preview.title_bar.line_height,
            ),
            (
                "measureCaptionButtonWidth",
                f64::from(drawn.window_bar.caption_width),
            ),
            (
                "measureCaptionButtonHeight",
                f64::from(drawn.window_bar.caption_height),
            ),
            ("measureSwatchHeight", 27.0),
            ("measureSegmentHeight", 28.0),
            ("measureControlRadius", f64::from(drawn.control_radius)),
            ("measureFieldWidth", self.grid * 10.0),
            ("measureFieldMinWidth", self.grid * 4.0),
            ("measureFieldNarrowWidth", self.grid * 5.0),
            ("measureAreaGlyphSize", self.grid * 0.8),
            ("measureSearchWidth", self.grid * 14.0),
            (
                "measureCompactIndent",
                f64::from(self.spacing(Spacing::CompactIndent)),
            ),
            (
                "measureNavigationWidth",
                f64::from(self.metric(Measure::SidebarWidth)),
            ),
            ("measureHeaderStateMaxWidth", self.grid * 14.0),
            ("measureNoticeMaxWidth", self.grid * 21.0),
            ("measureOrdinalWidth", self.grid),
            ("measureThumbWidth", self.grid * 2.4),
            ("measureThumbHeight", self.grid * 1.5),
            ("measureWhereThumbHeight", self.grid * 1.6),
            ("measureAddCardWidth", self.grid * 9.0),
            ("measureAddCardImageHeight", self.grid * 5.0),
            ("measureNoMatchInset", 40.0),
            ("measureKeyHintRadius", 3.0),
            ("measureOrigin", 0.0),
            ("measureSharpRadius", 0.0),
            ("measureNoMatchPadding", 56.0),
            ("opacityHint", 0.3),
            ("opacityOutline", 0.2),
            ("opacityOutlineSoft", 0.12),
            ("opacityOutlineMid", 0.18),
            ("opacityHover", 0.06),
            ("opacitySelection", 0.3),
            ("opacityNavHover", 0.15),
            ("opacityDescription", 0.75),
            ("opacityPreviewTitle", drawn.preview.title_bar.line_opacity),
            ("opacityPillOutline", 0.25),
            ("opacityCardOutline", 0.18),
            ("opacityDisabled", drawn.disabled_opacity),
            (
                "opacityChipOnFill",
                f64::from(Tint::CHIP_ON_FILL.percent) / 100.0,
            ),
            (
                "opacityRecordingTint",
                f64::from(Tint::RECORDING_ROW_FILL.percent) / 100.0,
            ),
            ("opacityFoldPressed", 0.2),
            ("opacityFoldFocus", 0.1),
            ("opacityFoldHover", 0.07),
            ("measureRecordStroke", 1.5),
            (
                "measureFoldMinHeight",
                f64::from(self.metric(Measure::SingleRowHeight)),
            ),
            ("measureInfoRowMinHeight", 47.25),
            ("measureEntryRowMinHeight", 63.63),
            (
                "measureBandBlockInset",
                f64::from(DesignValues::LIST_ROW_PAD_BLOCK),
            ),
            (
                "measureBandInlineInset",
                f64::from(DesignValues::LIST_ROW_PAD_INLINE),
            ),
            ("measureKeyHintInlineInset", 5.0),
            ("measureKeyHintBlockInset", 1.0),
            ("measureNoMatchLineInset", 8.0),
            ("measureResultBlockInset", 7.0),
            ("measureResultInlineInset", 9.0),
            ("measureStatusBarWidth", 4.0),
            ("measureStatusBarRadius", 2.0),
            ("measureMonitorBorder", 1.5),
            ("measureMonitorGap", 10.0),
            ("measureMonitorNodePadV", 6.0),
            ("measureMonitorNodePadH", 10.0),
            ("measureMonitorNodeLineGap", 2.0),
            ("measureMonitorHeadPadV", 8.0),
            ("measureMonitorHeadPadH", 14.0),
            ("opacityMonitorNode", 0.22),
            ("opacityMonitorActive", 0.14),
            ("opacityMonitorHead", 0.14),
            ("scaleMonitorName", 0.88),
            ("scaleMonitorConnector", 0.78),
            ("scaleMonitorHead", 0.88),
            ("measureAreaBoardGap", 10.0),
            ("weightPageTitle", weight(drawn.page_heading_weight)),
            ("weightGroupHeading", weight(drawn.group_heading_weight)),
            ("weightSidebarCaption", weight(drawn.sidebar_caption_weight)),
            (
                "weightSidebarCurrent",
                weight(drawn.sidebar_selection.weight),
            ),
            ("weightKeycap", weight(drawn.keycap.weight)),
            ("weightAddRow", weight(drawn.layouts.add_text_weight)),
            ("weightFoldTitle", weight(drawn.weights.fold_title)),
            ("weightButton", weight(drawn.weights.button)),
            (
                "weightSelectedSegment",
                weight(drawn.weights.selected_segment),
            ),
            ("weightRowTitle", weight(drawn.weights.row_title)),
            ("weightFormRowTitle", weight(drawn.weights.form_row_title)),
            (
                "weightStackedRowTitle",
                weight(drawn.weights.stacked_row_title),
            ),
            ("weightMonitorName", weight(drawn.areas.monitor_name_weight)),
            (
                "weightMonitorScope",
                weight(drawn.areas.monitor_scope_weight),
            ),
            ("weightTag", weight(drawn.areas.tag.text_weight)),
            ("weightHereTag", weight(drawn.areas.here.text_weight)),
        ]
    }

    /// The keys the QML properties bind to, derived from the core inventory.
    pub fn values(&self) -> std::collections::BTreeMap<String, u32> {
        let mut values = std::collections::BTreeMap::new();
        for &n in Spacing::ALL {
            values.insert(format!("spacing{n:?}"), self.spacing(n));
        }
        for &n in ControlSize::ALL {
            values.insert(format!("control{n:?}"), self.control_size(n));
        }
        for &n in Text::ALL {
            values.insert(format!("text{n:?}"), self.text(n));
        }
        for &n in Measure::ALL {
            values.insert(format!("measure{n:?}"), self.metric(n));
        }
        values
    }
}
impl TranslationTable for QtTable {
    fn spacing(&self, name: Spacing) -> u32 {
        match name {
            Spacing::Page => DesignValues::PAGE_TOP,
            Spacing::Banner => 16,
            Spacing::RowPadH
            | Spacing::RowPadV
            | Spacing::RuleRowPadH
            | Spacing::Stacked
            | Spacing::SheetHead
            | Spacing::Heading => self.large.round() as u32,
            Spacing::ListRowGap => DesignValues::spacing(Spacing::Related),
            Spacing::Help | Spacing::HeadingIndent | Spacing::InlineOptionLine => {
                self.small.round() as u32
            }
            Spacing::CompactIndent => (self.grid * 2.5).round() as u32,
            Spacing::InlineOption => self.grid.round() as u32,
            _ => DesignValues::spacing(name),
        }
    }
    fn control_size(&self, name: ControlSize) -> u32 {
        match name {
            ControlSize::Regular => (self.grid * 2.0).round() as u32,
            ControlSize::Compact => (self.grid * 1.5).round() as u32,
        }
    }
    fn text(&self, name: Text) -> u32 {
        match name {
            Text::Title => (Self::BODY_POINTS * 1.45 * 4.0 / 3.0 * 1.2).ceil() as u32,
            Text::Brand => (self.body * 1.3).ceil() as u32,
            Text::Heading => (self.body * 1.25).ceil() as u32,
            Text::CardTitle => (self.body * 1.15).ceil() as u32,
            Text::SheetTitle => (self.body * 1.2).ceil() as u32,
            Text::Body => self.body.round() as u32,
            Text::Mono => self.mono.round() as u32,
            Text::Caption => self.caption.round() as u32,
            Text::Hint => (self.body * 0.833).ceil() as u32,
            Text::Note => (self.body * 0.93).ceil() as u32,
            Text::Status => (self.body * 0.85).ceil() as u32,
            Text::Subhead => (self.body * 0.88).ceil() as u32,
        }
    }
    fn metric(&self, name: Measure) -> u32 {
        match name {
            Measure::RuleRowMinHeight | Measure::FooterHeight | Measure::RowHeight => {
                (self.grid * 2.0).round() as u32
            }
            Measure::RowTextCompressionResistance | Measure::ButtonCompressionResistance => {
                self.grid.round() as u32
            }
            Measure::MinTextWidth => (self.grid * 4.0).round() as u32,
            Measure::ValueWidth => (self.grid * 20.0).round() as u32,
            Measure::CardMinWidth => (self.grid * 10.0).round() as u32,
            Measure::EntryMinWidth => (self.grid * 8.0).round() as u32,
            Measure::AgentCommandMinWidth => (self.grid * 9.0).round() as u32,
            Measure::PopupMaxWidth => (self.grid * 24.0).round() as u32,
            Measure::CardRadius => 5,
            Measure::CharPx => (self.grid / 2.0).round() as u32,
            Measure::IconSide | Measure::StatusItemSide | Measure::NavIconSize => {
                self.icon.round() as u32
            }
            Measure::ToastMaxWidth => (self.grid * 30.0).round() as u32,
            Measure::ControlHeight | Measure::SearchHeight => 32,
            Measure::SidebarInset | Measure::SearchResultRows => 8,
            Measure::HeaderGap => self.large.round() as u32,
            // The solver adds `Spacing::Heading` under the line.
            Measure::GroupTitleBand => Self::TITLE_LINE.ceil() as u32,
            Measure::NavRowHeight => 36,
            Measure::TitlebarHeight => DrawnValues::for_design(Design::Kde).window_bar.min_height,
            _ => DesignValues::metric(name).expect("remaining measures are core-owned"),
        }
    }
    fn rule_row_step(&self) -> u32 {
        self.metric(Measure::RuleRowMinHeight) + self.metric(Measure::Hairline)
    }
    fn one_control(&self, _look: Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn page_head_in_list(&self) -> bool {
        false
    }
    fn shell_frame(&self, role: ShellFrame) -> u32 {
        match role {
            ShellFrame::PageBlock => DesignValues::PAGE_TOP,
            ShellFrame::TreeGap => self.spacing(Spacing::Tight),
            ShellFrame::SelectorMargin | ShellFrame::SelectorHeight => 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::QtTable;

    const FRAME: f64 = 0.2;

    #[test]
    fn the_weights_are_the_drawn_ones_of_the_design() {
        use tessera_ui::{provider::Design, toolkit::drawn::DrawnValues};
        let chrome = QtTable::REFERENCE.chrome(&DrawnValues::for_design(Design::Kde));
        let weights: Vec<_> = chrome
            .into_iter()
            .filter(|(name, _)| name.starts_with("weight"))
            .collect();
        assert_eq!(
            weights,
            [
                ("weightPageTitle", 500.0),
                ("weightGroupHeading", 600.0),
                ("weightSidebarCaption", 600.0),
                ("weightSidebarCurrent", 700.0),
                ("weightKeycap", 500.0),
                ("weightAddRow", 600.0),
                ("weightFoldTitle", 500.0),
                ("weightButton", 500.0),
                ("weightSelectedSegment", 600.0),
                ("weightRowTitle", 500.0),
                ("weightFormRowTitle", 400.0),
                ("weightStackedRowTitle", 600.0),
                ("weightMonitorName", 600.0),
                ("weightMonitorScope", 700.0),
                ("weightTag", 500.0),
                ("weightHereTag", 600.0),
            ]
        );
    }
    #[test]
    fn button_metrics_follow_the_drawn_values_of_the_window() {
        let mut drawn = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT;
        drawn.button_padding_inline = 23;
        drawn.button_icon_size = 17;
        let values: std::collections::BTreeMap<_, _> =
            QtTable::REFERENCE.chrome(&drawn).into_iter().collect();
        assert_eq!(values["buttonPaddingInline"], 23.0);
        assert_eq!(values["buttonIconSize"], 17.0);
    }

    #[test]
    fn a_high_contrast_scheme_gives_outlines_the_share_of_the_frames() {
        for (ink, ground) in [
            ([255; 3], [0; 3]),
            ([0; 3], [255; 3]),
            ([255, 255, 0], [0; 3]),
        ] {
            assert_eq!(QtTable::outline_floor(ink, ground, FRAME), FRAME, "{ink:?}");
        }
    }

    #[test]
    fn an_ordinary_scheme_keeps_the_outlines_of_the_table() {
        // Breeze Light, Breeze Dark and the palette Qt draws without a desktop.
        for (ink, ground) in [
            ([0x23, 0x26, 0x29], [0xef, 0xf0, 0xf1]),
            ([0xfc; 3], [0x20, 0x23, 0x26]),
            ([0; 3], [0xef; 3]),
        ] {
            assert_eq!(QtTable::outline_floor(ink, ground, FRAME), 0.0, "{ink:?}");
        }
    }
}
