// SPDX-License-Identifier: GPL-3.0-or-later
//! The toolkit-neutral HUD card: the one visual contract every provider
//! translates, and the placement every provider shares.

use tessera_core::geometry::{Point, Rect};
use tessera_ui::hud::{HUD_CARD, HudColor, centered_origin};
use tessera_ui::toolkit::names::{Color, ColorSpec};

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("non-empty rectangle")
}

/// The thumbnail marks the main pane in a paned layout, the first window
/// otherwise, and nothing in a floating one .
#[test]
fn the_thumbnail_marks_the_main_windows() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::preview::tiles::hud_tiles;
    let mains = |layout| -> Vec<bool> { hud_tiles(layout).iter().map(|t| t.1).collect() };
    assert_eq!(mains(LayoutId::Tall), [true, false, false, false]);
    assert_eq!(mains(LayoutId::Column), [true, false, false, false]);
    assert!(mains(LayoutId::Floating).iter().all(|main| !main));
    assert!(!mains(LayoutId::Floating).is_empty());
}

/// The status menu draws 3 windows (thumb(id, 3)`); the card's 4 stay the
/// default.
#[test]
fn the_tiles_follow_the_window_count() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::preview::tiles::{hud_tiles, hud_tiles_for};
    let mains = |layout| -> Vec<bool> { hud_tiles_for(layout, 3).iter().map(|t| t.1).collect() };
    assert_eq!(mains(LayoutId::Tall), [true, false, false]);
    assert_eq!(hud_tiles_for(LayoutId::Tall, 4), hud_tiles(LayoutId::Tall));
}

/// The tiles sit 3 % of the canvas in from its edge and 3 % apart, per axis
/// (`thumb` defaults `pad = 3`, `gap = 3`).
#[test]
fn the_thumbnail_insets_and_spaces_its_tiles_by_the_default_pad_and_gap() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::preview::tiles::hud_tiles;
    let tiles = hud_tiles(LayoutId::Tall);
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let (main, _) = tiles[0];
    // pad 3 % + half the 3 % gap, of 160 across and 100 down.
    assert!(close(main.x, 7.2) && close(main.y, 4.5), "{main:?}");
    assert!(close(main.height, 91.0), "{main:?}");
    let (right, _) = tiles[1];
    assert!(close(right.x + right.width, 152.8), "{right:?}");
    assert!(
        close(right.x - (main.x + main.width), 4.8),
        "a 3 % gap across"
    );
    let (below, _) = tiles[2];
    assert!(
        close(below.y - (right.y + right.height), 3.0),
        "a 3 % gap down"
    );
}

#[test]
fn opaque_keeps_the_channels_and_drops_the_alpha() {
    let colour = HudColor {
        red: 24,
        green: 25,
        blue: 32,
        alpha_percent: 88,
    };
    assert_eq!(
        colour.opaque(),
        HudColor {
            red: 24,
            green: 25,
            blue: 32,
            alpha_percent: 100,
        }
    );
}

#[test]
fn the_card_centres_across_and_sits_at_44_percent_of_the_output_holding_the_focus() {
    let left = rect(-1920, 0, 1920, 1080);
    let right = rect(0, 0, 2560, 1440);
    let outputs = [left, right];

    // 1440 × 0.44 = 633 is the card's centre line: its top is half the card above.
    assert_eq!(
        centered_origin(&outputs, Point { x: 100, y: 100 }, 360, 100),
        Some(Point { x: 1100, y: 583 })
    );
    assert_eq!(
        centered_origin(&outputs, Point { x: -1, y: 0 }, 360, 100),
        Some(Point { x: -1140, y: 425 })
    );
}

#[test]
fn a_secondary_output_offset_on_both_axes_is_honoured() {
    let outputs = [rect(0, 0, 1920, 1080), rect(1920, -300, 1000, 800)];
    assert_eq!(
        centered_origin(&outputs, Point { x: 2000, y: -10 }, 400, 200),
        Some(Point { x: 2220, y: -48 })
    );
}

#[test]
fn no_origin_without_an_output_under_the_focus_or_when_the_card_overflows() {
    let outputs = [rect(0, 0, 300, 200)];

    assert_eq!(
        centered_origin(&outputs, Point { x: 5000, y: 5 }, 100, 100),
        None
    );
    assert_eq!(
        centered_origin(&outputs, Point { x: 5, y: 5 }, 301, 100),
        None
    );
    assert_eq!(
        centered_origin(&outputs, Point { x: 5, y: 5 }, 100, 201),
        None
    );
    // The tallest card stays under the top by what its badge stands out.
    assert_eq!(
        centered_origin(&outputs, Point { x: 5, y: 5 }, 300, 184),
        Some(Point { x: 0, y: 16 })
    );
    assert_eq!(
        centered_origin(&outputs, Point { x: 5, y: 5 }, 300, 185),
        None
    );
}

/// The card is translucent and reads in the overlay roles. The contrast of the resolved roles
/// over the backdrops belongs to the provider that looks the theme up.
#[test]
fn card_text_and_fill_are_overlay_roles() {
    let card = HUD_CARD;
    assert_eq!(card.background, ColorSpec::role(Color::Overlay).alpha(90));
    assert_eq!(card.text, ColorSpec::role(Color::OnOverlay));
    assert_eq!(card.detail.role, Color::OnOverlay);
    assert!(card.detail.alpha < 100, "the detail is the dimmer line");
}

/// More contrast changes what the card is painted with and nothing else: nothing shows through,
/// each text has 7:1 and the outline 4.5:1 on the ground.
#[test]
fn a_system_that_asks_for_more_contrast_gets_the_stronger_card() {
    use tessera_ui::EnvironmentAppearance;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::names::ColorScheme;
    use tessera_ui::wcag::contrast_ratio;

    struct Asks(bool);
    impl EnvironmentAppearance for Asks {
        fn color_scheme(&self) -> ColorScheme {
            ColorScheme::Dark
        }
        fn prefers_high_contrast(&self) -> bool {
            self.0
        }
    }

    let drawn = DrawnValues::DEFAULT;
    assert_eq!(drawn.for_notice(&Asks(false)), drawn);

    let strong = drawn.for_notice(&Asks(true));
    let card = strong.hud;
    assert_eq!(card.background, ColorSpec::role(Color::Overlay));
    assert_eq!(card.border_width, 1);
    let ground = card.background.resolve(true);
    let ground = [ground.red, ground.green, ground.blue].map(f64::from);
    let on_ground = |spec: ColorSpec| {
        let color = spec.resolve(true);
        let share = f64::from(color.alpha_percent) / 100.0;
        let ink = [color.red, color.green, color.blue].map(f64::from);
        contrast_ratio(
            std::array::from_fn(|i| ink[i] * share + ground[i] * (1.0 - share)),
            ground,
        )
    };
    assert!(on_ground(card.text) >= 7.0, "the title and the outline");
    assert!(on_ground(card.detail) >= 7.0, "the second line");

    let mut painted_as_before = strong;
    painted_as_before.hud.background = drawn.hud.background;
    painted_as_before.hud.detail = drawn.hud.detail;
    painted_as_before.hud.border_width = drawn.hud.border_width;
    assert_eq!(painted_as_before, drawn, "no size, place or time changes");
}

/// The layout card: the name alone in the title, then where it
/// applies and, when asked for, how many windows are there.
mod layout_card {
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::hud::HudNotice;

    fn card(
        locale: &str,
        place: Option<&str>,
        windows: Option<usize>,
    ) -> (String, Option<String>, String) {
        let notice = HudNotice::layout_card(
            LayoutId::Tall,
            place,
            windows,
            &Localizer::with_locale(locale),
        );
        assert_eq!(notice.layout, Some(LayoutId::Tall));
        (
            notice.title.clone().expect("a layout card has a title"),
            notice.detail.clone(),
            notice.text.clone(),
        )
    }

    #[test]
    fn the_title_is_the_layout_name_without_a_prefix() {
        let (title, _, _) = card("pt-BR", Some("Trabalho"), None);
        assert_eq!(title, "Principal à esquerda");
        let (title, _, _) = card("en", Some("Work"), None);
        assert_eq!(title, "Main on left");
    }

    #[test]
    fn the_second_line_names_the_place_and_the_count() {
        assert_eq!(
            card("pt-BR", Some("Trabalho"), Some(5)).1.as_deref(),
            Some("Trabalho · 5 janelas")
        );
        assert_eq!(
            card("en", Some("Work"), Some(5)).1.as_deref(),
            Some("Work · 5 windows")
        );
    }

    #[test]
    fn the_count_is_singular_for_one_window() {
        assert_eq!(
            card("pt-BR", Some("DP-2"), Some(1)).1.as_deref(),
            Some("DP-2 · 1 janela")
        );
        assert_eq!(card("en", None, Some(1)).1.as_deref(), Some("1 window"));
    }

    #[test]
    fn without_the_count_the_second_line_is_the_place_alone() {
        assert_eq!(
            card("pt-BR", Some("Trabalho"), None).1.as_deref(),
            Some("Trabalho")
        );
    }

    #[test]
    fn without_place_or_count_there_is_no_second_line() {
        let (_, detail, summary) = card("pt-BR", None, None);
        assert_eq!(detail, None);
        assert_eq!(summary, "Layout: Principal à esquerda");
        // A blank name is no place.
        assert_eq!(card("pt-BR", Some("  "), None).1, None);
    }

    /// A reader, and a surface that draws text only, gets one line that still
    /// says it is a layout: the card's thumbnail says so to everyone else.
    #[test]
    fn the_whole_line_says_layout_name_and_context() {
        assert_eq!(
            card("pt-BR", Some("Trabalho"), Some(2)).2,
            "Layout: Principal à esquerda (Trabalho · 2 janelas)"
        );
        assert_eq!(
            card("en", Some("Work"), Some(1)).2,
            "Layout: Main on left (Work · 1 window)"
        );
    }

    /// Every shipped catalog renders the card whole: no raw id, no placeable.
    #[test]
    fn every_locale_renders_the_card() {
        for locale in tessera_i18n::shipped_locales() {
            for windows in [1, 2, 5] {
                let (title, detail, summary) = card(locale, Some("A1"), Some(windows));
                let detail = detail.expect("a second line");
                for text in [&title, &detail, &summary] {
                    assert!(
                        !text.contains('{') && !text.contains("hud-"),
                        "{locale}: {text}"
                    );
                }
                assert!(detail.contains("A1"), "{locale}: {detail}");
                assert!(detail.contains(&windows.to_string()), "{locale}: {detail}");
                assert!(summary.contains(&title), "{locale}: {summary}");
            }
        }
    }
}

mod status_banner_layout {
    use tessera_ui::toolkit::component::{Look, NodeKind, Symbol, Tree, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::{
        Axis, Compact, Direction, Size, TranslationTable, Viewport, solve,
    };
    use tessera_ui::toolkit::names::Measure;

    use tessera_ui_test_support::test_support::TestTable as Table;

    #[test]
    fn status_banner_glyph_spacing_uses_the_layout_icon_metric_in_both_forms() {
        let table = Table;
        let drawn = DrawnValues::DEFAULT;
        for compact in [false, true] {
            let id = NodeId::root(Surface::Preferences);
            let text_id = id.child("text");
            let mut banner = TreeNode::new(id.clone(), NodeKind::Banner)
                .with_symbol(Symbol::Warning)
                .with_child(TreeNode::new(text_id.clone(), NodeKind::Note))
                .with_look(Look::StatusBanner);
            banner.layout.axis = Axis::Horizontal;
            banner.layout.compact = Compact::Stack;
            banner.layout.gap = None;
            banner.layout.pad = None;

            let frames = solve(
                &Tree::new(banner).expect("unique ids"),
                &table,
                Viewport {
                    size: Size {
                        width: 200,
                        height: 200,
                    },
                    compact,
                },
                Direction::Ltr,
                &drawn,
                |_, _| Size {
                    width: 10,
                    height: 10,
                },
            );
            let frame = |id: &NodeId| {
                &frames
                    .iter()
                    .find(|frame| &frame.id == id)
                    .expect("frame for node")
                    .rect
            };
            assert_eq!(
                frame(&text_id).x - frame(&id).x,
                drawn.banner.padding_inline
                    + table.metric(Measure::IconSide)
                    + drawn.banner_icon_gap
            );
        }
    }
}
