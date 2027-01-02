// SPDX-License-Identifier: GPL-3.0-or-later
//! The verdict of the rule tester reports a success, and the scheme fills every level with
//! the accent-soft fill: the active theme accent softened toward the window background, never a
//! brand value. The level stays on the node's text and badge, so a verdict never shares a fill
//! with a failure strip.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::hud::HudColor;
use tessera_ui::preferences::pages::rules;
use tessera_ui::preferences::{OpenWindowRow, OpenWindows, PreferencesModel, RulesState};
use tessera_ui::toolkit::component::{Level, NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::names::{
    Color, ColorMix, ColorScheme, ColorSpec, DefaultThemePalette, ThemePalette,
};
use tessera_ui::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio};

fn verdict_node() -> TreeNode {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let model = PreferencesModel::new(&localizer);
    let window = OpenWindowRow {
        identity: Default::default(),
        app: "org.mozilla.firefox".to_owned(),
        app_name: Some("Firefox".to_owned()),
        instance: "navigator".to_owned(),
        title: Some("Mozilla Firefox".to_owned()),
        size: None,
        placement: None,
        workspace: None,
    };
    let state = RulesState::new(
        model.clone(),
        localizer,
        Rc::new(move || OpenWindows::Listed(vec![window.clone()])),
        None,
    );
    let window = NodeId::root(Surface::Preferences).child("window");
    let content = window.child("content");
    let page = rules::page(&content, &state, &model, None, None);
    let tree = Tree::new(
        TreeNode::new(window, NodeKind::Window)
            .with_child(TreeNode::new(content.clone(), NodeKind::Page).with_child(page)),
    )
    .expect("the page ids are unique and nested");
    tree.get(&rules::page_id(&content).child("test").child("verdict"))
        .expect("the tester shows a verdict")
        .clone()
}

/// The live region has a name with the words its lines draw, so a reader hears the result.
#[test]
fn the_verdict_is_named_by_the_words_of_its_lines() {
    let node = verdict_node();
    let english = tessera_i18n::Localizer::with_locale("en");
    let said = node
        .accessible_name
        .as_ref()
        .expect("the result has a name")
        .resolve(&english);
    let drawn: Vec<String> = node
        .nodes()
        .filter(|part| matches!(part.id.name(), Some("what" | "why")))
        .filter_map(|part| part.text.as_ref())
        .map(|text| text.resolve(&english))
        .collect();
    assert!(!drawn.is_empty(), "the result has lines");
    for words in drawn {
        assert!(said.contains(&words), "{words:?} is not in {said:?}");
    }
}

#[test]
fn the_verdict_fills_with_the_accent_soft_fill_at_every_level() {
    let node = verdict_node();
    assert_eq!(node.level, Level::Success);
    for scheme in [DrawnValues::DEFAULT.dark, DrawnValues::DEFAULT.light] {
        for level in [Level::Success, Level::Failure, Level::Info] {
            assert_eq!(
                scheme.verdict_fill(level),
                scheme.accent_soft,
                "{level:?} fills accent-soft"
            );
        }
        assert_eq!(scheme.accent_soft.role, Color::Accent);
        assert_eq!(
            scheme.accent_soft.mix,
            Some(ColorMix {
                with: Color::WindowBackground,
                percent: 80,
            })
        );
    }
}

/// A synthetic theme with a non-teal accent: the verdict fill must follow it.
struct OrangeAccent;

impl ThemePalette for OrangeAccent {
    fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
        if role == Color::Accent {
            return HudColor {
                red: 0xc2,
                green: 0x41,
                blue: 0x0f,
                alpha_percent: 100,
            };
        }
        DefaultThemePalette.color(role, scheme)
    }
}

#[test]
fn the_verdict_fill_follows_a_synthetic_non_teal_accent() {
    for scheme in [ColorScheme::Dark, ColorScheme::Light] {
        let soft = DrawnValues::DEFAULT.dark.accent_soft;
        let resolved = soft.resolve_with(&OrangeAccent, scheme);
        let plain = soft.resolve_with(&DefaultThemePalette, scheme);
        assert_ne!(resolved, plain, "the fill follows the active accent");
        assert_ne!(
            (resolved.red, resolved.green, resolved.blue),
            (0x16, 0x40, 0x3c),
            "no brand soft in {scheme:?}"
        );
        assert_ne!(
            (resolved.red, resolved.green, resolved.blue),
            (0xd5, 0xf0, 0xec),
            "no brand soft in {scheme:?}"
        );
    }
}

/// The title of a selected row of the Layouts page reads at WCAG AA on the fill the core
/// declares for it: the picked list row (the text colour at `layouts.selected_fill_percent`
/// over the card it sits in) and the selected gallery card (the accent-soft fill, which the
/// GTK look gives `flowboxchild.layout-card:selected` in `style/rules.rs`). Both hold whatever
/// the active accent is; the painted GTK-theme check is `the_layout_card_title_meets_wcag_in_
/// both_schemes` of the display suite.
#[test]
fn the_selected_row_titles_meet_wcag_on_their_fills() {
    fn px(color: HudColor) -> [f64; 3] {
        [
            f64::from(color.red),
            f64::from(color.green),
            f64::from(color.blue),
        ]
    }
    for palette in [&DefaultThemePalette as &dyn ThemePalette, &OrangeAccent] {
        for scheme in [ColorScheme::Dark, ColorScheme::Light] {
            let ink = px(ColorSpec::role(Color::Text).resolve_with(palette, scheme));
            let picked = DrawnValues::DEFAULT.selected_fill();
            let share = f64::from(picked.percent) / 100.0;
            let frame = px(ColorSpec::role(Color::Card).resolve_with(palette, scheme));
            let over_frame: [f64; 3] =
                std::array::from_fn(|i| ink[i] * share + frame[i] * (1.0 - share));
            let soft = px(DrawnValues::DEFAULT
                .dark
                .accent_soft
                .resolve_with(palette, scheme));
            for (what, fill) in [
                ("the picked list row", over_frame),
                ("the selected gallery card", soft),
            ] {
                let measured = contrast_ratio(ink, fill);
                assert!(
                    measured >= AA_NORMAL_TEXT_RATIO,
                    "{scheme:?} {what}: the title reads {measured:.2}:1, needs {AA_NORMAL_TEXT_RATIO}:1"
                );
            }
        }
    }
}

/// The GNOME default theme: the blue accent over the GTK window ink and background.
struct GnomeBlue;

impl ThemePalette for GnomeBlue {
    fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
        let dark = scheme == ColorScheme::Dark;
        let [red, green, blue] = match role {
            Color::Accent if dark => [0x78, 0xae, 0xed],
            Color::Accent => [0x35, 0x84, 0xe4],
            Color::Text if dark => [0xff, 0xff, 0xff],
            Color::Text => [0x2e, 0x34, 0x36],
            Color::WindowBackground if dark => [0x24, 0x24, 0x24],
            Color::WindowBackground => [0xff, 0xff, 0xff],
            _ => return DefaultThemePalette.color(role, scheme),
        };
        HudColor {
            red,
            green,
            blue,
            alpha_percent: 100,
        }
    }
}

/// Every text of the verdict reads at WCAG AA on the verdict fill, whatever the accent: the ink
/// its node declares, or the secondary ink of a note (the text colour at its emphasis share).
#[test]
fn every_verdict_text_reads_at_aa_on_the_verdict_fill_for_any_accent() {
    fn texts(node: &TreeNode, out: &mut Vec<(NodeId, Color)>) {
        if node.text.is_some() {
            let ink = node.layout.ink.unwrap_or(match node.kind {
                NodeKind::Note => Color::SecondaryText,
                _ => Color::Text,
            });
            out.push((node.id.clone(), ink));
        }
        for child in &node.children {
            texts(child, out);
        }
    }
    let mut found = Vec::new();
    texts(&verdict_node(), &mut found);
    assert!(!found.is_empty(), "the verdict shows text");
    let px = |color: HudColor| [color.red, color.green, color.blue].map(f64::from);
    for palette in [
        &DefaultThemePalette as &dyn ThemePalette,
        &OrangeAccent,
        &GnomeBlue,
    ] {
        for scheme in [ColorScheme::Dark, ColorScheme::Light] {
            let values = match scheme {
                ColorScheme::Dark => DrawnValues::DEFAULT.dark,
                ColorScheme::Light => DrawnValues::DEFAULT.light,
            };
            let fill = px(values
                .verdict_fill(Level::Success)
                .resolve_with(palette, scheme));
            let text = px(ColorSpec::role(Color::Text).resolve_with(palette, scheme));
            for (id, ink) in &found {
                let ink = match ink.emphasis_percent() {
                    Some(share) => {
                        let share = f64::from(share) / 100.0;
                        std::array::from_fn(|i| text[i] * share + fill[i] * (1.0 - share))
                    }
                    None => px(ColorSpec::role(*ink).resolve_with(palette, scheme)),
                };
                let measured = contrast_ratio(ink, fill);
                assert!(
                    measured >= AA_NORMAL_TEXT_RATIO,
                    "{scheme:?} {id:?}: reads {measured:.2}:1 on the verdict fill, needs {AA_NORMAL_TEXT_RATIO}:1"
                );
            }
        }
    }
}
