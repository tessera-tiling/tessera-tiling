// SPDX-License-Identifier: GPL-3.0-or-later
//! The page shell the WinUI window draws from the core's navigation tree.
//!
//! Every value here is read from `tessera_ui::preferences::navigation`: the
//! section table declares the title, the description, the group and the rows
//! of each page. This module only extracts them; it decides nothing.

use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::{
    NavGroup, NavRow, SectionAnchors, SectionDescriptor, SectionId, navigation_rows,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::{ShortcutAction, ShortcutActionExt};
use tessera_ui_tables::windows::Win32Translation;

/// One row of a page: the catalog id of its label and the localized text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RowShell {
    pub label_id: tessera_i18n::Message,
    pub label: String,
}

/// The page content a section declares: title, description, groups and rows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PageShell {
    pub title: String,
    pub description: String,
    pub rows: Vec<RowShell>,
}

/// One navigation entry: the slug that tags the item, its localized label and its icon.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NavEntry {
    pub slug: &'static str,
    pub label: String,
    pub glyph: &'static str,
    pub group: NavGroup,
}

/// Every navigation entry, in display order: the core sections and those extensions register.
pub fn navigation_entries(localizer: &Localizer, model: &PreferencesModel) -> Vec<NavEntry> {
    SectionId::all()
        .iter()
        .copied()
        .filter(|id| id.offered(model))
        .map(|id| {
            let section = id.descriptor();
            NavEntry {
                slug: section.slug,
                label: section.title_id.text(localizer),
                glyph: nav_glyph(id),
                group: section.group,
            }
        })
        .collect()
}

/// One slot of the NavigationView menu: a group caption or a section entry.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NavSlot<'a> {
    Caption(NavGroup),
    Entry(&'a NavEntry),
}

/// The menu and footer of the NavigationView for `entries`, in the core's navigation rows:
/// the line before the untitled last group is the native split between menu and footer.
pub fn navigation_panes(entries: &[NavEntry]) -> (Vec<NavSlot<'_>>, Vec<&NavEntry>) {
    let offered: Vec<SectionId> = entries
        .iter()
        .filter_map(|entry| SectionId::from_id(entry.slug))
        .collect();
    let mut menu = Vec::with_capacity(entries.len() + 3);
    let mut footer = Vec::new();
    let mut in_footer = false;
    for row in navigation_rows(&offered) {
        match row {
            NavRow::Caption(group) => menu.push(NavSlot::Caption(group)),
            NavRow::Separator => in_footer = true,
            NavRow::Item(section) => {
                if let Some(entry) = entries.iter().find(|entry| entry.slug == section.id()) {
                    if in_footer {
                        footer.push(entry);
                    } else {
                        menu.push(NavSlot::Entry(entry));
                    }
                }
            }
        }
    }
    (menu, footer)
}

/// The line between the menu and the footer (`.nav-sep`), in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneRule {
    pub height: f64,
    /// Left, top, right and bottom margin of the line in the footer slot of the pane.
    pub margin: [f64; 4],
    /// The opacity of the line and its ink, `0x00BBGGRR`.
    pub fill: (u8, u32),
}

/// The line as the footer slot of the pane draws it. The core measures its gaps from the line to
/// the sidebar rows, so what WinUI already keeps between that slot and the rows comes off them.
pub fn pane_rule(drawn: &DrawnValues, dark: bool) -> PaneRule {
    let line = drawn.sidebar_separator;
    let row = f64::from(Win32Translation::NAV_ROW_MARGIN_BLOCK);
    let inset =
        f64::from(Win32Translation::NAV_ROW_MARGIN_INLINE + drawn.sidebar_item.padding.inline);
    PaneRule {
        height: f64::from(line.thickness),
        margin: [
            inset,
            f64::from(line.gap_above) - row,
            inset,
            f64::from(line.gap_below) - row - f64::from(Win32Translation::PANE_FOOTER_GAP),
        ],
        fill: Win32Translation::line(dark),
    }
}

/// The Segoe Fluent Icons glyph of a section's navigation item: one per core section, the
/// registered icon bundle's glyph for a contributed one, else the puzzle piece.
pub fn nav_glyph(section: SectionId) -> &'static str {
    match section {
        SectionId::Application => "\u{E713}",
        SectionId::Session => "\u{E7F4}",
        SectionId::Layouts => "\u{F0E2}",
        SectionId::Rules => "\u{E9E9}",
        SectionId::Spacing => "\u{E790}",
        SectionId::Shortcuts => "\u{E765}",
        SectionId::Mouse => "\u{E962}",
        SectionId::About => "\u{E946}",
        SectionId::Contributed(_) => tessera_ui::extension::registered_icons()
            .icon(section.icon_name())
            .map_or("\u{EA86}", |icon| icon.glyph),
    }
}

/// The page shell of `section`, read from the core's section table, with the description
/// `description_id` the core chose for it.
pub fn page_shell(
    section: SectionId,
    description_id: tessera_i18n::Message,
    localizer: &Localizer,
) -> PageShell {
    let descriptor: &SectionDescriptor = section.descriptor();
    PageShell {
        title: descriptor.title_id.text(localizer),
        description: description_id.text(localizer),
        rows: rows_of(descriptor, localizer),
    }
}

/// The rows a section declares, in display order.
fn rows_of(descriptor: &SectionDescriptor, localizer: &Localizer) -> Vec<RowShell> {
    match descriptor.anchors {
        SectionAnchors::Controls(controls) => controls
            .iter()
            .map(|anchor| RowShell {
                label_id: anchor.label_id,
                label: anchor.label_id.text(localizer),
            })
            .collect(),
        SectionAnchors::Shortcuts { .. } => ShortcutAction::ALL
            .iter()
            .map(|action| RowShell {
                label_id: action.message_id(),
                label: action.message_id().text(localizer),
            })
            .collect(),
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_section_has_its_own_navigation_glyph() {
        let mut glyphs: Vec<&str> = SectionId::all().iter().copied().map(nav_glyph).collect();
        glyphs.sort_unstable();
        glyphs.dedup();
        assert_eq!(glyphs.len(), SectionId::all().len());
    }

    #[test]
    fn the_pane_rule_keeps_the_core_distance_to_the_rows() {
        let mut drawn = DrawnValues::for_design(tessera_ui::provider::Design::Windows);
        let rule = pane_rule(&drawn, false);
        assert_eq!(rule.height, 1.0);
        // 10 px to the row above and 4 px to the row below, less WinUI's own 2 px and 6 px.
        assert_eq!(rule.margin, [14.0, 8.0, 14.0, -2.0]);
        // `--line`: `#00000017` and `#ffffff17`.
        assert_eq!(rule.fill, (0x17, 0x0000_0000));
        assert_eq!(pane_rule(&drawn, true).fill, (0x17, 0x00ff_ffff));

        drawn.sidebar_separator.thickness = 3;
        drawn.sidebar_separator.gap_above += 5;
        drawn.sidebar_separator.gap_below += 7;
        drawn.sidebar_item.padding.inline += 1;
        let moved = pane_rule(&drawn, false);
        assert_eq!(moved.height, 3.0);
        assert_eq!(moved.margin, [15.0, 13.0, 15.0, 5.0]);
    }

    #[test]
    fn a_contributed_section_shows_its_registered_glyph() {
        use tessera_ui_test_support::test_support::extension::{
            FAKE_ICONS, FAKE_SECTION, FAKE_SECTIONS,
        };

        tessera_ui::register_sections(&FAKE_SECTIONS).expect("the fake slug is free");
        assert_eq!(nav_glyph(FAKE_SECTION), "\u{EA86}");
        tessera_ui::extension::register_icons(FAKE_ICONS).expect("the icons register once");
        assert_eq!(nav_glyph(FAKE_SECTION), FAKE_ICONS.icons[0].glyph);
    }
}
