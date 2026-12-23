// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

use tessera_ui::preferences::pages::nav::selector_id;
use tessera_ui::toolkit::layout::{Compact, ShellFrame};

#[test]
fn the_shell_tree_matches_the_golden() {
    let mut out = String::new();
    outline(all_sections().root(), 0, &mut out);
    insta::assert_snapshot!(out);
}

#[test]
fn the_sidebar_lists_the_offered_sections_in_navigation_order() {
    let tree = shell(
        |section| section != SectionId::Mouse,
        SectionId::Application,
        Some(true),
    );
    let list = NodeId::root(Surface::Preferences)
        .child("window")
        .child("sidebar")
        .child("list");
    let items: Vec<NodeId> = tree
        .get(&list)
        .expect("the sidebar list exists")
        .children
        .iter()
        .filter(|child| child.kind == NodeKind::NavItem)
        .map(|child| child.id.clone())
        .collect();
    let expected: Vec<NodeId> = SectionId::all()
        .iter()
        .copied()
        .filter(|section| *section != SectionId::Mouse)
        .map(|section| list.keyed("nav-item", section.id()))
        .collect();
    assert_eq!(items, expected);
}

#[test]
fn the_window_opens_with_the_size_of_the_window_spec() {
    let spec = WindowSpec::PREFERENCES;
    let tree = all_sections();
    let frames = frames_in(&tree, spec.width());
    let window = frame_of(&frames, &tree.root().id).expect("the window has a frame");
    assert_eq!(
        (window.rect.width, window.rect.height),
        (spec.width(), spec.height())
    );
}

#[test]
fn the_normal_form_puts_the_sidebar_under_the_header_down_to_the_window_bottom() {
    let spec = WindowSpec::PREFERENCES;
    let tree = all_sections();
    let frames = frames_in(&tree, spec.width());
    let window = NodeId::root(Surface::Preferences).child("window");
    let header = frame_of(&frames, &window.child("header"))
        .expect("header")
        .rect;
    let sidebar = frame_of(&frames, &window.child("sidebar"))
        .expect("sidebar")
        .rect;
    assert_eq!(
        frame_of(&frames, &window.child("footer")),
        None,
        "the window has no footer"
    );
    assert_eq!((header.x, header.y, header.width), (0, 0, spec.width()));
    assert_eq!(header.height, header_height());
    assert_eq!((sidebar.x, sidebar.width), (0, sidebar_column()));
    assert!(sidebar.y >= header.y + header.height);
    assert_eq!(sidebar.y + sidebar.height, spec.height());
}

#[test]
fn the_sidebar_keeps_its_search_in_place_and_scrolls_the_list_under_it() {
    let tree = all_sections();
    let frames = frames_in(&tree, WindowSpec::PREFERENCES.width());
    let sidebar = NodeId::root(Surface::Preferences)
        .child("window")
        .child("sidebar");
    let (search, list) = (sidebar.child("search"), sidebar.child("list"));
    let held: Vec<&NodeId> = tree
        .get(&sidebar)
        .expect("the sidebar exists")
        .children
        .iter()
        .map(|child| &child.id)
        .collect();
    assert_eq!(held, [&search, &list]);
    assert!(!tree.get(&sidebar).expect("sidebar").layout.scrolls);
    assert!(!tree.get(&search).expect("search").layout.scrolls);
    let list_node = tree.get(&list).expect("list");
    assert_eq!(list_node.kind, NodeKind::List);
    assert!(list_node.layout.scrolls);
    assert_eq!(list_node.layout.lead_frame, Some(ShellFrame::TreeGap));

    let rect = |id: &NodeId| frame_of(&frames, id).expect("a frame").rect;
    let (column, search, list) = (rect(&sidebar), rect(&search), rect(&list));
    assert!(
        list.y >= search.y + search.height,
        "the list starts under the search"
    );
    assert_eq!((list.x, list.width), (search.x, search.width));
    // The list takes all the room the sidebar leaves under the search, down to its inset.
    assert_eq!(
        list.y + list.height,
        column.y + column.height - Table.metric(Measure::SidebarInset)
    );
}

#[test]
fn the_compact_form_hides_the_sidebar_and_shows_the_selector() {
    let spec = WindowSpec::PREFERENCES;
    let tree = all_sections();
    let window = NodeId::root(Surface::Preferences).child("window");
    let sidebar = window.child("sidebar");
    let band = window.child("compact-nav");

    for (width, compact) in [(spec.width(), false), (spec.compact_width(), true)] {
        let frames = frames_in(&tree, width);
        let mut hidden = within(
            tree.get(if compact { &sidebar } else { &band })
                .expect("the hidden node exists"),
        );
        if !compact {
            hidden.extend(within(
                tree.get(&window.child("separator"))
                    .expect("the separator exists"),
            ));
        }
        if compact {
            // The compact bar keeps the switch alone.
            hidden.extend(within(
                tree.get(&window.child("header").child("organization"))
                    .expect("the organization line"),
            ));
        }
        for node in tree.nodes() {
            assert_eq!(
                frame_of(&frames, &node.id).is_none(),
                hidden.contains(&node.id),
                "{} frame presence at {width}px",
                node.id
            );
        }
    }
    let frames = frames_in(&tree, spec.compact_width());
    let header = frame_of(&frames, &window.child("header"))
        .expect("header")
        .rect;
    assert_eq!(header.width, spec.compact_width());
}

/// The compact navigation band (`.nav-compact`): one group holds the caption over the
/// selector, its pad and gap name its height but for the selector's own, and the hairline
/// that sets the band off the page is the separator its divider draws above.
#[test]
fn the_compact_form_groups_the_caption_and_the_selector_over_the_separator() {
    let tree = all_sections();
    let window = NodeId::root(Surface::Preferences).child("window");
    let band_id = window.child("compact-nav");
    let band = tree.get(&band_id).expect("the compact navigation band");
    assert_eq!(band.kind, NodeKind::Group);
    assert_eq!(band.layout.compact, Compact::Only);
    assert_eq!(band.layout.pad, Some(Spacing::Related), "the band's pad");
    assert_eq!(band.layout.gap, Some(Spacing::Tight), "the band's gap");
    let ids: Vec<&NodeId> = band.children.iter().map(|child| &child.id).collect();
    assert_eq!(
        ids,
        [&band_id.child("selector-caption"), &selector_id()],
        "the caption stands over the selector"
    );
    assert_eq!(
        selector_id(),
        window.child("compact-nav").child("selector"),
        "the selector id is the one the navigation answers"
    );
    assert_eq!(
        tree.get(&selector_id())
            .expect("the selector")
            .layout
            .min_height,
        Some(Measure::SearchHeight),
        "the selector's height is the one name the band's height leaves out"
    );
    let separator = tree.get(&window.child("separator")).expect("the separator");
    assert_eq!(separator.kind, NodeKind::Group);
    assert!(separator.layout.divider, "the hairline draws above it");
    assert_eq!(separator.layout.compact, Compact::Only);
    let window_ids: Vec<&NodeId> = tree
        .get(&window)
        .expect("the window")
        .children
        .iter()
        .map(|child| &child.id)
        .collect();
    let under = window_ids
        .iter()
        .position(|id| *id == &band_id)
        .expect("the band is a child of the window");
    assert_eq!(
        window_ids.get(under + 1),
        Some(&&window.child("separator")),
        "the separator stands right under the band"
    );
}

#[test]
fn the_selector_is_a_leaf_choice_that_offers_the_sections_the_sidebar_lists() {
    let tree = shell(
        |section| section != SectionId::Mouse,
        SectionId::Application,
        Some(true),
    );
    let window = NodeId::root(Surface::Preferences).child("window");
    let list = window.child("sidebar").child("list");
    let items: Vec<&TreeNode> = tree
        .get(&list)
        .expect("the sidebar list exists")
        .children
        .iter()
        .filter(|child| child.kind == NodeKind::NavItem)
        .collect();
    let selector = tree.get(&selector_id()).expect("the selector");

    assert_eq!(selector.kind, NodeKind::Choice);
    assert!(selector.children.is_empty(), "the selector is a leaf");
    assert_eq!(items.len(), SectionId::all().len() - 1);
    let option_items: Vec<NodeId> = selector
        .options
        .iter()
        .map(|option| list.keyed("nav-item", option.key.clone()))
        .collect();
    assert_eq!(
        option_items,
        items.iter().map(|item| item.id.clone()).collect::<Vec<_>>()
    );
    let option_texts: Vec<&TextRef> = selector.options.iter().map(|option| &option.text).collect();
    let item_texts: Vec<&TextRef> = items
        .iter()
        .map(|item| item.text.as_ref().expect("an item has a text"))
        .collect();
    assert_eq!(option_texts, item_texts);
}

#[test]
fn the_selector_selects_the_section_shown() {
    let offered = |section: SectionId| section != SectionId::Mouse;
    let listed: Vec<SectionId> = SectionId::all()
        .iter()
        .copied()
        .filter(|s| offered(*s))
        .collect();

    for (place, shown) in listed.iter().enumerate() {
        let tree = shell(offered, *shown, Some(true));
        let selector = tree.get(&selector_id()).expect("the selector");
        assert_eq!(selector.selected, Some(place), "{shown:?}");
        assert_eq!(selector.options[place].key, shown.id());
    }

    let left_out = shell(offered, SectionId::Mouse, Some(true));
    let selector = left_out.get(&selector_id()).expect("the selector");
    assert_eq!(
        selector.selected, None,
        "a section not offered is not listed"
    );
}

#[test]
fn the_normal_form_puts_the_content_band_beside_the_sidebar() {
    let spec = WindowSpec::PREFERENCES;
    let tree = all_sections();
    let frames = frames_in(&tree, spec.width());
    let window = NodeId::root(Surface::Preferences).child("window");
    let content = window.child("content");
    let rect_of = |id: &NodeId| frame_of(&frames, id).expect("frame").rect;
    let (header, sidebar, band) = (
        rect_of(&window.child("header")),
        rect_of(&window.child("sidebar")),
        rect_of(&content),
    );

    // The page column is capped and centred in what the sidebar leaves.
    let beside = sidebar.x + sidebar.width;
    assert!(band.x >= beside);
    assert!(band.x + band.width <= spec.width());
    assert_eq!(band.x - beside, spec.width() - (band.x + band.width));
    assert!(band.y >= header.y + header.height);
    assert_eq!(band.y + band.height, spec.height());
}

/// The prototype column (`.page { max-width: 760px; margin: 0 auto; padding: 22px 28px }`):
/// a page that fits more than its column keeps the 704 px column in the middle of the band.
struct Prototype;

impl TranslationTable for Prototype {
    fn spacing(&self, name: Spacing) -> u32 {
        if name == Spacing::Page {
            28
        } else {
            Table.spacing(name)
        }
    }
    fn control_size(&self, name: ControlSize) -> u32 {
        Table.control_size(name)
    }
    fn text(&self, name: Text) -> u32 {
        Table.text(name)
    }
    fn metric(&self, name: Measure) -> u32 {
        match name {
            Measure::PageColumnMaxWidth => 704,
            _ => Table.metric(name),
        }
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(tessera_ui::toolkit::names::Measure::RuleRowMinHeight)
            + self.metric(tessera_ui::toolkit::names::Measure::Hairline)
    }
    fn one_control(&self, _look: tessera_ui::toolkit::component::Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn page_head_in_list(&self) -> bool {
        true
    }
    fn shell_frame(&self, role: tessera_ui::toolkit::layout::ShellFrame) -> u32 {
        match role {
            tessera_ui::toolkit::layout::ShellFrame::PageBlock => 22,
            tessera_ui::toolkit::layout::ShellFrame::TreeGap => {
                self.spacing(tessera_ui::toolkit::names::Spacing::Tight)
            }
            tessera_ui::toolkit::layout::ShellFrame::SelectorMargin
            | tessera_ui::toolkit::layout::ShellFrame::SelectorHeight => 0,
        }
    }
}

#[test]
fn the_page_column_stands_in_the_middle_of_the_content_band() {
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let group = content.child("page").child("group");
    let mut root = all_sections().root().clone();
    fn find<'a>(node: &'a mut TreeNode, id: &NodeId) -> Option<&'a mut TreeNode> {
        if &node.id == id {
            return Some(node);
        }
        node.children.iter_mut().find_map(|child| find(child, id))
    }
    let page = find(&mut root, &content).expect("the content band");
    page.children.push(
        TreeNode::new(content.child("page"), NodeKind::Group)
            .with_child(TreeNode::new(group.clone(), NodeKind::Group)),
    );
    let tree = Tree::new(root).expect("a valid tree");
    let spec = WindowSpec::PREFERENCES;
    let solved = |width: u32| {
        let viewport = spec.viewport(Size {
            width,
            height: spec.height(),
        });
        let frames = solve(
            &tree,
            &Prototype,
            viewport,
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |_, limit| Size {
                width: limit,
                height: 20,
            },
        );
        (
            frame_of(&frames, &content).expect("band").rect,
            frame_of(&frames, &group).expect("group").rect,
        )
    };
    let (_, wide) = solved(900 + sidebar_column());
    assert_eq!(
        (wide.x - Prototype.metric(Measure::SidebarWidth), wide.width),
        (98, 704),
        "a 900 px band: (900 - 760) / 2 + 28"
    );
    let (_, narrow) = solved(430);
    let (_, opened) = solved(spec.width());
    let sidebar = Prototype.metric(Measure::SidebarWidth);
    let beside = opened.x - sidebar;
    let page = Prototype.spacing(Spacing::Page);
    let area = spec.width() - sidebar;
    let centered = (area - (opened.width + page * 2)) / 2 + page;
    assert_eq!(
        opened.width, 704,
        "a 1120 px window keeps the 704 px column"
    );
    assert_eq!(
        beside, centered,
        "the column is centered in the content area (98 is this rule on a 900 px band)"
    );
    assert_eq!(narrow.x, 14, "430 px: the compact page inset");
}

/// The search field is the first child of the sidebar and, in the wide form, sits above the list.
#[test]
fn the_search_bar_sits_above_the_sidebar_list() {
    let window = NodeId::root(Surface::Preferences).child("window");
    let sidebar = window.child("sidebar");
    let search = sidebar.child("search");
    let list = sidebar.child("list");
    let tree = all_sections();
    let node = tree.get(&sidebar).expect("the sidebar");
    assert_eq!(node.children[0].kind, NodeKind::Search);
    assert!(
        node.children
            .iter()
            .any(|child| child.kind == NodeKind::List)
    );
    let frames = frames_in(&tree, WindowSpec::PREFERENCES.width());
    let search = frame_of(&frames, &search).expect("the search").rect;
    let list = frame_of(&frames, &list).expect("the list").rect;
    assert!(
        search.y + search.height <= list.y,
        "the search sits above the list"
    );
}

/// The page stands a tight gap under its title (`.page-head h2` margin), and the rest of the
/// page stands a page-head gap under the head (`.page-head` margin).
#[test]
fn the_page_head_stands_the_declared_gap_above_the_rest_of_the_page() {
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui::preferences::pages::shell::{headed, page_head_id, page_head_line};
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");

    let page = content.keyed("page", SectionId::Rules.id());
    let body = TreeNode::new(page.child("body"), NodeKind::Group);
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let headed = headed(
        TreeNode::new(page.clone(), NodeKind::Group).with_child(body),
        SectionId::Rules,
        &model,
        None,
    );
    let ids: Vec<&NodeId> = headed.children.iter().map(|child| &child.id).collect();
    assert_eq!(ids, [&page_head_id(&page), &page.child("body")]);
    assert_eq!(headed.children[0].layout.gap, Some(Spacing::Head));
    assert_eq!(headed.children[1].layout.lead, Some(Spacing::Head));
    let head: Vec<&NodeId> = headed.children[0]
        .children
        .iter()
        .map(|child| &child.id)
        .collect();
    assert_eq!(
        head,
        [&page_head_id(&page).child("title"), &page_head_line(&page)]
    );
    assert_eq!(
        headed.children[0].children[1].layout.lead,
        Some(Spacing::Tight)
    );
}

#[test]
fn the_compact_form_puts_the_navigation_band_above_a_content_band_as_wide_as_the_window() {
    let spec = WindowSpec::PREFERENCES;
    let tree = all_sections();
    let frames = frames_in(&tree, spec.compact_width());
    let window = NodeId::root(Surface::Preferences).child("window");
    let rect_of = |id: &NodeId| frame_of(&frames, id).expect("frame").rect;
    let (header, nav_band, separator, band) = (
        rect_of(&window.child("header")),
        rect_of(&window.child("compact-nav")),
        rect_of(&window.child("separator")),
        rect_of(&window.child("content")),
    );

    assert_eq!((nav_band.x, nav_band.width), (0, spec.compact_width()));
    assert!(nav_band.y >= header.y + header.height);
    assert!(separator.y >= nav_band.y + nav_band.height);
    assert!(band.y >= separator.y + separator.height);
    // The page column is capped and centred in the window's width.
    assert!(band.x + band.width <= spec.compact_width());
    assert_eq!(band.x, spec.compact_width() - (band.x + band.width));
}

#[test]
fn the_page_head_names_the_section_shown() {
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui::preferences::pages::shell::{headed, page_head_id};
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let title = |section: SectionId| {
        let page = content.keyed("page", section.id());
        let headed = headed(
            TreeNode::new(page.clone(), NodeKind::Group),
            section,
            &model,
            None,
        );
        let head = headed.children.first().expect("the head");
        assert_eq!(head.id, page_head_id(&page));
        let title = head.children.first().expect("the title");
        assert_eq!(title.id, page_head_id(&page).child("title"));
        title
            .text
            .as_ref()
            .expect("the title has a text")
            .id
            .clone()
    };
    assert_eq!(title(SectionId::Rules), "ui-tab-rules");
    assert_ne!(title(SectionId::Shortcuts), title(SectionId::Rules));
}

#[test]
fn the_header_holds_the_organization_switch() {
    let draft = PreferencesDraft::for_locale("en");
    let localizer = Localizer::with_locale("en");
    for tiling in [true, false] {
        let tree = shell(|_| true, SectionId::Application, Some(tiling));
        let switch = tree
            .get(&window_header().keyed("row", "application.tiling"))
            .expect("the header holds the switch");
        assert_eq!(switch.kind, NodeKind::Switch);
        assert_eq!(
            switch.text.as_ref().map(|text| text.id.as_str()),
            Some("ui-header-tiling-switch")
        );
        assert_eq!(switch.state, NodeState::Checked(tiling));
        assert_eq!(
            control_change(
                switch,
                Edit::Toggle(!tiling),
                &draft.model.preferences,
                &localizer
            ),
            Some(Ok(PreferencesChange::SetTilingEnabled(!tiling)))
        );
        let wording = tree
            .get(&window_header().child("organization"))
            .expect("the header says whether organization is on");
        assert_eq!(wording.kind, NodeKind::Info);
        assert_eq!(
            wording.text.as_ref().map(|text| text.id.as_str()),
            Some(if tiling {
                "ui-header-tiling-on"
            } else {
                "ui-header-tiling-off"
            })
        );
    }
    // A library that still draws its own header switch gets a header without one.
    let own = shell(|_| true, SectionId::Application, None);
    assert!(
        own.get(&window_header())
            .expect("the header")
            .children
            .is_empty()
    );
}

#[test]
fn the_header_declares_title_and_switch_alignment() {
    use tessera_ui::preferences::pages::shell::{ShellOptions, shell_with};
    use tessera_ui::toolkit::layout::Align;

    let header = window_header();
    let switch_id = header.keyed("row", "application.tiling");
    let line_id = header.child("organization");
    let tree = all_sections();
    let node = tree.get(&header).expect("header");
    assert_eq!(node.layout.text_align, Align::Start);
    assert_eq!(node.layout.text_align_compact, Align::Start);
    assert!(node.layout.trail);
    let switch = tree.get(&switch_id).expect("switch");
    assert_eq!(switch.layout.text_align, Align::End);
    assert_eq!(switch.layout.text_align_compact, Align::End);
    assert_eq!(switch.layout.align, Align::Start);

    let centered = shell_with(
        |_| true,
        SectionId::Application,
        Some(true),
        &ShellOptions {
            title_align: Align::Center,
            switch_align: Align::Start,
            ..ShellOptions::default()
        },
    );
    let node = centered.get(&header).expect("header");
    assert_eq!(node.layout.text_align, Align::Center);
    assert_eq!(node.layout.text_align_compact, Align::Center);
    assert!(!node.layout.trail);
    assert_eq!(
        centered.get(&switch_id).expect("switch").layout.text_align,
        Align::Start
    );

    let spec = WindowSpec::PREFERENCES;
    let frames = solve(
        &tree,
        &Table,
        spec.viewport(Size {
            width: spec.width(),
            height: spec.height(),
        }),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| Size {
            width: if node.id == switch_id {
                36.min(limit)
            } else if node.id == line_id {
                120.min(limit)
            } else {
                limit
            },
            height: 20,
        },
    );
    let header_frame = frame_of(&frames, &header).expect("header frame").rect;
    let switch_frame = frame_of(&frames, &switch_id).expect("switch frame").rect;
    let line_frame = frame_of(&frames, &line_id).expect("line frame").rect;
    assert_eq!(
        switch_frame.x + switch_frame.width,
        header_frame.x + header_frame.width
    );
    assert_eq!(line_frame.x + line_frame.width, switch_frame.x);
}

#[test]
fn the_organization_switch_keeps_its_row_id_out_of_the_pages() {
    let localizer = Localizer::with_locale("en");
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    for page in PreferencesDraft::for_locale("en").pages(&localizer) {
        let Ok(nodes) = rows::<Plain>(&content, &page) else {
            continue;
        };
        let tree = Tree::new(TreeNode::new(content.clone(), NodeKind::Page).with_children(nodes))
            .expect("the rows are unique and nested");
        assert!(
            tree.nodes()
                .all(|node| node.id.key("row") != Some("application.tiling")),
            "{:?} lists the organization switch",
            page.section
        );
    }
}

#[test]
fn the_shell_realizes_with_frames_one_peer_per_node_the_form_shows() {
    let spec = WindowSpec::PREFERENCES;
    let tree = all_sections();
    for width in [spec.width(), spec.compact_width()] {
        let frames = frames_in(&tree, width);

        let made = created(&realize_shell(&tree, Placement::Frames(&frames)));

        let framed: Vec<&NodeId> = frames.iter().map(|frame| &frame.id).collect();
        assert_eq!(
            made.iter().map(|(id, _)| id).collect::<Vec<_>>(),
            framed,
            "peers at {width}px"
        );
    }
}

#[test]
fn the_wide_form_realizes_no_selector_and_counts_only_the_siblings_it_shows() {
    let tree = all_sections();
    let window = NodeId::root(Surface::Preferences).child("window");
    let mut hidden = within(
        tree.get(&window.child("compact-nav"))
            .expect("the compact navigation band"),
    );
    hidden.extend(within(
        tree.get(&window.child("separator")).expect("the separator"),
    ));

    let made = created(&realize_shell(&tree, Placement::Containers));

    assert!(made.iter().all(|(id, _)| !hidden.contains(id)));
    let places = ["header", "sidebar", "content"].map(|name| place_of(&made, &window.child(name)));
    assert_eq!(places, [Some(0), Some(1), Some(2)]);
}

#[test]
fn the_compact_form_counts_the_navigation_band_in_the_place_the_sidebar_leaves() {
    let spec = WindowSpec::PREFERENCES;
    let tree = all_sections();
    let window = NodeId::root(Surface::Preferences).child("window");
    let band = window.child("compact-nav");
    let frames = frames_in(&tree, spec.compact_width());

    let made = created(&realize_shell(&tree, Placement::Frames(&frames)));

    let places = ["header", "sidebar", "compact-nav", "separator", "content"]
        .map(|name| place_of(&made, &window.child(name)));
    assert_eq!(places, [Some(0), None, Some(1), Some(2), Some(3)]);
    let inside = [band.child("selector-caption"), selector_id()].map(|id| place_of(&made, &id));
    assert_eq!(inside, [Some(0), Some(1)]);
}

#[test]
fn every_page_header_carries_its_description() {
    let model =
        tessera_ui::preferences::PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    for section in SectionId::all().iter().copied() {
        let expected = tessera_ui::preferences::sections::section_header_description_id(section);
        let text = described(&model, section);
        if section != SectionId::Spacing {
            assert_eq!(text, TextRef::new(expected), "{section:?}");
        }
    }
}

#[test]
fn the_session_description_follows_the_monitors() {
    let mut model =
        tessera_ui::preferences::PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    model.monitor_move_targets = vec![(7, "Left".to_owned())];
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "Cannot move".into());
    assert_eq!(
        described(&model, SectionId::Session),
        TextRef::new(tessera_i18n::ids::UI_HEADER_DESC_SESSION_MONITORS)
    );
}

fn window_layout() -> tessera_ui::toolkit::layout::LayoutSpec {
    all_sections().root().layout
}

/// What a page row adds around its label: both insets, the icon and the gap.
fn page_row_extra() -> u32 {
    2 * Table.metric(Measure::SidebarRowInset)
        + Table.metric(Measure::NavIconSize)
        + Table.metric(Measure::SidebarIconGap)
}

#[test]
fn the_sidebar_takes_its_declared_width_while_the_labels_fit_in_it() {
    let fits = sidebar_column() - page_row_extra();
    assert_eq!(
        sidebar_width(&window_layout(), &Table, fits, 0),
        sidebar_column()
    );
    assert_eq!(
        sidebar_width(&window_layout(), &Table, 0, 0),
        sidebar_column()
    );
}

#[test]
fn the_sidebar_grows_with_its_widest_page_name_or_group_header() {
    let wide = sidebar_column();
    assert_eq!(
        sidebar_width(&window_layout(), &Table, wide, 0),
        wide + page_row_extra()
    );
    // A header adds only its two insets.
    let inset = 2 * Table.metric(Measure::SidebarRowInset);
    assert_eq!(
        sidebar_width(&window_layout(), &Table, 0, wide),
        wide + inset
    );
}

#[test]
fn the_sidebar_never_grows_past_its_declared_percent() {
    let most = sidebar_column() * Table.metric(Measure::SidebarMaxPercent) / 100;
    assert_eq!(sidebar_width(&window_layout(), &Table, 4 * most, 0), most);
    assert_eq!(sidebar_width(&window_layout(), &Table, 0, 4 * most), most);
}

#[test]
fn the_list_of_search_hits_hangs_under_the_search_box() {
    let tree = all_sections();
    let popup = tree
        .nodes()
        .find(|node| node.kind == NodeKind::SearchPopup)
        .expect("the shell has a search popup");
    assert_eq!(
        popup.layout.hang,
        Some(Hang::Below {
            gap: Spacing::Tight,
            wider: Measure::SearchPopupExtra
        })
    );
}

#[test]
fn integration_band_pauses_the_header_without_resume() {
    use tessera_i18n::ids as m;
    use tessera_ui::preferences::pages::shell::{ShellOptions, paused_resume_id, shell_with};
    use tessera_ui::toolkit::component::TextRef;
    for tiling in [false, true] {
        let tree = shell_with(
            |_| true,
            SectionId::Session,
            Some(tiling),
            &ShellOptions {
                integration_reason: Some(m::UI_INTEGRATION_SCRIPT_MISSING),
                ..Default::default()
            },
        );
        let switch = tree
            .get(&window_header().keyed("row", "application.tiling"))
            .unwrap();
        assert!(!switch.enabled);
        assert_eq!(switch.state, NodeState::Checked(false));
        assert_eq!(
            switch.disabled_reason,
            Some(TextRef::new(m::UI_INTEGRATION_SCRIPT_MISSING))
        );
        assert!(tree.get(&paused_resume_id()).is_none());
        assert_eq!(
            tree.get(&window_header().child("organization"))
                .unwrap()
                .text,
            Some(TextRef::new(m::UI_INTEGRATION_PAUSED))
        );
    }
}
