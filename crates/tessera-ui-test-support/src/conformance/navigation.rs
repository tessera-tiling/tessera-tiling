// SPDX-License-Identifier: GPL-3.0-or-later
//! The navigation rows a provider realizes are the core's `navigation_rows`: the same
//! captions, items and line, in the same order. A provider keeps no caption or line policy.

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{NavRow, SectionId, navigation_rows};

/// One row of the navigation as the provider drew it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RealizedNavRow {
    /// A group caption, with the text it shows.
    Caption(String),
    /// The item of a section.
    Item(SectionId),
    /// The decorative line between groups.
    Separator,
}

/// Panics unless `realized` is the core's rows for the `offered` sections, with each caption
/// showing its group's title in `localizer`.
pub fn assert_navigation_rows_match(
    offered: &[SectionId],
    localizer: &Localizer,
    realized: &[RealizedNavRow],
) {
    let expected: Vec<RealizedNavRow> = navigation_rows(offered)
        .into_iter()
        .map(|row| match row {
            NavRow::Caption(group) => RealizedNavRow::Caption(group.title(localizer)),
            NavRow::Item(section) => RealizedNavRow::Item(section),
            NavRow::Separator => RealizedNavRow::Separator,
        })
        .collect();
    crate::assert_eq!(
        realized,
        expected.as_slice(),
        "the provider's navigation rows differ from the core's"
    );
}

/// Check every realized item, including duplicate or unexpectedly selected rows.
pub fn assert_only_selected(
    expected: SectionId,
    rows: impl IntoIterator<Item = (SectionId, bool)>,
) {
    let mut found = 0;
    for (section, selected) in rows {
        crate::assert_eq!(selected, section == expected, "selection of {section:?}");
        found += usize::from(section == expected);
    }
    crate::assert_eq!(found, 1, "occurrences of {expected:?}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui::preferences::navigation::NavGroup;

    #[test]
    fn a_provider_that_drops_the_line_is_caught() {
        let localizer = Localizer::with_locale("en");
        let offered = [SectionId::Application, SectionId::About];
        let mut realized = vec![
            RealizedNavRow::Caption(NavGroup::General.title(&localizer)),
            RealizedNavRow::Item(SectionId::Application),
            RealizedNavRow::Separator,
            RealizedNavRow::Item(SectionId::About),
        ];
        assert_navigation_rows_match(&offered, &localizer, &realized);
        realized.retain(|row| *row != RealizedNavRow::Separator);
        tessera_backend_test_support::expected_panic::expect_refusal(
            "the provider's navigation rows differ from the core's",
            || {
                assert_navigation_rows_match(&offered, &localizer, &realized);
            },
        );
    }
}
