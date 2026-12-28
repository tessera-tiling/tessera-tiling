// SPDX-License-Identifier: GPL-3.0-or-later
//! Search presentation decisions over native observations, independent of the controls that apply them.

use tessera_i18n::Localizer;

use crate::toolkit::names::{Color, Measure, Spacing, Text};

/// What a change to the search index does to the popup.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SearchPopupUpdate {
    Keep,
    Refresh,
    Hide,
}

/// The name yields first to its section label in a search hit row.
pub struct SearchHitRow;

#[cfg(test)]
mod tests {
    use super::SearchHitRow;
    use crate::wcag::{contrast_ratio, readable};

    #[test]
    fn search_section_ink_remains_readable_on_popup_ground() {
        for (ground, ink) in [([255; 3], [180; 3]), ([0; 3], [90; 3])] {
            for (high, minimum) in [(false, 4.5), (true, 7.0)] {
                let resolved = readable(SearchHitRow::SECTION_INK, ink, &[ground], high);
                let ratio = contrast_ratio(resolved.map(f64::from), ground.map(f64::from));
                assert!(ratio >= minimum, "{ground:?}, high={high}: {ratio}");
            }
        }
    }

    #[test]
    fn search_section_keeps_readable_native_ink() {
        for (ground, ink) in [([255; 3], [50; 3]), ([0; 3], [200; 3])] {
            for high in [false, true] {
                assert_eq!(
                    readable(SearchHitRow::SECTION_INK, ink, &[ground], high),
                    ink
                );
            }
        }
    }
}

impl SearchHitRow {
    pub const NAME_TEXT: Text = Text::Body;
    pub const SECTION_TEXT: Text = Text::Caption;
    pub const SECTION_INK: Color = Color::SecondaryText;
    pub const HEIGHT: Measure = Measure::ControlHeight;
    pub const INSET: Spacing = Spacing::TextInset;
    pub const LABEL_GAP: Spacing = Spacing::RowPadH;
    pub const NAME_RESISTANCE: Measure = Measure::RowTextCompressionResistance;

    pub fn accessible_name(label: &str, section: &str) -> String {
        format!("{label}, {section}")
    }
}

/// Shared decisions for the visible search surfaces.
pub struct SearchPresentation;

impl SearchPresentation {
    pub fn step(marked: i32, count: i32, forward: bool) -> i32 {
        if count <= 0 {
            return -1;
        }
        if forward {
            marked.saturating_add(1).min(count - 1)
        } else {
            marked.saturating_sub(1).max(0)
        }
    }

    pub const fn update_popup(visible: bool, focused: bool, compact: bool) -> SearchPopupUpdate {
        if !visible {
            SearchPopupUpdate::Keep
        } else if focused || compact {
            SearchPopupUpdate::Hide
        } else {
            SearchPopupUpdate::Refresh
        }
    }

    /// Collapsed navigation opens as an overlay to expose the search field.
    pub fn open_sidebar(collapsed: Option<bool>) -> bool {
        collapsed.unwrap_or_default()
    }

    /// Close the collapsed sidebar on entry to the content or a page switch only if it was opened for search.
    pub const fn close_sidebar(opened_for_search: bool, collapsed: bool, shown: bool) -> bool {
        opened_for_search && collapsed && shown
    }

    pub fn no_results(localizer: &Localizer) -> String {
        format!(
            "{} {}",
            localizer.text("ui-nav-search-no-results"),
            localizer.text("ui-nav-search-no-results-hint")
        )
    }

    pub const POPUP_HEIGHT_METRICS: (Measure, Measure) =
        (Measure::SearchResultRows, Measure::MinRowHeight);
    pub const POPUP_WIDTH_METRIC: Measure = Measure::PopupMaxWidth;

    pub const fn popup_height(rows: i32, row_height: i32) -> i32 {
        rows * row_height
    }

    pub fn popup_width(max_width: i32, window: i32, field_offset: i32) -> i32 {
        max_width.min(window - 2 * field_offset)
    }

    pub fn badge_name(title: &str, spoken: &str) -> String {
        format!("{title} — {spoken}")
    }

    /// The first exact match is treated as a marked result, not as an edit of the query.
    pub fn marked<T>(hits: &[T], text: &str, label: impl Fn(&T) -> &str) -> Option<usize> {
        hits.iter().position(|hit| label(hit) == text)
    }

    pub fn edits_query(current: &str, text: &str, marked: Option<usize>) -> bool {
        marked.is_none() && current != text
    }

    pub fn capsule_geometry(gap: u32, text_percent: u32) -> (f64, f64) {
        (2.0 * f64::from(gap), 14.0 * f64::from(text_percent) / 100.0)
    }

    pub const fn overlay_hint(query: &str) -> bool {
        query.is_empty()
    }

    pub fn suggestion(label: &str, section: &str) -> String {
        format!("{label} · {section}")
    }
}
