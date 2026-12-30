// SPDX-License-Identifier: GPL-3.0-or-later
use super::labels::{keycap_frame, sign_of};
use super::*;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::toolkit::component::{TagTone, TextRef};
use tessera_ui::toolkit::id::Surface;
use tessera_ui::toolkit::layout::LayoutSpec;
use tessera_ui::toolkit::names::{ColorSpec, Text};
use tessera_ui_tables::windows::ContrastTheme;

mod permission_paint;

#[test]
fn the_core_heading_levels_map_to_distinct_uia_heading_levels() {
    assert_eq!(
        [HeadingLevel::One, HeadingLevel::Two, HeadingLevel::Three].map(automation_heading_level),
        [
            AutomationHeadingLevel::Level1,
            AutomationHeadingLevel::Level2,
            AutomationHeadingLevel::Level3,
        ]
    );
}

#[test]
fn each_kind_of_application_has_its_own_glyph() {
    let kinds = [
        AppGlyph::Browser,
        AppGlyph::Terminal,
        AppGlyph::Editor,
        AppGlyph::Calculator,
        AppGlyph::Folder,
        AppGlyph::Music,
        AppGlyph::Window,
    ];
    let mut glyphs: Vec<_> = kinds
        .map(|kind| glyph(Some(Symbol::Application(kind))).expect("a glyph"))
        .into();
    glyphs.sort_unstable();
    glyphs.dedup();
    assert_eq!(glyphs.len(), kinds.len());
}

#[test]
fn a_label_draws_a_sign_only_where_the_core_keeps_room_for_one() {
    let table = WinUiTranslation::default();
    let root = NodeId::root(Surface::Preferences);
    let note = |symbol| TreeNode::new(root.child("note"), NodeKind::Note).with_symbol(symbol);
    assert!(sign_of(&note(Symbol::Level(Level::Failure)), &table).is_some());
    assert!(
        sign_of(&note(Symbol::Remove), &table).is_none(),
        "a symbol that keeps no room draws no sign"
    );
    assert!(sign_of(&note(Symbol::Disclosure), &table).is_none());
    let label = TreeNode::new(root.child("label"), NodeKind::Info)
        .with_symbol(Symbol::Level(Level::Failure));
    assert!(sign_of(&label, &table).is_none(), "a label keeps no room");
}

#[test]
fn a_titled_group_frames_its_rows_unless_a_card_holds_it() {
    let mut group = TreeNode::new(
        NodeId::root(Surface::Preferences).child("group"),
        NodeKind::Group,
    );
    group.frame = GroupFrame::Framed;
    assert!(frames_rows(&group, false, Axis::Vertical));
    assert!(!frames_rows(&group, true, Axis::Vertical));
    group.frame = GroupFrame::Bare;
    assert!(!frames_rows(&group, false, Axis::Vertical));
}

#[test]
fn a_card_that_holds_only_settings_rows_is_a_list_of_cards() {
    let id = NodeId::root(Surface::Preferences).child("card");
    let card = TreeNode::new(id.clone(), NodeKind::Card)
        .with_layout(LayoutSpec {
            flush: true,
            ..LayoutSpec::of(NodeKind::Card)
        })
        .with_child(TreeNode::new(id.child("row"), NodeKind::ListRow))
        // The rules page marks a group of controls as a row (`Unmatched windows`).
        .with_child(TreeNode::new(id.child("mode"), NodeKind::Group).with_look(Look::FormRow));
    assert!(is_row_list(&card));
    let picture = card.with_child(TreeNode::new(id.child("picture"), NodeKind::Preview));
    assert!(!is_row_list(&picture));
}

#[test]
fn a_text_role_scales_the_body_font_by_its_em() {
    let mut node = TreeNode::new(
        NodeId::root(Surface::Preferences).child("title"),
        NodeKind::Group,
    );
    let body = f64::from(Win32Translation::FONT_PIXELS);
    assert_eq!(text_size(&node), body);
    node = node.with_layout(LayoutSpec {
        text: Some(Text::Title),
        ..LayoutSpec::of(NodeKind::Group)
    });
    assert_eq!(text_size(&node), body * f64::from(Text::TITLE_EM) / 1000.0);
    assert!(text_size(&node) > body);
}

#[test]
fn a_switch_row_is_a_card_and_a_list_is_not() {
    let is_card = |kind| {
        is_row_card(&TreeNode::new(
            NodeId::root(Surface::Preferences).child("row"),
            kind,
        ))
    };
    assert!(is_card(NodeKind::Switch));
    assert!(is_card(NodeKind::Fold));
    assert!(!is_card(NodeKind::List));
    assert!(!is_card(NodeKind::Banner));
}

#[test]
fn spacing_uses_core_translation_and_unset_means_zero() {
    let table = WinUiTranslation::default();
    assert_eq!(spacing(&table, None), 0.0);
    assert_eq!(
        spacing(&table, Some(Spacing::Related)),
        f64::from(table.spacing(Spacing::Related))
    );
}

#[test]
fn a_row_description_stands_the_row_description_gap_under_its_title() {
    let table = WinUiTranslation::default();
    let gap = row_description_gap(&table);
    assert_eq!(gap, 2.0, "the row-description gap is 2 px");
    let column = row_description_column(
        vec![
            KeyedView::new("title", TextBlock::new().text("Margin")),
            KeyedView::new("description", TextBlock::new().text("Between windows")),
        ],
        gap,
    );
    let expected = StackPanel::new()
        .orientation(Orientation::Vertical)
        .spacing(2.0)
        .keyed_children([
            KeyedView::new("title", TextBlock::new().text("Margin")),
            KeyedView::new("description", TextBlock::new().text("Between windows")),
        ]);
    assert_eq!(
        column, expected,
        "the description stands 2 px under the title"
    );
}

#[test]
fn the_controls_of_a_row_stand_the_related_gap_apart() {
    let controls = || {
        vec![
            KeyedView::new("value", TextBlock::new().text("8")),
            KeyedView::new("unit", TextBlock::new().text("px")),
        ]
    };
    assert_eq!(
        control_cluster(&WinUiTranslation::default(), controls()),
        StackPanel::new()
            .orientation(Orientation::Horizontal)
            .spacing(8.0)
            .keyed_children(controls()),
        "the controls stand 8 px apart, not the 16 px of the row"
    );
}

#[test]
fn a_text_that_wraps_at_a_measure_shares_the_row_and_the_action_beside_it_keeps_its_width() {
    let line = NodeId::root(Surface::Preferences).child("line");
    let description = TreeNode::new(line.child("description"), NodeKind::Note)
        .with_layout(tessera_ui::toolkit::layout::LayoutSpec::description());
    let action = TreeNode::new(line.child("action"), NodeKind::Button);
    assert!(
        takes_the_room(&description),
        "a description that wraps at a measure takes a star column, or a long language pushes the action off the page"
    );
    assert!(
        !takes_the_room(&action),
        "the action keeps the width it asks for"
    );
}

#[test]
fn cross_vertical_maps_core_alignment_and_full_span() {
    assert_eq!(
        cross_vertical(Align::Start, Span::Content),
        VerticalAlignment::Top
    );
    assert_eq!(
        cross_vertical(Align::Center, Span::Content),
        VerticalAlignment::Center
    );
    assert_eq!(
        cross_vertical(Align::End, Span::Content),
        VerticalAlignment::Bottom
    );
    assert_eq!(
        cross_vertical(Align::Stretch, Span::Content),
        VerticalAlignment::Stretch
    );
    assert_eq!(
        cross_vertical(Align::Center, Span::Full),
        VerticalAlignment::Stretch
    );
}

#[test]
fn cross_horizontal_maps_core_alignment_and_full_span() {
    assert_eq!(
        cross_horizontal(Align::Start, Span::Content),
        HorizontalAlignment::Left
    );
    assert_eq!(
        cross_horizontal(Align::Center, Span::Content),
        HorizontalAlignment::Center
    );
    assert_eq!(
        cross_horizontal(Align::End, Span::Content),
        HorizontalAlignment::Right
    );
    assert_eq!(
        cross_horizontal(Align::Stretch, Span::Content),
        HorizontalAlignment::Stretch
    );
    assert_eq!(
        cross_horizontal(Align::Start, Span::Full),
        HorizontalAlignment::Stretch
    );
}

fn recorder(accelerator: &str, recording: bool) -> TreeNode {
    TreeNode::new(
        NodeId::root(Surface::Preferences).child("recorder"),
        NodeKind::ShortcutRecorder,
    )
    .with_text(TextRef::verbatim("Press the combination"))
    .with_state(NodeState::Text(accelerator.to_owned()))
    .with_recording(recording)
}

#[test]
fn a_resting_recorder_shows_a_key_cap_per_key_and_only_a_recording_one_shows_the_prompt() {
    let localizer = Localizer::with_locale("en");
    assert_eq!(
        recorder_keys(&recorder("<Alt><Shift>space", false), &localizer),
        ["Alt", "Shift", "Space"]
    );
    assert!(recorder_keys(&recorder("<Alt><Shift>space", true), &localizer).is_empty());
    assert!(recorder_keys(&recorder("", false), &localizer).is_empty());
    assert_eq!(
        recorder_caption(&recorder("<Alt><Shift>space", true), &localizer),
        "Press the combination"
    );
    assert_eq!(
        recorder_caption(&recorder("", false), &localizer),
        localizer.text("ui-shortcut-disabled")
    );
}

#[test]
fn button_styles_follow_prominence_icons_and_borderless_subjects() {
    assert_eq!(button_style(true, false, Look::Plain), ButtonStyle::Accent);
    assert_eq!(
        button_style(false, false, Look::Plain),
        ButtonStyle::Default
    );
    assert_eq!(button_style(true, true, Look::Plain), ButtonStyle::Subtle);
    assert_eq!(button_style(false, true, Look::Plain), ButtonStyle::Subtle);
    assert_eq!(
        button_style(false, false, Look::Borderless),
        ButtonStyle::Subtle
    );
}

#[test]
fn the_ink_on_the_accent_fill_reaches_four_point_five_to_one() {
    use tessera_ui::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio};
    for accent in [
        tessera_ui::preview::PreviewColor(0xc2, 0x41, 0x0f), // orange: neither light nor dark
        tessera_ui::preview::PreviewColor(0xff, 0xcd, 0x60), // the dark theme's gold
        tessera_ui::preview::PreviewColor(0x00, 0x5f, 0xb8), // the light theme's blue
        tessera_ui::preview::PreviewColor(0xff, 0xff, 0xff),
        tessera_ui::preview::PreviewColor(0x00, 0x00, 0x00),
    ] {
        tessera_ui::plugin::notify_accent(Some([accent.0, accent.1, accent.2]));
        let (fill, ink) = primary_pair(true);
        let ratio = contrast_ratio(
            [ink.r, ink.g, ink.b].map(f64::from),
            [fill.r, fill.g, fill.b].map(f64::from),
        );
        tessera_ui::plugin::notify_accent(None);
        assert!(ratio >= AA_NORMAL_TEXT_RATIO, "{accent:?} takes {ink:?}");
    }
}

#[test]
fn the_float_pill_takes_the_soft_accent_and_no_border_while_the_outlined_pills_take_one() {
    for dark in [false, true] {
        let card = rgb(Win32Translation::role(Role::Card, dark));
        let raw = tessera_ui_platform_windows::system_raw_accent(dark);
        let [r, g, b] = std::array::from_fn(|i| {
            (f64::from([card.r, card.g, card.b][i]) * 0.84 + f64::from(raw[i]) * 0.16).round() as u8
        });
        let fx = tag_paint(Look::Effect, dark);
        assert_eq!(fx.border_width, 0);
        assert_eq!(fx.fill, Some(Color::rgb(r, g, b)));
        // The pill is a tint, not the flat accent of the call to action's fill.
        assert_ne!(
            fx.fill,
            Some(rgb(Win32Translation::role(Role::Accent, dark)))
        );
        let tag = tag_paint(Look::Tag(TagTone::Muted), dark);
        assert_eq!(tag.border_width, 1);
        assert_eq!(tag.fill, None);
        assert_eq!(tag_paint(Look::Here, dark).fill, None);
    }
}

#[test]
fn a_key_reads_in_the_ink_the_core_declares() {
    assert_eq!(
        super::labels::key_label("Alt".to_owned()),
        TextBlock::new().text("Alt").foreground(role(Role::Text))
    );
}

#[test]
fn a_heading_reads_in_the_text_ink_and_a_help_line_in_the_muted_one() {
    use tessera_ui::toolkit::component::note_ink;
    let note = || TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Note);
    let mut heading = note();
    heading.heading = Some(HeadingLevel::Two);
    assert_eq!(note_ink(&heading), Role::Text);
    assert_eq!(note_ink(&note().with_look(Look::Help)), Role::SecondaryText);
    assert_eq!(note_ink(&note().with_level(Level::Success)), Role::Success);
}

#[test]
fn title_bar_layout_mark_follows_system_accent() {
    use tessera_ui::preview::PreviewColor;
    // Synthetic non-teal accents: the mark takes each one and never a brand teal.
    for accent in [
        PreviewColor(0xc2, 0x41, 0x0f),
        PreviewColor(0x7a, 0x2f, 0xd0),
        tessera_ui_platform_windows::system_accent(),
    ] {
        let (glyph, ink) = title_bar_mark(brand_color(accent));
        assert!(!glyph.is_empty());
        assert_eq!(ink, brand_color(accent));
        for teal in [(0x0f, 0x76, 0x6e), (0x5f, 0xd6, 0xc8)] {
            assert_ne!(ink, Color::rgb(teal.0, teal.1, teal.2));
        }
    }
}

/// A contrast theme on black, like "Night sky".
const ON_BLACK: ContrastTheme = ContrastTheme {
    window: 0x0000_0000,
    window_text: 0x00ff_ffff,
    highlight: 0x00fd_b4d6,
    highlight_text: 0x0052_1f2b,
    gray_text: 0x00b3_a6a6,
};

/// The scheme of the applications says nothing about a contrast theme: a black one often comes
/// with light applications.
#[test]
fn a_contrast_theme_gives_every_text_line_and_fill_its_colour() {
    use crate::platform::theme;
    for choice in [SchemeChoice::Light, SchemeChoice::Dark] {
        theme::install(choice);
        let before = role(Role::Text);
        theme::set_contrast(Some(ON_BLACK));
        for ink in [
            Role::Text,
            Role::SecondaryText,
            Role::Separator,
            Role::Danger,
            Role::Success,
        ] {
            assert_eq!(role(ink), rgb(ON_BLACK.window_text), "{ink:?} {choice:?}");
        }
        assert_eq!(role(Role::DisabledText), rgb(ON_BLACK.gray_text));
        assert_eq!(verdict_fill(Level::Success, is_dark()), ON_BLACK.window);
        let highlighted = rgb(ON_BLACK.highlight);
        assert_eq!(notice_fill(highlighted, is_dark()), rgb(ON_BLACK.window));
        for look in [
            Look::Tag(TagTone::Muted),
            Look::Tag(TagTone::Brand),
            Look::NavBadge(Level::Warning),
            Look::Effect,
            Look::Here,
        ] {
            let paint = tag_paint(look, is_dark());
            assert_eq!(paint.ink, rgb(ON_BLACK.window_text), "{look:?}");
            assert_eq!(paint.outline, rgb(ON_BLACK.window_text), "{look:?}");
            // Its own ground: the pill also stands on a chosen entry, which has the highlight.
            assert_eq!(paint.fill, Some(rgb(ON_BLACK.window)), "{look:?}");
            assert!(paint.border_width >= 1, "{look:?}");
        }
        theme::set_contrast(None);
        assert_eq!(role(Role::Text), before, "the colours of before come back");
    }
}

#[test]
fn the_caption_buttons_read_in_the_scheme_of_the_window_and_on_a_contrast_theme() {
    use crate::platform::theme;
    let bytes = |color: Color| [color.r, color.g, color.b].map(f64::from);
    for contrast in [None, Some(ON_BLACK)] {
        for choice in [SchemeChoice::Light, SchemeChoice::Dark] {
            theme::install(choice);
            theme::set_contrast(contrast);
            let buttons = caption_buttons();
            let window = fill(ColorSpec::role(Role::WindowBackground), is_dark());
            for (ink, ground) in [
                (buttons.ink, window),
                (buttons.inactive_ink, window),
                (buttons.ink, buttons.active_fill),
            ] {
                let ratio = tessera_ui::wcag::contrast_ratio(bytes(ink), bytes(ground));
                assert!(ratio >= 4.5, "{choice:?} {contrast:?}: {ratio:.2}:1");
            }
        }
    }
}

#[test]
fn a_picture_on_a_contrast_theme_is_drawn_for_the_window_under_it() {
    let on_white = ContrastTheme {
        window: ON_BLACK.window_text,
        window_text: ON_BLACK.window,
        ..ON_BLACK
    };
    for (theme, scheme) in [
        (ON_BLACK, ColorScheme::Dark),
        (on_white, ColorScheme::Light),
    ] {
        crate::platform::theme::set_contrast(Some(theme));
        assert_eq!(picture_scheme(), scheme);
    }
}

#[test]
fn a_contrast_theme_gives_the_accent_its_highlight_pair() {
    crate::platform::theme::set_contrast(Some(ON_BLACK));
    assert_eq!(brand_color(accent()), rgb(ON_BLACK.highlight));
    assert_eq!(primary_pair(true).1, rgb(ON_BLACK.highlight_text));
    // A glyph in the accent stands on the window.
    assert_eq!(accent_ink(), rgb(ON_BLACK.window_text));
    let accent = ColorSpec::role(Role::Accent);
    assert_eq!(ON_BLACK.fill(accent), ON_BLACK.highlight);
    assert_eq!(ON_BLACK.fill(accent.alpha(15)), ON_BLACK.window);
}

#[test]
fn a_card_has_a_one_pixel_border_rounded_corners_and_no_soft_shadow() {
    // `.list>.row`: `border: 1px solid var(--line)`, `border-radius: var(--r-list)`,
    // `box-shadow: none`. The reactor `Border` has no shadow property and `card_frame` sets
    // none, so a card is exactly this border and radius, in both schemes.
    let card = DrawnValues::for_design(Design::Windows).card;
    assert_eq!(card.border_width, 1);
    assert!(card.radius > 0);
}

#[test]
fn a_banner_button_stands_at_the_end_the_core_names_and_never_stretches() {
    let banner = tessera_ui::preferences::pages::notices::banner(
        &NodeId::root(Surface::Preferences).child("application"),
        "relaunch",
        Level::Info,
        [TextRef::verbatim("Takes effect at the next start")],
        Some(TextRef::verbatim("Restart now")),
    );
    assert_eq!(
        action_alignment(banner.layout.buttons),
        HorizontalAlignment::Right
    );
    assert_eq!(action_alignment(None), HorizontalAlignment::Left);
}

#[test]
fn take_toasts_lifts_a_nested_toast_out_of_the_page_and_leaves_the_rest() {
    let root = NodeId::root(Surface::Preferences).child("page");
    let toast = TreeNode::new(root.child("toast"), NodeKind::Toast);
    let note = TreeNode::new(root.child("note"), NodeKind::Note);
    let mut page = TreeNode::new(root.clone(), NodeKind::Group).with_child(note.clone());
    page = page
        .with_child(TreeNode::new(root.child("inner"), NodeKind::Group).with_child(toast.clone()));
    let taken = take_toasts(&mut page);
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].id, toast.id);
    assert_eq!(page.children[0].id, note.id);
    assert!(page.children[1].children.is_empty());
}
#[test]
fn the_verdict_fills_with_the_accent_soft_fill_at_every_level() {
    let drawn = DrawnValues::for_design(Design::Windows);
    for (scheme, dark) in [(&drawn.light, false), (&drawn.dark, true)] {
        for level in [Level::Success, Level::Failure, Level::Info] {
            assert_eq!(
                verdict_fill(level, dark),
                Win32Translation::color(scheme.accent_soft, dark),
                "{level:?} fills accent-soft",
            );
        }
        assert_eq!(scheme.accent_soft.role, Role::Accent);
    }
}
#[test]
fn verdict_fill_uses_the_core_accent_soft_fill_in_both_themes() {
    // The core decides the fill: `SchemeValues::verdict_fill` ignores the level and
    // returns `accent_soft`. The provider reproduces it, never a success/danger role.
    let drawn = DrawnValues::for_design(Design::Windows);
    for dark in [false, true] {
        let expected = Win32Translation::color(
            if dark {
                drawn.dark.accent_soft
            } else {
                drawn.light.accent_soft
            },
            dark,
        );
        assert_eq!(verdict_fill(Level::Success, dark), expected);
        assert_eq!(verdict_fill(Level::Failure, dark), expected);
    }
}
#[test]
fn the_fold_chevron_points_down_closed_and_up_open() {
    assert_eq!(
        fold_chevron(false),
        "\u{E70D}",
        "a shut base group points down"
    );
    assert_eq!(
        fold_chevron(true),
        "\u{E70E}",
        "an open base group points up"
    );
}

#[test]
fn the_fold_chevron_is_the_thin_expander_glyph_of_the_table() {
    assert_eq!(
        fold_chevron_size(),
        12.0,
        "the WinUI expander chevron is 12 px"
    );
    assert!(
        fold_chevron_size() < f64::from(Win32Translation::FONT_PIXELS),
        "the chevron stands thinner than the 14 px title beside it"
    );
}

#[test]
fn a_key_cap_takes_the_drawn_key_cap_padding_radius_and_bottom_border() {
    let mut keycap = DrawnValues::DEFAULT.keycap;
    keycap.shape.radius = 9;
    keycap.shape.padding_inline = 13;
    keycap.shape.padding_block = 5;
    keycap.shape.border_width = 2;
    keycap.bottom_border_width = 7;
    assert_eq!(
        keycap_frame(keycap),
        (
            Thickness::xy(13.0, 5.0),
            9.0,
            Thickness::new(2.0, 2.0, 2.0, 7.0)
        )
    );
}

#[test]
fn checked_levels_and_cards_remain_exclusive_choices() {
    let root = NodeId::root(Surface::Preferences);
    for kind in [NodeKind::Chip, NodeKind::Radio] {
        let choice = TreeNode::new(root.child("choice"), kind).with_state(NodeState::Checked(true));
        for _ in 0..2 {
            assert_eq!(exclusive_choice(&choice, true), Some(true));
        }
    }
    let ordinary =
        TreeNode::new(root.child("filter"), NodeKind::Chip).with_state(NodeState::Checked(true));
    assert_eq!(exclusive_choice(&ordinary, false), None);
}

#[test]
fn icon_tile_realizes_a_square_border_around_a_font_icon() {
    use windows_reactor::test::{
        Mutation, ObjectType, PropertyId, PropertyValue, RecordingAdapter, RelationId, Runtime,
    };
    let mut adapter = RecordingAdapter::new();
    adapter.record_batches(true);
    let mut runtime = Runtime::new(adapter);
    runtime.update(monitors::icon_tile(Some(Symbol::Edit)));
    let graph = runtime.graph();
    let tile = graph.root().expect("tile");
    assert_eq!(graph.kind(tile), Some(ObjectType::Border));
    let icon = graph.child(tile, RelationId::Content).expect("icon");
    assert_eq!(graph.kind(icon), Some(ObjectType::FontIcon));
    let properties = runtime
        .adapter()
        .batches()
        .iter()
        .flatten()
        .find_map(|change| match change {
            Mutation::SetProperties { object, set, .. } if *object == tile => Some(set),
            _ => None,
        })
        .expect("tile properties");
    for dimension in [PropertyId::Width, PropertyId::Height] {
        assert!(
            properties
                .iter()
                .any(|p| p.id == dimension && p.value == PropertyValue::F64(32.0))
        );
    }
    assert!(properties.iter().any(|p| p.id == PropertyId::Background));
}

#[test]
fn row_text_wraps_and_trims_at_the_visible_edge() {
    use windows_reactor::test::{Mutation, PropertyId, PropertyValue, RecordingAdapter, Runtime};

    let mut adapter = RecordingAdapter::new();
    adapter.record_batches(true);
    let mut runtime = Runtime::new(adapter);
    let label: View = labels::row_text("Schwebend lassen".to_owned()).into();
    runtime.update(label);
    for (property, expected) in [
        (PropertyId::TextWrapping, "Wrap"),
        (PropertyId::TextTrimming, "CharacterEllipsis"),
    ] {
        assert!(runtime.adapter().batches().iter().flatten().any(|change| {
            matches!(change, Mutation::SetProperties { set, .. }
                if set.iter().any(|entry| entry.id == property
                    && matches!(&entry.value, PropertyValue::Enum { variant, .. } if *variant == expected)))
        }));
    }
}

#[test]
fn accent_primary_and_tag_follow_the_core() {
    let dark = is_dark();
    let card = rgb(Win32Translation::role(Role::Card, dark));
    tessera_ui_test_support::conformance::assert_accent_paint(
        dark,
        [card.r, card.g, card.b],
        |paint| {
            let color = |[r, g, b]: [u8; 3]| Color::rgb(r, g, b);
            for enabled in [true, false] {
                let (fill, ink) = paint.action(enabled);
                assert_eq!(primary_pair(enabled), (color(fill), color(ink)));
            }
            let fill = color(paint.action(true).0);
            assert_eq!(
                primary_resources(),
                ResourceOverrides::new()
                    .set("AccentButtonBackgroundPointerOver", fill)
                    .set("AccentButtonBackgroundPressed", fill)
                    .set(
                        "AccentButtonBackgroundDisabled",
                        color(paint.action(false).0)
                    )
            );
            let ground = |role| {
                let [r, g, b, _] = Win32Translation::role(role, dark).to_le_bytes();
                [r, g, b]
            };
            let raw = tessera_ui::accent::raw_accent_in_force(dark).unwrap();
            let expected = tessera_ui::accent::AccentPaint::in_preferences(
                raw,
                dark,
                ground(Role::WindowBackground),
                ground(Role::Card),
                ground(Role::Sidebar),
            );
            assert_eq!(
                tag_paint(Look::Tag(TagTone::Brand), dark).ink,
                color(expected.text())
            );
            let effect = tag_paint(Look::Effect, dark);
            let (tint, tint_ink) = expected.tag();
            assert_eq!(effect.fill, Some(color(tint)));
            assert_eq!(effect.ink, color(tint_ink));
            for (role, expected) in [
                (Role::Selection, paint.action(true).0),
                (Role::OnSelection, paint.action(true).1),
            ] {
                assert_eq!(rgb(Win32Translation::role(role, dark)), color(expected));
            }
            let fill = primary_pair(true).0;
            [fill.r, fill.g, fill.b]
        },
    );
}

#[test]
fn accent_primary_preserves_system_contrast() {
    use crate::platform::theme;
    theme::set_contrast(Some(ON_BLACK));
    assert_eq!(
        primary_pair(true),
        (rgb(ON_BLACK.highlight), rgb(ON_BLACK.highlight_text))
    );
    theme::set_contrast(None);
}

#[test]
fn every_searchable_control_kind_binds_the_focus_reference() {
    use crate::preferences::window::{OwnerChannel, WinUiInit};
    use tessera_ui::preferences::{OpenWindows, PreferencesModel, navigation::SectionId};
    use tessera_ui::toolkit::component::{
        MonitorRect, MonitorTopology, NodeState, NumberState, Tree,
    };
    use windows_reactor::{
        component,
        test::{ComponentHost, RecordingAdapter},
    };

    let root = NodeId::root(Surface::Preferences);
    let id = |name: &'static str| root.child(name);
    let number = || {
        NodeState::Number(NumberState {
            value: 4,
            low: 0,
            high: 16,
            step: 1,
            draft: None,
        })
    };
    let cases: Vec<(&str, TreeNode)> = vec![
        ("switch", TreeNode::new(id("switch"), NodeKind::Switch)),
        (
            "checkbox",
            TreeNode::new(id("checkbox"), NodeKind::Switch).with_look(Look::Checkbox),
        ),
        ("choice", TreeNode::new(id("choice"), NodeKind::Choice)),
        ("color", TreeNode::new(id("color"), NodeKind::Color)),
        (
            "number-pair",
            TreeNode::new(id("number-pair"), NodeKind::Number).with_state(number()),
        ),
        (
            "number-knob-line",
            TreeNode::new(id("number-knob-line"), NodeKind::Number)
                .with_state(number())
                .with_look(Look::KnobLine),
        ),
        (
            "number-stepper",
            TreeNode::new(id("number-stepper"), NodeKind::Number)
                .with_state(number())
                .with_stepper(),
        ),
        (
            "number-box-only",
            TreeNode::new(id("number-box-only"), NodeKind::Number)
                .with_state(number())
                .with_box_only(true),
        ),
        ("entry", TreeNode::new(id("entry"), NodeKind::Entry)),
        (
            "text-field",
            TreeNode::new(id("text-field"), NodeKind::TextField),
        ),
        ("button", TreeNode::new(id("button"), NodeKind::Button)),
        ("chip", TreeNode::new(id("chip"), NodeKind::Chip)),
        (
            "field-button",
            TreeNode::new(id("field-button"), NodeKind::FieldButton),
        ),
        (
            "menu-button",
            TreeNode::new(id("menu-button"), NodeKind::MenuButton),
        ),
        (
            "recorder",
            TreeNode::new(id("recorder"), NodeKind::ShortcutRecorder),
        ),
        ("radio", TreeNode::new(id("radio"), NodeKind::Radio)),
        ("fold", TreeNode::new(id("fold"), NodeKind::Fold)),
        ("link", TreeNode::new(id("link"), NodeKind::Link)),
        ("note", TreeNode::new(id("note"), NodeKind::Note)),
        ("info", TreeNode::new(id("info"), NodeKind::Info)),
        (
            "group-container",
            TreeNode::new(id("group"), NodeKind::Group)
                .with_child(TreeNode::new(id("group").child("btn"), NodeKind::Button)),
        ),
        (
            "list-container",
            TreeNode::new(id("list"), NodeKind::List)
                .with_child(TreeNode::new(id("list").child("btn"), NodeKind::Button)),
        ),
        (
            "table-container",
            TreeNode::new(id("table"), NodeKind::Table)
                .with_child(TreeNode::new(id("table").child("btn"), NodeKind::Button)),
        ),
        (
            "window-row-checkbox",
            TreeNode::new(id("row"), NodeKind::ListRow)
                .with_look(Look::WindowRow)
                .with_child(
                    TreeNode::new(id("row").child("says"), NodeKind::Group).with_child(
                        TreeNode::new(id("row").child("says").child("select"), NodeKind::Switch)
                            .with_look(Look::Checkbox),
                    ),
                )
                .with_child(TreeNode::new(id("row").child("controls"), NodeKind::Group)),
        ),
        (
            "monitor-button",
            TreeNode::new(id("monitors"), NodeKind::Group)
                .with_monitor_topology(MonitorTopology {
                    monitors: vec![MonitorRect {
                        id: 1,
                        name: "DP-1".into(),
                        connector: None,
                        x: 0,
                        y: 0,
                        width: 1920,
                        height: 1080,
                        active: true,
                        focused: true,
                    }],
                })
                .with_child(TreeNode::new(
                    id("monitors").keyed("monitor", "1"),
                    NodeKind::Chip,
                )),
        ),
        (
            "card-container",
            TreeNode::new(id("card"), NodeKind::Card)
                .with_child(TreeNode::new(id("card").child("btn"), NodeKind::Button)),
        ),
    ];
    let localizer = Localizer::with_locale("en");
    for (name, tree) in cases {
        let target = tree.id.clone();
        let model = PreferencesModel::new(&localizer);
        let (channel, _owner) = OwnerChannel::detached();
        let input = WinUiInit::new(model, OpenWindows::Unsupported, channel, SectionId::Spacing)
            .with_trees(vec![Tree::new(tree).expect("valid tree")])
            .with_focus_probe(target);
        let mut host = ComponentHost::mount(
            RecordingAdapter::new(),
            [component::<PreferencesWindow>("window", input)],
        );
        let (tx, rx) = std::sync::mpsc::channel();
        assert!(
            host.sender::<PreferencesWindow>(&"window".into())
                .unwrap()
                .send(Message::ReadFocusProbe(tx))
        );
        host.drain(100);
        assert!(
            rx.recv().expect("focus probe answers"),
            "{name}: render_with_focus never bound ElementRef"
        );
    }
}
