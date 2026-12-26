// SPDX-License-Identifier: GPL-3.0-or-later
//! What the sidebar, the search and the header of the window read: the shell tree and the
//! navigation tables of `tessera-ui`, over the session's model as it is now. The decisions
//! are the core's; this module only reads them into the words and numbers Qt shows.

use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::pages::shell::{ShellOptions, section_badges, shell_with};
use tessera_ui::preferences::sections::page_description_id;
use tessera_ui::toolkit::component::{HeadingLevel, Level, NodeKind, Tree};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::{LayoutSpec, SizeRule, container_hints};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::{SectionId, build_search_index};
use tessera_ui_platform_freedesktop::icon_dir::registered_icon_file;

/// The panel viewport surrounds the finished page. Its Flickable scrolls
/// with the page, including the inset around the first and last row. A node `whole` answers for
/// is drawn by an item that places its own parts, so it is a leaf as tall as that item. The picture
/// of a row is as tall as the realization draws it.
pub fn panel_tree(page: Tree, drawn: &DrawnValues, whole: impl Fn(&str) -> bool) -> Option<Tree> {
    use tessera_ui::toolkit::component::TreeNode;
    use tessera_ui::toolkit::id::{NodeId, Surface};

    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    fn as_drawn(node: &mut TreeNode, drawn: &DrawnValues, whole: &impl Fn(&str) -> bool) {
        if let Some(diagram) = &mut node.diagram {
            diagram.height = drawn.diagram.height;
        }
        if whole(&node.id.to_string()) {
            node.children.clear();
            if node.kind == NodeKind::ListRow
                && node.layout.size == SizeRule::AtLeast(Measure::MinRowHeight)
            {
                node.layout.size = SizeRule::Intrinsic;
            }
            node.layout = LayoutSpec {
                min_height: None,
                ..node.layout
            };
        }
        for child in &mut node.children {
            as_drawn(child, drawn, whole);
        }
    }

    let mut root = page.root().clone();
    // The window draws the head of the page above this panel, and the panel the suggestion in it
    // or, in the compact form, the buttons of the page.
    for head in &mut root.children {
        if head.id.name() != Some("page-head") {
            continue;
        }
        let band = head
            .children
            .iter()
            .position(|part| part.id.key("banner") == Some("layout-suggestion"))
            .map(|at| head.children.remove(at));
        if band.is_some() || whole(&head.id.to_string()) {
            *head = TreeNode::new(head.id.clone(), NodeKind::Group).with_children(band);
        }
    }
    // What a panel draws beside the nodes of the core: what the last input said, at the top of the
    // page, and the rule editor, under the test of the rules.
    for (name, above) in [("said", "page-head"), ("editor", "test")] {
        let id = root.id.child(name);
        if whole(&id.to_string()) {
            let at = root
                .children
                .iter()
                .position(|part| part.id.name() == Some(above))
                .map_or(0, |at| at + 1);
            root.children.insert(at, TreeNode::new(id, NodeKind::Group));
        }
    }
    as_drawn(&mut root, drawn, &whole);
    // The outer ScrollView contains the whole page, including its padding.
    let viewport = LayoutSpec {
        scrolls: true,
        ..LayoutSpec::of(NodeKind::Page)
    };
    let panel = TreeNode::new(content, NodeKind::Page).with_layout(viewport);
    Tree::new(panel.with_child(root)).ok()
}

/// One row of the sidebar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NavEntry {
    pub section: SectionId,
    /// The navigation group the row is listed under.
    pub group: String,
    pub title: String,
    /// The compact chooser label and the row's accessible name: the title, like the shell
    /// tree's compact choice.
    pub choice: String,
    /// The one-line explanation of the page.
    pub description: String,
    /// The theme icon of the section: a standard one or one the application ships.
    pub icon: String,
    /// The text of the badge at the end of the row; empty when the row has none.
    pub badge: String,
    /// The level the badge is drawn in; `None` when the row has none.
    pub badge_level: Option<Level>,
    /// What a screen reader says for the badge; empty for none.
    pub badge_spoken: String,
}

/// One answer of the search: the position of the section in [`nav`], the control and the
/// title of the section beside its label.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Hit {
    pub page: usize,
    /// The section the control is in; the core words what a screen reader is told from it.
    pub section: SectionId,
    pub label: String,
    pub section_title: String,
    /// The anchor of the control the reader is taken to.
    pub anchor: String,
}

/// The sections the sidebar lists, in navigation order.
#[must_use]
pub fn sections(model: &PreferencesModel) -> Vec<SectionId> {
    SectionId::all()
        .iter()
        .copied()
        .filter(|section| section.offered(model))
        .collect()
}

/// What Qt loads the icon of `section` from: the file of an icon that an extension registered,
/// else the name in the icon theme. KDE's icon loader reads no theme path of Qt, and before the
/// fallback paths it cuts the name at each `-`: `app.tesseratiling.Tessera-sync-symbolic` gives the
/// application icon.
#[must_use]
pub fn section_icon(section: SectionId) -> String {
    let name = section.icon_name();
    registered_icon_file(name).map_or_else(
        || name.to_owned(),
        |file| file.to_string_lossy().into_owned(),
    )
}

/// The rows of the sidebar.
#[must_use]
pub fn nav(model: &PreferencesModel, localizer: &Localizer) -> Vec<NavEntry> {
    let badges = section_badges(model);
    sections(model)
        .into_iter()
        .map(|section| {
            let title = section.title(localizer);
            let choice = title.clone();
            NavEntry {
                section,
                group: section.group().title(localizer),
                title,
                choice,
                description: localizer.text(page_description_id(section, model).as_str()),
                icon: section_icon(section),
                badge: badges
                    .get(&section)
                    .map_or_else(String::new, |badge| badge.text.resolve(localizer)),
                badge_level: badges.get(&section).map(|badge| badge.level),
                badge_spoken: badges
                    .get(&section)
                    .map_or_else(String::new, |badge| badge.spoken.resolve(localizer)),
            }
        })
        .collect()
}

/// The position in [`nav`] of the section the window opens on: the one the model names.
#[must_use]
pub fn initial(model: &PreferencesModel) -> usize {
    sections(model)
        .iter()
        .position(|section| *section == model.active_tab)
        .unwrap_or(0)
}

/// The controls whose label or synonyms match `query`, best first.
#[must_use]
pub fn search(model: &PreferencesModel, localizer: &Localizer, query: &str) -> Vec<Hit> {
    let shown = sections(model);
    build_search_index(localizer)
        .offered(model)
        .search(query)
        .into_iter()
        .filter_map(|found| {
            let page = shown
                .iter()
                .position(|section| *section == found.entry.section)?;
            Some(Hit {
                page,
                section: found.entry.section,
                label: found.entry.label,
                section_title: found.entry.section.title(localizer),
                anchor: found.entry.anchor,
            })
        })
        .collect()
}

/// The shell tree of the window for the session `model` says.
fn tree(model: &PreferencesModel) -> Tree {
    shell_with(
        |_| true,
        SectionId::all()[0],
        Some(model.tiling_enabled),
        &ShellOptions {
            pause_reason: model.pause_reason(),
            waiting_for_answer: model.welcome.is_some(),
            integration_reason: model.debug.integration_reason(),
            ..ShellOptions::default()
        },
    )
}

/// The line beside the header's switch, in the shell's wording.
#[must_use]
pub fn tiling_state_text(model: &PreferencesModel, localizer: &Localizer) -> String {
    let tree = tree(model);
    tree.nodes()
        .find(|node| node.kind == NodeKind::Header)
        .and_then(|header| header.children.iter().find(|n| n.kind == NodeKind::Info))
        .and_then(|line| line.text.as_ref())
        .map_or_else(String::new, |text| text.resolve(localizer))
}

/// Whether the header packs its switch at the end of the line, as the header node declares.
#[must_use]
pub fn header_trail(model: &PreferencesModel) -> bool {
    tree(model)
        .nodes()
        .find(|node| node.kind == NodeKind::Header)
        .is_some_and(|header| container_hints(header, false, &DrawnValues::DEFAULT).trail)
}

/// The level the shell declares for the title of the page; 1 when it declares none.
#[must_use]
pub fn page_heading_level(model: &PreferencesModel) -> i32 {
    tree(model)
        .nodes()
        .find(|node| node.kind == NodeKind::Header && node.heading.is_some())
        .and_then(|header| header.heading)
        .map_or(1, |level| match level {
            HeadingLevel::One => 1,
            HeadingLevel::Two => 2,
            HeadingLevel::Three => 3,
        })
}

/// The name of the search field and its placeholder, as the shell declares them.
#[must_use]
pub fn search_texts(model: &PreferencesModel, localizer: &Localizer) -> (String, String) {
    let placeholder = tree(model)
        .nodes()
        .find(|node| node.kind == NodeKind::Search)
        .and_then(|search| search.text.as_ref())
        .map_or_else(String::new, |text| text.resolve(localizer));
    (localizer.text("ui-nav-search-label"), placeholder)
}

/// The cells of the Layouts split (`tessera_ui::toolkit::layout::split_cells`) as JSON.
pub(crate) fn split_cells_json(stacked: bool) -> String {
    let cells = tessera_ui::toolkit::layout::split_cells(stacked);
    let cell = |cell: tessera_ui::toolkit::layout::SplitCell| serde_json::json!({ "row": cell.row, "column": cell.column });
    serde_json::json!({
        "columns": cells.columns,
        "maxWidth": cells.max_width,
        "title": cell(cells.title),
        "gallery": cell(cells.gallery),
        "hint": cell(cells.hint),
        "detail": cell(cells.detail),
    })
    .to_string()
}

/// The columns of the Areas board at the preferences window `width` for `cards` cards.
pub(crate) fn board_columns_at(width: i32, cards: i32) -> i32 {
    use tessera_ui::preferences::pages::areas::board_layout;
    use tessera_ui::toolkit::layout::{Size, WindowSpec};

    let size = Size {
        width: u32::try_from(width).unwrap_or(0),
        height: 0,
    };
    let board = board_layout(
        WindowSpec::PREFERENCES.viewport(size),
        usize::try_from(cards).unwrap_or(0),
    );
    i32::try_from(board.columns).unwrap_or(i32::MAX)
}

/// The columns of a grid at `width`; a negative measure or card count lays out like zero.
pub(crate) fn grid_columns_at(
    width: i32,
    gap: i32,
    minimum: i32,
    max_columns: u32,
    cards: i32,
) -> i32 {
    let measure = |value: i32| u32::try_from(value).unwrap_or(0);
    let columns = tessera_ui::toolkit::layout::grid_columns(
        measure(width),
        measure(gap),
        measure(minimum),
        max_columns,
        usize::try_from(cards).unwrap_or(0),
    );
    i32::try_from(columns).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model(localizer: &Localizer) -> PreferencesModel {
        PreferencesModel::new(localizer)
    }

    #[test]
    fn the_suggestion_in_the_page_head_keeps_its_place_in_the_panel() {
        use tessera_ui::toolkit::component::TreeNode;
        use tessera_ui::toolkit::id::{NodeId, Surface};

        let page = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
            .child("page");
        let head = page.child("page-head");
        let band = head.keyed("banner", "layout-suggestion");
        let node = |id: &NodeId| TreeNode::new(id.clone(), NodeKind::Group);
        let tree = Tree::new(
            node(&page).with_child(
                node(&head)
                    .with_child(node(&head.child("title")))
                    .with_child(node(&band)),
            ),
        )
        .unwrap();

        let panel = panel_tree(tree, &DrawnValues::DEFAULT, |_| false).expect("a panel");

        assert!(panel.get(&band).is_some());
        assert!(panel.get(&head.child("title")).is_none());
    }

    #[test]
    fn the_page_head_has_room_in_the_panel_that_draws_its_button() {
        let localizer = Localizer::with_locale("en");
        let content =
            tessera_ui::toolkit::id::NodeId::root(tessera_ui::toolkit::id::Surface::Preferences)
                .child("window")
                .child("content");
        let page = content.child("page");
        let head = page.child("page-head");
        let button = head.child("line").child("new");
        let node = |id: &tessera_ui::toolkit::id::NodeId| {
            tessera_ui::toolkit::component::TreeNode::new(id.clone(), NodeKind::Group)
        };
        let action =
            tessera_ui::toolkit::component::TreeNode::new(button.clone(), NodeKind::Button);
        let tree = Tree::new(tessera_ui::preferences::pages::shell::headed(
            node(&page),
            SectionId::Rules,
            &model(&localizer),
            Some(action),
        ))
        .unwrap();
        let id = head.to_string();

        let drawn = panel_tree(tree.clone(), &DrawnValues::DEFAULT, |part| part == id);
        let drawn = drawn.expect("a panel");
        assert!(!drawn.get(&head).expect("the head").layout.page_head);
        assert!(drawn.get(&button).is_none());
        let beside_the_title = panel_tree(tree, &DrawnValues::DEFAULT, |_| false);
        let beside_the_title = beside_the_title.expect("a panel");
        assert!(
            beside_the_title
                .get(&head)
                .expect("the head")
                .layout
                .page_head
        );
    }

    #[test]
    fn the_page_title_is_a_first_level_heading_of_the_shell_tree() {
        let localizer = Localizer::with_locale("en");
        assert_eq!(page_heading_level(&model(&localizer)), 1);
    }

    #[test]
    fn the_header_says_whether_windows_are_organized_and_packs_its_switch_at_the_end() {
        let localizer = Localizer::with_locale("en");
        let model = model(&localizer);
        assert!(!tiling_state_text(&model, &localizer).is_empty());
        assert!(header_trail(&model));
    }

    #[test]
    fn a_hit_names_the_position_and_the_title_of_its_section() {
        let localizer = Localizer::with_locale("en");
        let model = model(&localizer);
        let sections = sections(&model);
        let hits = search(&model, &localizer, "layout");
        assert!(!hits.is_empty());
        for hit in hits {
            assert_eq!(hit.section, sections[hit.page]);
            assert_eq!(hit.section_title, hit.section.title(&localizer));
        }
    }
}

#[cfg(test)]
mod columns {
    use super::{board_columns_at, grid_columns_at};

    #[test]
    fn a_negative_width_or_card_count_lays_out_like_zero() {
        assert_eq!(board_columns_at(-5, 2), board_columns_at(0, 2));
        assert_eq!(board_columns_at(1120, -1), board_columns_at(1120, 0));
    }

    #[test]
    fn a_wide_window_lays_out_no_fewer_columns_than_a_narrow_one() {
        assert!(board_columns_at(1120, 4) >= board_columns_at(430, 4));
    }

    #[test]
    fn a_negative_grid_measure_or_card_count_lays_out_like_zero() {
        assert_eq!(
            grid_columns_at(-5, 8, 100, 4, 2),
            grid_columns_at(0, 8, 100, 4, 2)
        );
        assert_eq!(
            grid_columns_at(900, -8, -100, 4, -1),
            grid_columns_at(900, 0, 0, 4, 0)
        );
    }

    #[test]
    fn a_grid_counts_the_columns_the_core_counts() {
        assert_eq!(grid_columns_at(900, 8, 292, 4, 6), 3);
        assert_eq!(grid_columns_at(900, 8, 292, u32::MAX, 2), 2);
    }
}

#[cfg(test)]
#[test]
fn pro_pages_follow_the_license_in_an_open_window() {
    use tessera_ui_test_support::test_support::extension::navigation_fixture::{register, update};
    let _pages = register();
    let words = tessera_i18n::Localizer::with_locale("en");
    let mut model = tessera_ui::PreferencesModel::new(&words);

    for active in [false, true, false, true] {
        let expected = update(&mut model, active);
        for (section, visible) in expected {
            assert_eq!(
                nav(&model, &words)
                    .iter()
                    .any(|row| row.section == section && !row.choice.is_empty()),
                visible
            );
            assert_eq!(
                search(&model, &words, &section.title(&words))
                    .iter()
                    .any(|hit| hit.section == section),
                visible
            );
        }
    }
}

#[cfg(test)]
#[test]
fn losing_sync_focuses_activate_without_presenting_the_window() {
    let mut host = crate::preferences::QtHost::default();
    let row = tessera_ui_test_support::test_support::extension::navigation_fixture::background_loss(
        &mut host,
    );
    assert_eq!(host.focused(), Some(&row));
    assert!(!host.visible());
}
