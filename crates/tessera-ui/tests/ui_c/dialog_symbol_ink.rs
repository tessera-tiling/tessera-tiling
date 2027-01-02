// SPDX-License-Identifier: GPL-3.0-or-later
//! The ink of a symbol in a Windows dialog, on the ground the prototype gives a dialog.

use tessera_i18n::Localizer;
use tessera_ui::Design;
use tessera_ui::hud::HudColor;
use tessera_ui::preview::PreviewColor;
use tessera_ui::preview::artwork::SymbolPictureContext;
use tessera_ui::toolkit::component::{NodeKind, Symbol, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::names::{Color, ColorScheme, ThemePalette};
use tessera_ui::toolkit::realize::{Placement, resolve_tree};
use tessera_ui::wcag::{contrast_ratio, minimum_contrast};
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_test_support::assert_eq;

struct WindowsTable;

impl ThemePalette for WindowsTable {
    fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
        let [red, green, blue, _] = Win32Translation::role(role, scheme.is_dark()).to_le_bytes();
        HudColor {
            red,
            green,
            blue,
            alpha_percent: 100,
        }
    }
}

#[rstest::rstest]
#[case::light(ColorScheme::Light, PreviewColor(0xf3, 0xf3, 0xf3))]
#[case::dark(ColorScheme::Dark, PreviewColor(0x20, 0x20, 0x20))]
fn every_ink_of_a_symbol_reads_on_a_windows_dialog(
    #[case] scheme: ColorScheme,
    #[case] window: PreviewColor,
) {
    let drawn = DrawnValues::for_design(Design::Windows);
    let root = NodeId::root(Surface::Preferences);
    for dialog in [NodeKind::Sheet, NodeKind::Dialog, NodeKind::Question] {
        let tree = Tree::new(TreeNode::new(root.clone(), dialog).with_child(
            TreeNode::new(root.child("symbol"), NodeKind::Diagram).with_symbol(Symbol::Copy),
        ))
        .unwrap();
        let mut nodes = resolve_tree(
            &tree,
            &drawn,
            &Localizer::with_locale("en"),
            Placement::Containers,
            false,
        )
        .unwrap();
        let symbol = nodes
            .iter_mut()
            .find(|node| node.id == root.child("symbol"))
            .unwrap();
        for ink in [
            None,
            Some(Color::SecondaryText),
            Some(Color::Accent),
            Some(Color::Danger),
            Some(Color::Success),
            Some(Color::Warning),
        ] {
            symbol.layout.ink = ink;
            let context = SymbolPictureContext::of(
                symbol,
                &WindowsTable,
                scheme,
                false,
                Design::Windows,
                false,
                1.0,
                &Win32Translation,
            );
            // `.sheet { background: var(--win) }`
            assert_eq!(context.background, window);
            let bytes = |color: PreviewColor| [color.0, color.1, color.2].map(f64::from);
            let ratio =
                contrast_ratio(bytes(context.artwork.foreground), bytes(context.background));
            let least = minimum_contrast(ink.unwrap_or(Color::Text), false).unwrap();
            assert!(ratio >= least, "{dialog:?} {ink:?}: {ratio:.2}:1");
        }
    }
}
