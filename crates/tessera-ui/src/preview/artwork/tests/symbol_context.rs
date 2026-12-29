// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::toolkit::{
    component::{NodeKind, SymbolInk, TreeNode},
    factory::{Position, ResolvedNode},
    id::{NodeId, Surface},
    layout::{Rect, SizeRule, TranslationTable},
    names::{Color, ColorScheme, DefaultThemePalette, Measure},
};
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
        if name == Measure::SidebarWidth {
            200
        } else {
            16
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
