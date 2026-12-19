// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray popup as a WinUI `MenuFlyout` declaration, built from the same [`MenuPlan`] the
//! neutral tray tree decides (order, labels, enabled and chosen state, hints). Opening it at the
//! shell's icon position is `ApplicationContext::show_menu`; this module only declares it.

use crate::tray::menu::{MenuEntry, MenuPlan};
use std::rc::Rc;
use tessera_core::layout::LayoutId;
use tessera_ui::TrayAction;
use tessera_ui::tray::Mark;
use windows_reactor::{Key, Menu, MenuItem};

/// A flyout whose enabled commands run `on_action` once with their own action.
pub(crate) fn flyout_menu(
    plan: &MenuPlan<'_>,
    actions: Vec<TrayAction>,
    on_action: impl Fn(TrayAction) + 'static,
    icon_of: &dyn Fn(LayoutId) -> Option<String>,
) -> Menu {
    let mut inert = 0;
    let items = flyout_items(plan, &mut inert, icon_of);
    Menu::new(items, move |key: Key| {
        // Command keys are the 1-based integer ids of `plan_menu`; other keys carry no action.
        let chosen = (1..=actions.len()).find(|id| Key::from(*id) == key);
        if let Some(id) = chosen {
            on_action(actions[id - 1].clone());
        }
    })
}

/// The items of `plan` in order. `inert` numbers the entries that do nothing so each key stays
/// unique.
pub(crate) fn flyout_items(
    plan: &MenuPlan<'_>,
    inert: &mut usize,
    icon_of: &dyn Fn(LayoutId) -> Option<String>,
) -> Vec<MenuItem> {
    // One single-choice group per popup level, named once so its members exclude each other.
    let group: Rc<str> = next_key("radio-group", inert).into();
    plan.entries
        .iter()
        .map(|entry| match entry {
            MenuEntry::Separator => MenuItem::separator(next_key("separator", inert)),
            MenuEntry::Popup {
                label, plan: inner, ..
            } => {
                let key = next_key("submenu", inert);
                MenuItem::submenu(key, *label, flyout_items(inner, inert, icon_of))
            }
            MenuEntry::Command {
                label,
                id,
                grayed,
                checked,
                shortcut,
                mark,
                layout,
                ..
            } => {
                let key = match *id {
                    0 => Key::from(next_key("inert", inert)),
                    id => Key::from(id),
                };
                // shortcut: WinUI shows the hint inside the label (the reactor has no
                // accelerator-text field); upgrade when it gains one.
                let text = match shortcut {
                    Some(hint) => format!("{label}  {hint}"),
                    None => (*label).to_owned(),
                };
                let enabled = !*grayed && *id != 0;
                // The core decides the mark: a single-choice member is a radio, a checkable
                // action an on/off toggle even when unchecked, anything else is plain.
                let item = match (mark, enabled) {
                    (Mark::Radio, true) => MenuItem::radio(key, text, *checked, group.clone()),
                    (Mark::Radio, false) => {
                        MenuItem::disabled_radio(key, text, *checked, group.clone())
                    }
                    (Mark::Check, true) => MenuItem::toggle(key, text, *checked),
                    (Mark::Check, false) => MenuItem::disabled_toggle(key, text, *checked),
                    (Mark::Plain, true) => MenuItem::item(key, text),
                    (Mark::Plain, false) => MenuItem::disabled(key, text),
                };
                match layout.and_then(icon_of) {
                    Some(uri) => item.with_icon(uri),
                    None => item,
                }
            }
        })
        .collect()
}

fn next_key(kind: &str, counter: &mut usize) -> String {
    *counter += 1;
    format!("{kind}-{counter}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tray::menu::plan_menu;
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::{TrayAction, TrayMenuItem};

    fn labels(items: &[MenuItem]) -> Vec<String> {
        items
            .iter()
            .map(|item| match item {
                MenuItem::Item { label, .. }
                | MenuItem::Toggle { label, .. }
                | MenuItem::Radio { label, .. } => label.to_string(),
                MenuItem::Submenu { label, items, .. } => format!("{label}>{}", items.len()),
                MenuItem::Separator { .. } => "-".to_owned(),
            })
            .collect()
    }

    #[test]
    fn a_plan_keeps_its_order_depth_and_marks() {
        let items = [
            TrayMenuItem::disabled("State"),
            TrayMenuItem::separator(),
            TrayMenuItem::radio_submenu(
                "Layouts",
                vec![
                    ("Grid".to_owned(), TrayAction::SelectLayout(LayoutId::Grid)),
                    (
                        "Columns".to_owned(),
                        TrayAction::SelectLayout(LayoutId::Column),
                    ),
                ],
                0,
            ),
            TrayMenuItem::action("Quit", TrayAction::Quit),
        ];
        let mut actions = Vec::new();
        let plan = plan_menu(&items, &mut actions, &Localizer::with_locale("en"), &|_| {
            None
        });
        let mut inert = 0;
        let built = flyout_items(&plan, &mut inert, &|_| None);
        assert_eq!(labels(&built), ["State", "-", "Layouts>2", "Quit"]);
        assert!(
            matches!(&built[3], MenuItem::Item { key, enabled: true, .. } if *key == Key::from(3usize))
        );
        let MenuItem::Submenu { items: inner, .. } = &built[2] else {
            panic!("Layouts is a submenu");
        };
        let (
            MenuItem::Radio {
                group: first,
                checked: true,
                ..
            },
            MenuItem::Radio {
                group: second,
                checked: false,
                ..
            },
        ) = (&inner[0], &inner[1])
        else {
            panic!("single-choice members are radios: {inner:?}");
        };
        assert_eq!(first, second);
        assert!(matches!(&built[0], MenuItem::Item { enabled: false, .. }));
    }

    #[test]
    fn marks_follow_the_core_not_the_checked_state() {
        let items = [
            TrayMenuItem::checkbox("Arrange", false, TrayAction::ToggleTiling),
            TrayMenuItem::action("Preferences", TrayAction::OpenPreferences),
        ];
        let mut actions = Vec::new();
        let plan = plan_menu(&items, &mut actions, &Localizer::with_locale("en"), &|_| {
            None
        });
        let built = flyout_items(&plan, &mut 0, &|_| None);
        assert!(matches!(&built[0], MenuItem::Toggle { checked: false, .. }));
        assert!(matches!(&built[1], MenuItem::Item { .. }));
    }
}
