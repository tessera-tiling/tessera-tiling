// SPDX-License-Identifier: GPL-3.0-or-later
//! Every label and the tooltip of the tray menu resolve in every shipped locale.

use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::tray::{TrayLayoutPlace, TrayMenuItem, TrayMenuModel};

mod common;

use common::tray_tree::TreeItems;

fn labels(items: &[TrayMenuItem], found: &mut Vec<String>) {
    for item in items {
        if !item.is_separator() {
            found.push(item.label.clone());
        }
        labels(item.children(), found);
    }
}

#[test]
fn every_tray_label_and_the_tooltip_resolve_in_every_shipped_locale() {
    let cycle = vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Column];
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for on in [true, false] {
            let model = TrayMenuModel::new(on, LayoutId::Tall, cycle.clone())
                .with_layout_place(Some(TrayLayoutPlace::Monitor("DELL U2720Q".into())));
            let mut found = vec![model.tooltip(&localizer)];
            labels(&model.tree_items(&localizer), &mut found);
            for label in found {
                assert!(
                    !label.trim().is_empty() && !label.starts_with("ui-"),
                    "{locale}: '{label}' does not resolve"
                );
                assert!(
                    !label.contains(['\u{2068}', '\u{2069}']),
                    "{locale}: '{label}' carries bidi isolates"
                );
            }
        }
    }
}
