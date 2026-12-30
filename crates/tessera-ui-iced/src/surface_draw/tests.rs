// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, NodeState, NumberState, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::Position;
use tessera_ui::toolkit::id::Surface;
use tessera_ui::toolkit::layout::Rect;
use tessera_ui::toolkit::peers::Peer;

use super::*;
use crate::mirror::{IcedPeer, MirrorStore};

mod shortcut;

mod permission_paint;

fn put(
    store: &MirrorStore,
    surface: Surface,
    name: &'static str,
    kind: NodeKind,
    frame: Rect,
) -> NodeId {
    let id = NodeId::root(surface).child(name);
    let node = TreeNode::new(id.clone(), kind);
    let resolved = ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(frame),
        &Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );
    let mut peer = IcedPeer::new(&resolved, store);
    peer.update(&resolved);
    id
}

fn put_node(store: &MirrorStore, node: &TreeNode) {
    let resolved = ResolvedNode::of(
        node,
        None,
        0,
        Position::Frame(FRAME),
        &Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );
    let mut peer = IcedPeer::new(&resolved, store);
    peer.update(&resolved);
}

#[test]
fn a_core_stepper_reaches_the_iced_draw_plan_with_its_range_and_value() {
    let store = MirrorStore::new();
    let id = NodeId::root(Surface::Preferences).child("main-count");
    let number = NumberState {
        value: 1,
        low: 1,
        high: 4,
        step: 1,
        draft: None,
    };
    put_node(
        &store,
        &TreeNode::new(id.clone(), NodeKind::Number)
            .with_stepper()
            .with_state(NodeState::Number(number.clone())),
    );

    let items = plan(&store, Surface::Preferences);
    assert_eq!(items.len(), 1);
    assert_eq!(
        &items[0].widget,
        &Widget::Stepper {
            number,
            text: "1".to_owned(),
        }
    );
}

/// The sidebar's conflict badge draws at the pill size the core declares, its text in the
/// colour of its level.
#[test]
fn a_nav_badge_draws_in_the_colour_of_its_level() {
    use tessera_ui::toolkit::component::{Level, Look};
    let store = MirrorStore::new();
    let root = NodeId::root(Surface::Preferences);
    put_node(
        &store,
        &TreeNode::new(root.child("badge"), NodeKind::Info)
            .with_look(Look::NavBadge(Level::Warning))
            .with_text(tessera_ui::toolkit::component::TextRef::verbatim(
                "1".to_owned(),
            )),
    );
    let items = plan(&store, Surface::Preferences);
    let badge = items
        .iter()
        .find(|item| item.id == root.child("badge"))
        .expect("the badge item");
    assert_eq!(badge.style.ink, Some(Color::Warning));
    assert_eq!(
        badge.style.size,
        Some(pill_text(DrawnValues::DEFAULT.nav_badge.pill))
    );
}

#[test]
fn a_failure_tag_reaches_the_iced_draw_plan() {
    use tessera_ui::toolkit::component::{Look, TagTone};
    let store = MirrorStore::new();
    let root = NodeId::root(Surface::Preferences);
    put_node(
        &store,
        &TreeNode::new(root.child("failed"), NodeKind::Info)
            .with_look(Look::Tag(TagTone::Failure))
            .with_text(tessera_ui::toolkit::component::TextRef::verbatim(
                "Failed".to_owned(),
            )),
    );
    let items = plan(&store, Surface::Preferences);
    let tag = items
        .iter()
        .find(|item| item.id == root.child("failed"))
        .expect("the failure tag item");
    assert_eq!(tag.style.failure_tag, Some(DrawnValues::DEFAULT.areas.tag));
    assert_eq!(
        tag.style.size,
        Some(pill_text(DrawnValues::DEFAULT.areas.tag))
    );
}

#[test]
fn a_failure_tag_reads_on_its_danger_tint_in_both_themes() {
    let bytes = |color: Rgb| {
        let [r, g, b, _] = color.into_rgba8();
        [r, g, b]
    };
    for dark in [false, true] {
        let (fill, ink) = look::failure_tag_paint(dark);
        assert_eq!(bytes(fill), bytes(role(Color::Danger, dark)));
        assert_eq!(fill.a, 0.16);
        for ground in [Color::Card, Color::WindowBackground] {
            let under = tessera_ui::wcag::composite(bytes(fill), bytes(role(ground, dark)), 0.16);
            let ratio =
                tessera_ui::wcag::contrast_ratio(bytes(ink).map(f64::from), under.map(f64::from));
            assert!(ratio >= 4.5, "{ground:?}, dark={dark}: {ratio}");
        }
    }
}

/// On a selected row the error pill is outlined outside its frame, and the row is read with
/// the core's words for it.
#[test]
fn the_error_pill_of_a_selected_row_is_outlined_and_the_row_reads_it() {
    use tessera_ui::toolkit::component::{Level, Look, NodeState, TextRef};
    use tessera_ui_test_support::conformance::{BadgeDrawn, assert_badge_is_core};
    const SPOKEN: &str = "7 changed words";
    let store = MirrorStore::new();
    let row = NodeId::root(Surface::Preferences).child("row");
    let pill = row.child("badge");
    // Every value changed from the default: one of the library's own would show.
    let drawn = Rc::new(tessera_ui_test_support::test_support::DRAWN_PROBE);
    for (node, parent) in [
        (
            TreeNode::new(row.clone(), NodeKind::NavItem).with_state(NodeState::Checked(true)),
            None,
        ),
        (
            TreeNode::new(pill.clone(), NodeKind::Info)
                .with_look(Look::NavBadge(Level::Failure))
                .with_text(TextRef::verbatim("! 1"))
                .with_accessible_name(TextRef::verbatim(SPOKEN)),
            Some(row.clone()),
        ),
    ] {
        let resolved = ResolvedNode::of(
            &node,
            parent,
            0,
            Position::Frame(FRAME),
            &Localizer::with_locale("en"),
            Rc::clone(&drawn),
        );
        IcedPeer::new(&resolved, &store).update(&resolved);
    }
    let items = plan(&store, Surface::Preferences);
    let of = |id: &NodeId| items.iter().find(|item| item.id == *id).expect("an item");
    let badge = of(&pill);
    let (values, level) = badge.style.badge.expect("a pill");
    assert_eq!(level, Level::Failure);
    let width = drawn.nav_badge.outline(level).expect("an outline");
    assert_eq!(badge.frame.2, FRAME.width + 2 * width);
    assert_eq!(of(&row).semantics.description.as_deref(), Some(SPOKEN));
    // `surface_draw` paints the pill with these colours.
    for dark in [false, true] {
        let (fill, ink) = values.colors(level, dark);
        assert_badge_is_core(
            &drawn,
            dark,
            SPOKEN,
            &BadgeDrawn {
                fill,
                ink,
                outline: badge.style.outline,
                spoken: badge.semantics.name.clone(),
                emphasized: false,
            },
        );
    }
}

/// A switch the core gives the check-box look draws as a check box, and a borderless
/// button draws with no frame of its own.
#[test]
fn a_check_box_and_a_borderless_button_draw_as_the_core_names_them() {
    use tessera_ui::toolkit::component::Look;
    let store = MirrorStore::new();
    let root = NodeId::root(Surface::Preferences);
    put_node(
        &store,
        &TreeNode::new(root.child("select"), NodeKind::Switch).with_look(Look::Checkbox),
    );
    put_node(
        &store,
        &TreeNode::new(root.child("rule"), NodeKind::Button).with_look(Look::Borderless),
    );
    let items = plan(&store, Surface::Preferences);
    let item = |name: &'static str| {
        items
            .iter()
            .find(|item| item.id == root.child(name))
            .expect("an item")
    };
    assert_eq!(
        item("select").widget,
        Widget::Check {
            checked: false,
            caption: None
        }
    );
    assert!(item("rule").style.flat);
}

/// A check box that carries its own caption draws it: a bare control names no option.
#[test]
fn a_captioned_checkbox_holds_its_caption() {
    use tessera_ui::toolkit::component::{Look, NodeState, TextRef};
    let store = MirrorStore::new();
    let id = NodeId::root(Surface::Secondary).child("title");
    put_node(
        &store,
        &TreeNode::new(id, NodeKind::Switch)
            .with_look(Look::CaptionedCheckbox)
            .with_text(TextRef::verbatim("Match the title"))
            .with_state(NodeState::Checked(true)),
    );
    assert_eq!(
        plan(&store, Surface::Secondary)[0].widget,
        Widget::Check {
            checked: true,
            caption: Some("Match the title".to_owned())
        }
    );
}

#[test]
fn a_navigation_row_without_a_glyph_draws_the_registered_svg() {
    use tessera_ui::toolkit::component::Symbol;
    use tessera_ui_test_support::test_support::extension::{FAKE_ICONS, FAKE_SECTION};
    tessera_ui::extension::register_icons(FAKE_ICONS).expect("first registration");
    let store = MirrorStore::new();
    let id = NodeId::root(Surface::Preferences).child("section");
    put_node(
        &store,
        &TreeNode::new(id.clone(), NodeKind::NavItem).with_symbol(Symbol::Section(FAKE_SECTION)),
    );
    let items = plan(&store, Surface::Preferences);
    let row = items
        .iter()
        .find(|item| item.id == id)
        .expect("navigation row");
    assert!(
        matches!(row.widget, Widget::Tab { icon: Some(TabIcon::Svg(bytes)), .. }
        if bytes == FAKE_ICONS.icons[0].svg)
    );
}

/// An icon button the core gives no text draws its symbol's glyph, and the icon of an
/// application with no picture of its own draws the initial of its name, not a blank square.
#[test]
fn a_symbol_without_text_draws_a_glyph() {
    use tessera_ui::SectionId;
    use tessera_ui::toolkit::app_glyph::AppGlyph;
    use tessera_ui::toolkit::component::{Look, Symbol, TextRef};
    let store = MirrorStore::new();
    let root = NodeId::root(Surface::Preferences);
    put_node(
        &store,
        &TreeNode::new(root.child("rule"), NodeKind::Button)
            .with_symbol(Symbol::Section(SectionId::Rules))
            .with_look(Look::Borderless),
    );
    put_node(
        &store,
        &TreeNode::new(root.child("edit"), NodeKind::Button).with_symbol(Symbol::Edit),
    );
    put_node(
        &store,
        &TreeNode::new(root.child("icon"), NodeKind::Diagram)
            .with_text(TextRef::verbatim("firefox"))
            .with_symbol(Symbol::Application(AppGlyph::Browser)),
    );
    let items = plan(&store, Surface::Preferences);
    let widget = |name: &'static str| {
        items
            .iter()
            .find(|item| item.id == root.child(name))
            .expect("an item")
            .widget
            .clone()
    };
    assert_eq!(widget("rule"), Widget::Button(String::new()));
    assert_eq!(widget("edit"), Widget::Button(String::new()));
    for name in ["rule", "edit"] {
        assert!(
            items
                .iter()
                .find(|item| item.id == root.child(name))
                .unwrap()
                .style
                .symbol
                .is_some()
        );
    }
    assert!(matches!(widget("icon"), Widget::Symbol(_)));
}

#[test]
fn icon_tile_draws_the_edit_glyph() {
    use tessera_ui::toolkit::component::{Look, Symbol};
    let store = MirrorStore::new();
    let id = NodeId::root(Surface::Preferences).child("tile");
    put_node(
        &store,
        &TreeNode::new(id, NodeKind::Diagram)
            .with_symbol(Symbol::Edit)
            .with_look(Look::IconTile)
            .with_decorative(true),
    );
    let items = plan(&store, Surface::Preferences);
    let Widget::IconTile(_, tile) = &items[0].widget else {
        panic!("missing tile")
    };
    assert!(items[0].style.symbol.is_some());
    assert_eq!(tile.side, 32);
    let style = tile_style(*tile, false);
    assert!(style.background.is_some());
    assert_eq!(style.border.radius.top_left, tile.radius as f32);
}

const FRAME: Rect = Rect {
    x: 4,
    y: 8,
    width: 120,
    height: 32,
};

/// Every kind the preferences tree uses draws as its own control; none is dropped.
#[test]
fn preferences_kinds_each_get_a_widget() {
    let store = MirrorStore::new();
    for (name, kind) in [
        ("switch", NodeKind::Switch),
        ("choice", NodeKind::Choice),
        ("entry", NodeKind::Entry),
        ("button", NodeKind::Button),
        ("nav", NodeKind::NavItem),
        ("group", NodeKind::Fold),
        ("note", NodeKind::Note),
        ("separator", NodeKind::Separator),
    ] {
        put(&store, Surface::Preferences, name, kind, FRAME);
    }
    let items = plan(&store, Surface::Preferences);
    assert_eq!(items.len(), 8);
    assert!(
        items
            .iter()
            .all(|item| !matches!(item.widget, Widget::Placeholder(_)))
    );
    assert!(matches!(
        items
            .iter()
            .find(|i| i.id == NodeId::root(Surface::Preferences).child("switch"))
            .map(|i| &i.widget),
        Some(Widget::Switch(false))
    ));
    // The line between navigation groups draws as a rule.
    assert!(matches!(
        items
            .iter()
            .find(|i| i.id.to_string().ends_with("separator"))
            .map(|i| &i.widget),
        Some(Widget::Rule)
    ));
}

/// A cycle row draws as a row the reader drags. Its insertion line lies on the edge of the
/// row under the pointer where the dragged row lands, and nowhere while the pointer is over
/// the dragged row itself or over no row.
#[test]
fn a_cycle_row_drags_and_its_line_marks_where_it_lands() {
    use tessera_ui::toolkit::component::Look;
    let store = MirrorStore::new();
    let root = NodeId::root(Surface::Preferences);
    for (name, y) in [("a", 0), ("b", 50), ("c", 100)] {
        let node = TreeNode::new(root.child(name), NodeKind::ListRow)
            .with_look(Look::CycleRow)
            .with_text(tessera_ui::toolkit::component::TextRef::verbatim(
                name.to_owned(),
            ));
        let resolved = ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(Rect {
                x: 10,
                y,
                width: 200,
                height: 40,
            }),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        );
        IcedPeer::new(&resolved, &store).update(&resolved);
    }
    let items = plan(&store, Surface::Preferences);
    let row = items
        .iter()
        .find(|item| item.id == root.child("a"))
        .expect("a row");
    assert_eq!(row.widget, Widget::CycleRow("a".to_owned()));
    let drag = |over: Option<&'static str>| RowDrag {
        node: root.child("b"),
        over: over.map(|name| root.child(name)),
    };
    assert_eq!(
        drop_line(&items, &drag(Some("c"))),
        Some((10, 138, 200, 2)),
        "dragged down, the row lands under the row it is dropped on"
    );
    assert_eq!(
        drop_line(&items, &drag(Some("a"))),
        Some((10, 0, 200, 2)),
        "dragged up, the row lands above the row it is dropped on"
    );
    assert_eq!(drop_line(&items, &drag(Some("b"))), None);
    assert_eq!(drop_line(&items, &drag(None)), None);
    let _ = element_at_scale(&items, false, Some(&drag(Some("c"))), None, 1.0);
}

/// A kind with no widget draws a visible placeholder naming it, not nothing.
#[test]
fn unknown_kind_draws_a_placeholder() {
    let store = MirrorStore::new();
    put(
        &store,
        Surface::Preferences,
        "odd",
        NodeKind::TrayMenu,
        FRAME,
    );
    let items = plan(&store, Surface::Preferences);
    assert!(matches!(&items[0].widget, Widget::Placeholder(label) if label.contains("TrayMenu")));
    let _ = element_at_scale(&items, false, None, None, 1.0);
}

#[test]
fn painted_notice_icons_in_both_schemes() {
    use tessera_ui::toolkit::component::{Level, Look, Symbol};
    for (key, level) in [
        ("layout-suggestion", Level::Info),
        ("warning", Level::Warning),
        ("information", Level::Info),
        ("save-failed", Level::Failure),
    ] {
        let store = MirrorStore::new();
        let id = NodeId::root(Surface::Preferences).keyed("banner", key);
        put_node(
            &store,
            &TreeNode::new(id.clone(), NodeKind::Banner)
                .with_level(level)
                .with_symbol(Symbol::Level(level))
                .with_look(Look::StatusBanner),
        );
        let items = plan(&store, Surface::Preferences);
        let mut icons = items.iter().filter(|item| item.id == id.child("icon"));
        let icon = icons.next().expect("banner paints its symbol");
        let (x, y, w, h) = icon.frame;
        assert!(matches!(icon.widget, Widget::Symbol(_)));
        assert!(icons.next().is_none(), "duplicate icon for {key}");
        for dark in [false, true] {
            let pixels = crate::preferences::snapshot::render(&items, (576, 224), dark);
            let rgb = |x: u32, y: u32| {
                let at = ((576 * y + x) * 4) as usize;
                [pixels[at], pixels[at + 1], pixels[at + 2]].map(f64::from)
            };
            let ground = rgb(x + w + 2, y + h / 2);
            let mut peak = 0.0_f64;
            for row in y..y + h {
                for col in x..x + w {
                    peak = peak.max(tessera_ui::wcag::contrast_ratio(rgb(col, row), ground));
                }
            }
            assert!(peak >= 3.0, "{key} dark={dark}: {peak}");
        }
    }
}

#[test]
fn plan_filters_by_surface_and_keeps_frames() {
    let store = MirrorStore::new();
    put(&store, Surface::Preferences, "a", NodeKind::Button, FRAME);
    put(&store, Surface::Secondary, "t", NodeKind::Note, FRAME);
    let items = plan(&store, Surface::Secondary);
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].frame, (4, 8, 120, 32));
}

#[test]
fn accent_fill_is_for_prominent_buttons_and_chosen_segments() {
    use tessera_ui::toolkit::component::{Look, NodeState};
    let store = MirrorStore::new();
    let root = NodeId::root(Surface::Preferences);
    put_node(
        &store,
        &TreeNode::new(root.clone(), NodeKind::Group).with_look(Look::Segmented),
    );
    put_node(
        &store,
        &TreeNode::new(root.child("action"), NodeKind::Button).with_prominent(),
    );
    put_node(
        &store,
        &TreeNode::new(root.child("plain"), NodeKind::Button),
    );
    for (name, chosen) in [("on", true), ("off", false)] {
        let chip =
            TreeNode::new(root.child(name), NodeKind::Chip).with_state(NodeState::Checked(chosen));
        let resolved = ResolvedNode::of(
            &chip,
            Some(root.clone()),
            0,
            Position::Frame(FRAME),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        );
        IcedPeer::new(&resolved, &store).update(&resolved);
    }
    let items = plan(&store, Surface::Preferences);
    for (name, filled) in [
        ("action", true),
        ("plain", false),
        ("on", true),
        ("off", false),
    ] {
        let item = items
            .iter()
            .find(|item| item.id == root.child(name))
            .expect("button");
        assert_eq!(item.style.ink == Some(Color::OnAccent), filled, "{name}");
    }
}

#[test]
fn accent_fill_contrast_in_both_themes() {
    for dark in [false, true] {
        let native = theme(dark);
        let base = native.extended_palette().primary.base;
        let original = base.color.relative_contrast(base.text);
        for status in [
            button::Status::Active,
            button::Status::Pressed,
            button::Status::Hovered,
        ] {
            let style = accent_button(&native, status);
            let Some(iced::Background::Color(fill)) = style.background else {
                panic!("missing accent fill");
            };
            let ratio = fill.relative_contrast(style.text_color);
            println!("dark={dark} {status:?} primary={original} action and segment={ratio}");
            assert!(ratio >= 4.5);
        }
    }
}

/// The surface draws iced's own light and dark theme: its roles are the system palette.
#[test]
fn the_roles_are_the_iced_theme_palette() {
    for (dark, native) in [(false, Theme::Light), (true, Theme::Dark)] {
        assert_eq!(theme(dark).palette(), native.palette());
        let extended = native.extended_palette();
        assert_eq!(
            role(Color::WindowBackground, dark),
            extended.background.base.color
        );
        assert_eq!(role(Color::Card, dark), extended.background.weakest.color);
        assert_eq!(
            role(Color::Separator, dark),
            extended.background.strong.color
        );
        assert_eq!(role(Color::Accent, dark), extended.primary.base.color);
    }
}

/// Body text is iced's default text size, the size the window reads at.
#[test]
fn body_text_is_the_iced_default_size() {
    assert_eq!(BODY, iced::Settings::default().default_text_size.0);
}

/// A card is iced's bordered box; a sidebar is a flat fill with square corners.
#[test]
fn a_card_is_the_iced_bordered_box() {
    for (dark, native) in [(false, Theme::Light), (true, Theme::Dark)] {
        let card = surface_style(&native, Color::Card, dark);
        let boxed = container::bordered_box(&native);
        assert_eq!(card.background, boxed.background);
        assert_eq!(card.border, boxed.border);
        let side = surface_style(&native, Color::Sidebar, dark);
        assert_eq!(side.border.radius, iced::border::Radius::default());
    }
}

/// The open section's row keeps ink text on a light tint of the accent, at the list radius.
#[test]
fn the_open_section_is_tinted_not_filled() {
    for (dark, native) in [(false, Theme::Light), (true, Theme::Dark)] {
        let extended = native.extended_palette();
        let open = tab_style(&native, button::Status::Active, true, dark);
        assert_eq!(open.text_color, extended.background.base.text);
        let Some(iced::Background::Color(background)) = open.background else {
            panic!("missing open section background");
        };
        assert_eq!(
            background.into_rgba8(),
            extended.primary.weak.color.into_rgba8()
        );
        assert_eq!(
            open.border.radius,
            container::bordered_box(&native).border.radius
        );
    }
}

/// The accent and every role follow the active theme in light and dark; the palette
/// primary is the theme accent, not a constant.
#[test]
fn theme_primary_is_the_theme_accent() {
    for dark in [false, true] {
        assert_eq!(theme(dark).palette().primary, role(Color::Accent, dark));
    }
    assert_ne!(
        role(Color::WindowBackground, false),
        role(Color::WindowBackground, true)
    );
}

/// A diagram, a preview and an area board draw as the core plans them, never as the red
/// placeholder; a slider shows its value.
#[test]
fn drawn_pictures_are_not_placeholders() {
    use tessera_ui::preferences::diagram::RowDiagram;
    use tessera_ui::toolkit::component::PreviewFrame;
    let store = MirrorStore::new();
    let nodes = [
        (
            "diagram",
            TreeNode::new(
                NodeId::root(Surface::Preferences).child("diagram"),
                NodeKind::Diagram,
            )
            .with_diagram(RowDiagram::SwapOnDrag.geometry()),
        ),
        (
            "preview",
            TreeNode::new(
                NodeId::root(Surface::Preferences).child("preview"),
                NodeKind::Preview,
            )
            .with_preview(PreviewFrame::monitor_topology(0.5)),
        ),
        (
            "board",
            TreeNode::new(
                NodeId::root(Surface::Preferences).child("board"),
                NodeKind::AreaBoard,
            ),
        ),
    ];
    for (_, node) in &nodes {
        let resolved = ResolvedNode::of(
            node,
            None,
            0,
            Position::Frame(FRAME),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        );
        IcedPeer::new(&resolved, &store).update(&resolved);
    }
    let items = plan(&store, Surface::Preferences);
    assert!(
        items
            .iter()
            .all(|i| !matches!(i.widget, Widget::Placeholder(_)))
    );
    let by = |name: &str| {
        items
            .iter()
            .find(|item| item.id.to_string().ends_with(name))
            .map(|item| item.widget.clone())
            .expect("the node is painted")
    };
    assert!(matches!(by("diagram"), Widget::Picture(_)));
    assert!(matches!(by("preview"), Widget::Picture(_)));
    assert!(matches!(by("board"), Widget::Container));
    let _ = element_at_scale(&items, true, None, None, 1.0);
}

#[test]
fn accent_button_states_follow_the_core() {
    for dark in [false, true] {
        let [r, g, b, _] = role(Color::Card, dark).into_rgba8();
        tessera_ui_test_support::conformance::assert_accent_paint(dark, [r, g, b], |paint| {
            for status in [
                button::Status::Active,
                button::Status::Hovered,
                button::Status::Pressed,
                button::Status::Disabled,
            ] {
                let style = accent_button(&theme(dark), status);
                let ([r, g, b], [ir, ig, ib]) = paint.action(status != button::Status::Disabled);
                assert_eq!(style.background, Some(Rgb::from_rgb8(r, g, b).into()));
                assert_eq!(style.text_color, Rgb::from_rgb8(ir, ig, ib));
            }
            let [r, g, b, _] = theme(dark)
                .extended_palette()
                .primary
                .weak
                .color
                .into_rgba8();
            let window = role(Color::WindowBackground, dark).into_rgba8();
            let card = role(Color::Card, dark).into_rgba8();
            let sidebar = role(Color::Sidebar, dark).into_rgba8();
            let rgb = |[r, g, b, _]: [u8; 4]| [r, g, b];
            let selection = tessera_ui::accent::AccentPaint::in_preferences(
                tessera_ui::accent::raw_accent_in_force(dark).unwrap(),
                dark,
                rgb(window),
                rgb(card),
                rgb(sidebar),
            )
            .with_ground([r, g, b]);
            for name in [Color::Selection, Color::OnSelection, Color::OnAccent] {
                let [r, g, b] = selection.tinted_role(name);
                assert_eq!(role(name, dark), Rgb::from_rgb8(r, g, b));
            }
            let Some(iced::Background::Color(fill)) =
                accent_button(&theme(dark), button::Status::Active).background
            else {
                panic!("missing action fill");
            };
            let [r, g, b, _] = fill.into_rgba8();
            [r, g, b]
        });
    }
}

#[test]
fn iced_high_contrast_keeps_the_stock_focus_and_selection() {
    let previous = tessera_ui::accent::user_accent();
    tessera_ui::plugin::notify_accent(Some([205, 77, 32]));
    let actual = [false, true].map(|dark| {
        let themed = look::native(dark, true);
        [Color::Focus, Color::Selection, Color::OnSelection]
            .map(|role| look::role_in_theme(role, dark, &themed, || true))
    });
    tessera_ui::plugin::notify_accent(previous);
    for (roles, stock) in actual.into_iter().zip([Theme::Light, Theme::Dark]) {
        let primary = stock.extended_palette().primary;
        assert_eq!(
            roles,
            [primary.base.color, primary.weak.color, primary.weak.text]
        );
    }
}

#[test]
fn accent_permission_levels_use_the_primary_pair() {
    tessera_ui::plugin::notify_accent(Some([53, 132, 228]));
    for dark in [false, true] {
        let native = theme(dark);
        let style = Style {
            levels: Some((DrawnValues::DEFAULT.levels(), true)),
            ..Style::default()
        };
        for status in [
            button::Status::Active,
            button::Status::Hovered,
            button::Status::Pressed,
            button::Status::Disabled,
        ] {
            let level = button_style(&style, &native, status, dark);
            let primary = accent_button(&native, status);
            assert_eq!(level.background, primary.background);
            assert_eq!(level.text_color, primary.text_color);
        }
    }
    tessera_ui::plugin::notify_accent(None);
}
