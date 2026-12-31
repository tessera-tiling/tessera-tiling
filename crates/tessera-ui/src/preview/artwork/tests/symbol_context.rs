// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::toolkit::{
    component::{NodeKind, SymbolInk, TreeNode},
    factory::{Position, ResolvedNode},
    id::{NodeId, Surface},
    layout::{Rect, SizeRule, TranslationTable},
    names::{Color, ColorScheme, DefaultThemePalette, Measure},
};
use tessera_ui_test_support::{assert_eq, assert_ne};
struct Table;
impl TranslationTable for Table {
    fn spacing(&self, _: crate::toolkit::names::Spacing) -> u32 {
        0
    }
    fn control_size(&self, _: crate::toolkit::names::ControlSize) -> u32 {
        0
    }
    fn text(&self, _: crate::toolkit::names::Text) -> u32 {
        0
    }
    fn metric(&self, name: Measure) -> u32 {
        match name {
            Measure::SidebarWidth => 200,
            Measure::NavIconSize => 18,
            _ => 16,
        }
    }
    fn rule_row_step(&self) -> u32 {
        0
    }
    fn one_control(&self, _: crate::toolkit::component::Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn page_head_in_list(&self) -> bool {
        false
    }
    fn shell_frame(&self, _: crate::toolkit::layout::ShellFrame) -> u32 {
        0
    }
}

fn node(symbol: Symbol) -> ResolvedNode {
    let tree =
        TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Diagram).with_symbol(symbol);
    ResolvedNode::of(
        &tree,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 16,
            height: 16,
        }),
        &tessera_i18n::Localizer::with_locale("en"),
        DrawnValues::DEFAULT.into(),
    )
}

fn context(node: &ResolvedNode, rtl: bool) -> SymbolPictureContext {
    SymbolPictureContext::of(
        node,
        &DefaultThemePalette,
        ColorScheme::Light,
        true,
        crate::Design::Gnome,
        rtl,
        2.0,
        &Table,
    )
}

#[test]
fn resolves_ink_and_background_by_role_and_state() {
    let mut n = node(Symbol::Copy);
    for (surface, expected) in [
        (Color::WindowBackground, Color::Text),
        (Color::Selection, Color::OnSelection),
        (Color::Accent, Color::OnAccent),
    ] {
        n.surface_color = crate::toolkit::names::ColorSpec::role(surface);
        let c = context(&n, false);
        let rgb = expected.srgb(false);
        assert_eq!(c.artwork.foreground, PreviewColor(rgb[0], rgb[1], rgb[2]));
        let rgb = surface.srgb(false);
        assert_eq!(c.background, PreviewColor(rgb[0], rgb[1], rgb[2]));
    }
    n.enabled = false;
    let rgb = Color::DisabledText.srgb(false);
    assert_eq!(
        context(&n, false).artwork.foreground,
        PreviewColor(rgb[0], rgb[1], rgb[2])
    );
    n.layout.ink = Some(Color::Warning);
    let rgb = Color::Warning.srgb(false);
    assert_eq!(
        context(&n, false).artwork.foreground,
        PreviewColor(rgb[0], rgb[1], rgb[2])
    );
    n.symbol_ink = Some(SymbolInk::Brand);
    assert_eq!(
        context(&n, false).artwork.foreground,
        crate::brand::LIGHT.brand
    );
}

#[test]
fn resolves_size_direction_and_native_symbols() {
    let mut n = node(Symbol::Copy);
    let side = f64::from(Table.metric(Measure::IconSide));
    assert_eq!(context(&n, false).artwork.size, (side, side));
    n.layout.size = SizeRule::Metric(Measure::IconSide);
    assert_eq!(context(&n, true).artwork.size, (side, side));
    n.layout.size = SizeRule::Metric(Measure::SidebarWidth);
    assert_eq!(context(&n, false).artwork.size, (side, side));
    assert!(context(&n, true).artwork.rtl);
    n.symbol = Some(Symbol::Grip);
    assert_eq!(context(&n, false).artwork.size, (12.0, 16.0));
    for symbol in [
        Symbol::Regex,
        Symbol::BenefitArrange,
        Symbol::BenefitNoRecording,
        Symbol::BenefitLocal,
    ] {
        n.symbol = Some(symbol);
        assert!(n.symbol_picture(context(&n, false)).is_none());
    }
}

#[test]
fn symbol_source_is_send_and_preserves_the_picture() {
    fn send<T: Send>() {}
    send::<SymbolPictureSource>();
    let n = node(Symbol::Copy);
    let source = SymbolPictureSource::of(&n);
    let direct = n.symbol_picture(context(&n, true)).unwrap().raster();
    let copied = source
        .picture(
            &DefaultThemePalette,
            ColorScheme::Light,
            true,
            crate::Design::Gnome,
            true,
            2.0,
            &Table,
        )
        .unwrap()
        .raster();
    assert_eq!(direct, copied);
}

#[test]
fn hud_title_uses_its_declared_sign_size() {
    let mut n = node(Symbol::Level(Level::Warning));
    n.id = NodeId::root(Surface::Hud);
    n.drawn_text = Some(crate::toolkit::names::DrawnText::HudTitle);
    assert_eq!(
        context(&n, false).artwork.size,
        (f64::from(n.drawn.hud.sign), f64::from(n.drawn.hud.sign))
    );
}

/// The card is dark in both schemes, so its sign is fitted to the card and not to the window.
#[test]
fn more_contrast_leaves_the_sign_of_a_hud_card_its_colour() {
    use crate::toolkit::realize::{Placement, resolve_tree};
    for level in [Level::Warning, Level::Failure] {
        let tree = crate::hud::Hud::tree(&crate::hud::HudNotice::told(level, "Not saved"));
        let nodes = resolve_tree(
            &tree,
            &DrawnValues::DEFAULT,
            &tessera_i18n::Localizer::with_locale("en"),
            Placement::Containers,
            false,
        )
        .unwrap();
        let title = nodes
            .iter()
            .find(|node| node.symbol == Some(Symbol::Level(level)))
            .unwrap();
        let body = |scheme, high_contrast| {
            let context = SymbolPictureContext::of(
                title,
                &DefaultThemePalette,
                scheme,
                high_contrast,
                crate::Design::Gnome,
                false,
                1.0,
                &Table,
            );
            let raster = title.symbol_picture(context).unwrap().raster().unwrap();
            let pixels = raster.rgba.as_chunks::<4>().0;
            pixels
                .iter()
                .filter(|pixel| pixel[3] == 255)
                .max_by_key(|pixel| pixel[..3].iter().map(|c| u32::from(*c)).sum::<u32>())
                .copied()
        };
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            assert_eq!(
                body(scheme, true),
                body(scheme, false),
                "{level:?} {scheme:?}"
            );
        }
    }
}

/// The mark on the edge of a card is drawn at the size it is shown at, not enlarged from the
/// size of an icon.
#[test]
fn the_mark_of_a_hud_card_is_drawn_at_the_size_of_the_badge() {
    let mut n = node(Symbol::BrandMark);
    n.id = NodeId::root(Surface::Hud);
    let context = context(&n, false);
    let side = crate::hud::BADGE.image;
    assert_eq!(context.artwork.size, (f64::from(side), f64::from(side)));
    let raster = n.symbol_picture(context).unwrap().raster().unwrap();
    assert_eq!(raster.width, 2 * side as usize);
}

#[test]
fn selected_navigation_uses_the_drawn_wash_and_navigation_metric() {
    let mut n = node(Symbol::Section(crate::SectionId::About));
    n.kind = NodeKind::NavItem;
    n.state = crate::toolkit::component::NodeState::Checked(true);
    n.surface_color = crate::toolkit::names::ColorSpec::role(Color::Sidebar);
    n.drawn = DrawnValues::for_design(crate::Design::Windows).into();
    let c = context(&n, false);
    assert_eq!(c.artwork.size, (18.0, 18.0));
    let background = Color::Sidebar.srgb(false);
    let text = Color::Text.srgb(false);
    let alpha = u32::from(n.drawn.sidebar_selection.fill_alpha_light);
    let expected = std::array::from_fn::<_, 3, _>(|i| {
        ((u32::from(text[i]) * alpha + u32::from(background[i]) * (255 - alpha) + 127) / 255) as u8
    });
    assert_eq!(
        c.background,
        PreviewColor(expected[0], expected[1], expected[2])
    );
    assert_eq!(
        c.artwork.foreground,
        PreviewColor(text[0], text[1], text[2])
    );
}

#[test]
fn an_open_fold_draws_another_picture_than_a_closed_one() {
    let picture = |open| {
        let mut n = node(Symbol::Disclosure);
        n.kind = NodeKind::Fold;
        n.state = crate::toolkit::component::NodeState::Checked(open);
        n.symbol_picture(context(&n, false)).unwrap()
    };
    let (closed, open) = (picture(false), picture(true));
    assert_ne!(closed.key, open.key);
    assert_ne!(closed.raster(), open.raster());
}
