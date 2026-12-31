// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::toolkit::component::Look;

use super::*;

/// The page whose session names the modifier keys with `names`, with the filter `filter` and the
/// search `query`.
fn page_on(names: ModifierNames, filter: ShortcutFilter, query: &str) -> TreeNode {
    let mut model = model();
    model.general.terms.modifier_names = names;
    page(
        &content(),
        &model,
        &rows_of(&model),
        &state_of(filter, query),
    )
}

const EVERY_NAMING: [ModifierNames; 3] = [
    ModifierNames::Super,
    ModifierNames::Glyphs,
    ModifierNames::Win,
];

fn has_frame(frames: &[Frame], id: &NodeId) -> bool {
    frames.iter().any(|frame| frame.id == *id)
}

#[test]
fn the_filters_are_one_segmented_control_on_every_platform() {
    for platform in EVERY_NAMING {
        let page = page_on(platform, ShortcutFilter::Primary, "");
        let filters = node_in(&page, &page_id().child("filter-row").child("filters"))
            .expect("the page has filters");
        assert_eq!(filters.look, Look::Segmented, "{platform:?}");
        assert!(
            filter_chips(&page).len() > 2,
            "{platform:?}: one chip per segment"
        );
        assert!(
            node_in(&page, &page_id().child("filter-line").child("filter-menu")).is_none(),
            "{platform:?}: neutral segmented filter, no platform-specific popup"
        );
    }
}
#[test]
fn the_segments_remain_the_filter_control_in_compact_windows() {
    let page = page_on(ModifierNames::Glyphs, ShortcutFilter::All, "");
    let tree = tree_of(page.clone());
    let filters = page_id().child("filter-row").child("filters");

    assert!(
        has_frame(&compact_frames_of(&tree), &filters),
        "the compact window retains the segmented control"
    );
    assert!(
        node_in(&page, &page_id().child("filter-line").child("filter-menu")).is_none(),
        "the page does not build a platform-specific popup"
    );
}

#[test]
fn searching_keeps_the_filter_control_without_a_selection() {
    let page = page_on(ModifierNames::Glyphs, ShortcutFilter::All, "focus");
    let filters = node_in(&page, &page_id().child("filter-row").child("filters"))
        .expect("the page keeps the segmented filter");
    assert!(
        filters
            .children
            .iter()
            .all(|chip| chip.state != NodeState::Checked(true)),
        "search results do not claim a selected filter"
    );
}

#[test]
fn every_platform_uses_the_same_compact_filter_control() {
    for platform in EVERY_NAMING {
        let page = page_on(platform, ShortcutFilter::Primary, "");
        let filters = page_id().child("filter-row").child("filters");
        assert!(
            has_frame(&compact_frames_of(&tree_of(page)), &filters),
            "{platform:?}"
        );
    }
}

#[test]
fn the_list_and_the_bases_are_cards_and_the_base_keys_are_captioned_check_boxes() {
    let page = page_on(ModifierNames::Glyphs, ShortcutFilter::Primary, "");
    let list = node_in(&page, &page_id().child("list")).expect("the page has the card");
    assert_eq!(list.look, Look::RowList, "list");
    let bases = node_in(&page, &page_id().child("bases")).expect("the page has the fold");
    assert_eq!(bases.look, Look::Carded, "bases");
    let key = node_in(
        &page,
        &page_id()
            .child("bases")
            .keyed("group", "1")
            .child("keys")
            .keyed("key", "control"),
    )
    .expect("the first base has the Control key");
    assert_eq!(key.look, Look::CaptionedCheckbox);
}

/// `.sc-filter`: the search field and tabs share one wrapping line in wide and compact windows.
#[test]
fn the_search_and_the_tabs_share_one_wrapping_filter_row() {
    use tessera_ui::toolkit::layout::{SizeRule, wraps};
    use tessera_ui::toolkit::names::Measure;

    for platform in EVERY_NAMING {
        let page = page_on(platform, ShortcutFilter::Primary, "");
        let row = node_in(&page, &page_id().child("filter-row")).expect("the filter row");
        let ids: Vec<NodeId> = row.children.iter().map(|child| child.id.clone()).collect();
        assert_eq!(
            ids,
            [
                page_id().child("filter-row").child("search"),
                page_id().child("filter-row").child("filters"),
            ],
            "{platform:?}"
        );
        for compact in [false, true] {
            assert!(
                wraps(&row.layout, compact),
                "{platform:?} compact={compact}"
            );
        }
        let search = &row.children[0];
        assert_eq!(search.layout.size, SizeRule::Fill);
        assert_eq!(search.layout.min_width, Some(Measure::FilterFieldMinWidth));
        // Nothing of the page stands between the head and the row but the row itself.
        assert!(node_in(&page, &page_id().child("search")).is_none());
        assert!(node_in(&page, &page_id().child("filters")).is_none());
    }

    // A search with text adds the clear button to the row, between the field and the tabs.
    let model = model();
    let page = page(
        &content(),
        &model,
        &rows_of(&model),
        &state_of(ShortcutFilter::All, "layout"),
    );
    let row = node_in(&page, &page_id().child("filter-row")).expect("the filter row");
    let ids: Vec<NodeId> = row.children.iter().map(|child| child.id.clone()).collect();
    assert_eq!(
        ids,
        [
            page_id().child("filter-row").child("search"),
            page_id().child("filter-row").child("clear"),
            page_id().child("filter-row").child("filters"),
        ]
    );
}

/// `.sc-filter input { min-width: 180px }`: the tabs share the line of the search field while the
/// field keeps its least width beside them, and go under it when one pixel is missing.
#[test]
fn the_tabs_leave_the_line_when_the_search_field_would_be_under_its_least_width() {
    use tessera_ui::toolkit::names::{Measure, Spacing};

    let tree = tree_of(page_on(ModifierNames::Super, ShortcutFilter::Primary, ""));
    let row = page_id().child("filter-row");
    let places = |width| {
        let viewport = Viewport {
            size: Size {
                width,
                height: WINDOW_HEIGHT,
            },
            compact: false,
        };
        let frames = frames_in(&tree, viewport, &Table);
        [row.clone(), row.child("search"), row.child("filters")].map(|id| rect_of(&frames, &id))
    };
    let [line, _, tabs] = places(2000);
    let least = Table.metric(Measure::FilterFieldMinWidth);
    let fits = 2000 - line.width + least + Table.spacing(Spacing::OptionColumn) + tabs.width;

    let [line, search, tabs] = places(fits);
    assert_eq!((least, search.width), (180, 180));
    assert_eq!(tabs.x + tabs.width, line.x + line.width);
    assert!(tabs.y < search.y + search.height, "{search:?} {tabs:?}");

    let [line, search, tabs] = places(fits - 1);
    assert_eq!(search.width, line.width);
    assert!(tabs.y >= search.y + search.height, "{search:?} {tabs:?}");
}

/// `.sc-filter { gap: 8px }` on every system: the tabs stand 8 px from the search field, beside it
/// and under it.
#[rstest::rstest]
#[case::gnome_hig(&tessera_ui_tables::gtk::GnomeHig)]
#[case::libadwaita(&tessera_ui_tables::adwaita::Libadwaita)]
#[case::xfce_greybird(&tessera_ui_tables::gtk::XfceGreybird)]
#[case::qt(&tessera_ui_tables::qt::QtTable::REFERENCE)]
#[case::appkit(&tessera_ui_tables::macos::AppKitTable)]
#[case::win32(&tessera_ui_tables::windows::Win32Translation)]
#[case::iced(&tessera_ui_tables::iced::IcedTable)]
fn the_tabs_stand_8_px_from_the_search_field(#[case] table: &impl TranslationTable) {
    let tree = tree_of(page_on(ModifierNames::Super, ShortcutFilter::Primary, ""));
    let row = page_id().child("filter-row");
    let places = |width| {
        let viewport = Viewport {
            size: Size {
                width,
                height: WINDOW_HEIGHT,
            },
            compact: false,
        };
        let frames = frames_in(&tree, viewport, table);
        ["search", "filters"].map(|part| rect_of(&frames, &row.child(part)))
    };
    let [search, tabs] = places(2000);
    assert_eq!(tabs.x - (search.x + search.width), 8, "beside the field");
    let [search, tabs] = places(400);
    assert_eq!(tabs.y - (search.y + search.height), 8, "under the field");
}
