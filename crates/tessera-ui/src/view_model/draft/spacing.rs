// SPDX-License-Identifier: GPL-3.0-or-later
//! The descriptors of the Spacing page.

use crate::preferences::edit::ControlId;
use crate::preferences::{DecorationsSupport, length_unit_message_on, uniform_padding};
use crate::toolkit::component::TextRef;
use crate::view_model::{
    ControlGroup, ControlKind, ControlOption, PreferencesDraft, SMART_GAPS_CHOICES,
    SectionControlDescriptor, WINDOW_DECORATIONS_CHOICES, smart_gaps_message_id, toggle_row,
    usable_area_label_id_on, usable_area_tooltip_id_on, window_decorations_message_id,
};
use tessera_i18n::Localizer;
use tessera_settings::WindowDecorations;

impl PreferencesDraft {
    /// The Spacing page: the spacing between windows and at the screen edges, the area the
    /// panels leave, and the title bars.
    pub(in crate::view_model) fn appearance_controls(
        &self,
        localizer: &Localizer,
    ) -> Vec<SectionControlDescriptor> {
        let group = |id: tessera_i18n::Message| ControlGroup {
            id,
            title: id.text(localizer),
        };

        // A section whose controls the session cannot back at all is left out, heading
        // included; one with a working control keeps its disabled rows and the reason.
        let general = &self.model.preferences.general;
        let usable_area = general.usable_area_offered();
        let title_bars = general.title_bars_offered();
        let grouped = [
            (
                group(tessera_i18n::ids::UI_SECTION_SPACING_BETWEEN_WINDOWS),
                self.between_windows_controls(localizer),
            ),
            (group(SCREEN_EDGES), self.screen_edges_controls(localizer)),
            (
                group(tessera_i18n::ids::UI_SECTION_SPACING_USABLE_AREA),
                if usable_area {
                    self.usable_area_controls(localizer)
                } else {
                    Vec::new()
                },
            ),
            (
                group(tessera_i18n::ids::UI_SECTION_SPACING_TITLE_BARS),
                if title_bars {
                    self.decorations_controls(localizer)
                } else {
                    Vec::new()
                },
            ),
        ]
        .into_iter()
        .flat_map(|(group, controls)| {
            controls
                .into_iter()
                .map(move |control| control.in_group(&group))
        });

        grouped.collect()
    }

    /// Between windows: whether the windows keep a margin, how big it is, and
    /// whether a lone window drops it.
    fn between_windows_controls(&self, localizer: &Localizer) -> Vec<SectionControlDescriptor> {
        let prefs = &self.model.preferences;
        let general = &prefs.general;
        // The size applies only while the margins are on; while they are off it says what it
        // keeps, and the smart margins wait for the margins too.
        let mut size = SectionControlDescriptor::plain(
            localizer,
            ControlId::TilingGap.id(),
            ControlKind::Slider,
            general.window_margins,
            tessera_i18n::ids::UI_LABEL_WINDOW_MARGIN_SIZE,
            general.window_margin_size.to_string(),
        )
        .with_unit(length_unit_message_on(general.terms));
        if let Some(note) = crate::preferences::edit::margin_stored_note(
            general.window_margins,
            general.window_margin_size,
            general.terms,
        ) {
            size.disabled_reason = Some(note.clone());
            size.description = note.resolve(localizer);
            size.description_id = Some(crate::preferences::edit::MARGIN_STORED_ID);
            size.description_args = note.args;
        }
        vec![
            toggle_row(
                localizer,
                ControlId::OuterMargins.id(),
                (
                    tessera_i18n::ids::UI_LABEL_WINDOW_MARGINS,
                    tessera_i18n::ids::UI_TOOLTIP_WINDOW_MARGINS,
                ),
                general.window_margins,
            ),
            size,
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::SmartMargins.id(),
                ControlKind::Toggle,
                general.window_margins,
                (
                    tessera_i18n::ids::UI_LABEL_SMART_WINDOW_MARGINS,
                    tessera_i18n::ids::UI_TOOLTIP_SMART_WINDOW_MARGINS,
                ),
                general.smart_window_margins.to_string(),
            )
            .with_disabled_reason(
                (!general.window_margins)
                    .then(|| TextRef::new(tessera_i18n::ids::UI_DISABLED_SMART_WINDOW_MARGINS)),
            ),
        ]
    }

    /// Screen edges: one distance for the four sides, the per-side distances, and the
    /// built-in display exception. The configuration stores a padding per side; the single
    /// field edits all four at once and is read-only (the four values in one field) while the
    /// sides differ, and the side sliders (`padding_sides_controls`) always edit one side.
    fn screen_edges_controls(&self, localizer: &Localizer) -> Vec<SectionControlDescriptor> {
        let general = &self.model.preferences.general;
        let padding = general.screen_padding;
        let uneven = uniform_padding(padding).is_none();
        let shown = match uniform_padding(padding) {
            Some(all) => all.to_string(),
            None => format!(
                "{} / {} / {} / {}",
                padding.top, padding.right, padding.bottom, padding.left
            ),
        };
        let mut controls = vec![
            // One distance for the four sides is a slider with its own explanation; while the
            // sides differ the line stays a disabled entry that shows the four values.
            if uneven {
                SectionControlDescriptor::plain(
                    localizer,
                    ControlId::TilingPadding.id(),
                    ControlKind::TextEntry,
                    false,
                    tessera_i18n::ids::UI_LABEL_PADDING,
                    shown,
                )
                .with_disabled_reason(Some(TextRef::new(
                    tessera_i18n::ids::UI_DISABLED_PADDING_UNEVEN,
                )))
            } else {
                SectionControlDescriptor::catalog(
                    localizer,
                    ControlId::TilingPadding.id(),
                    ControlKind::Slider,
                    true,
                    (
                        tessera_i18n::ids::UI_LABEL_PADDING,
                        tessera_i18n::ids::UI_TOOLTIP_PADDING,
                    ),
                    shown,
                )
            }
            .with_unit(length_unit_message_on(self.model.preferences.general.terms)),
            SectionControlDescriptor::catalog(
                localizer,
                ControlId::SmartGaps.id(),
                ControlKind::Choice,
                true,
                (
                    tessera_i18n::ids::UI_LABEL_SMART_GAPS,
                    tessera_i18n::ids::UI_TOOLTIP_SMART_GAPS,
                ),
                localizer.text(smart_gaps_message_id(general.smart_gaps).as_str()),
            )
            .with_options(
                SMART_GAPS_CHOICES
                    .iter()
                    .map(|mode| ControlOption::plain(localizer, smart_gaps_message_id(*mode)))
                    .collect(),
            ),
            toggle_row(
                localizer,
                ControlId::DisablePadding.id(),
                (
                    tessera_i18n::ids::UI_LABEL_DISABLE_PADDING_ON_BUILTIN_DISPLAY,
                    tessera_i18n::ids::UI_TOOLTIP_DISABLE_PADDING_ON_BUILTIN_DISPLAY,
                ),
                general.disable_padding_on_builtin_display,
            ),
        ];
        // "Adjust each side" sits right under the one distance, before the display exception.
        controls.splice(1..1, self.padding_sides_controls(localizer));
        controls
    }

    /// "Adjust each side": one slider per screen edge, always editable.
    fn padding_sides_controls(&self, localizer: &Localizer) -> Vec<SectionControlDescriptor> {
        let padding = self.model.preferences.general.screen_padding;
        [
            (
                ControlId::PaddingTop,
                tessera_i18n::ids::UI_LABEL_PADDING_TOP,
                padding.top,
            ),
            (
                ControlId::PaddingRight,
                tessera_i18n::ids::UI_LABEL_PADDING_RIGHT,
                padding.right,
            ),
            (
                ControlId::PaddingBottom,
                tessera_i18n::ids::UI_LABEL_PADDING_BOTTOM,
                padding.bottom,
            ),
            (
                ControlId::PaddingLeft,
                tessera_i18n::ids::UI_LABEL_PADDING_LEFT,
                padding.left,
            ),
        ]
        .into_iter()
        .map(|(id, label_id, value)| {
            SectionControlDescriptor::plain(
                localizer,
                id.id(),
                ControlKind::Slider,
                true,
                label_id,
                value.to_string(),
            )
            .with_unit(length_unit_message_on(self.model.preferences.general.terms))
        })
        .collect()
    }

    /// Usable area: whether windows may use the space the panels reserve.
    fn usable_area_controls(&self, localizer: &Localizer) -> Vec<SectionControlDescriptor> {
        vec![toggle_row(
            localizer,
            ControlId::IgnoreMenuBar.id(),
            (
                usable_area_label_id_on(
                    self.model.preferences.general.usable_area_copy,
                    self.model.preferences.general.terms,
                ),
                usable_area_tooltip_id_on(self.model.preferences.general.terms),
            ),
            self.model.preferences.general.ignore_menu_bar,
        )]
    }

    /// Window decorations: the two options as radios (only the second one carries a help
    /// line), with a note per reason some tiled windows keep their
    /// decorations. Called only while the adapter can hide them
    /// (`GeneralPaneModel::title_bars_offered`); otherwise the section is not shown.
    fn decorations_controls(&self, localizer: &Localizer) -> Vec<SectionControlDescriptor> {
        let general = &self.model.preferences.general;
        let DecorationsSupport::Supported { refusals } = &general.decorations_support else {
            return Vec::new();
        };
        let choice = SectionControlDescriptor::plain(
            localizer,
            ControlId::Look.id(),
            ControlKind::Radio,
            true,
            tessera_i18n::ids::UI_LABEL_WINDOW_DECORATIONS,
            localizer.text(window_decorations_message_id(general.window_decorations).as_str()),
        )
        .with_options(
            WINDOW_DECORATIONS_CHOICES
                .iter()
                .map(|decorations| {
                    let label_id = window_decorations_message_id(*decorations);
                    match decorations {
                        WindowDecorations::Keep => ControlOption::plain(localizer, label_id),
                        WindowDecorations::HideTiled => ControlOption::explained(
                            localizer,
                            (
                                label_id,
                                tessera_i18n::ids::UI_WINDOW_DECORATIONS_HIDE_TILED_HELP,
                            ),
                        ),
                    }
                })
                .collect(),
        );
        let reasons = refusals.iter().enumerate().map(|(index, refusal)| {
            SectionControlDescriptor::note(
                &format!("spacing.window-decorations-refused.{index}"),
                None,
                refusal.clone(),
            )
        });

        std::iter::once(choice).chain(reasons).collect()
    }
}

/// The catalog id of the group that holds the distance at the screen edges.
pub(crate) const SCREEN_EDGES: tessera_i18n::Message =
    tessera_i18n::ids::UI_SECTION_SPACING_SCREEN_EDGES;
