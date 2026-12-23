// SPDX-License-Identifier: GPL-3.0-or-later
//! Realizes the shared tray plan as ksni (dbusmenu) entries.

use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::{Mark, MenuEntry, TrayAction, TrayMenuItem, plan_menu};

use super::pixmap::thumbnail_png;

/// What a menu entry of a ksni tray reports its activation to.
#[doc(hidden)]
pub trait Activate {
    fn activate(&mut self, action: TrayAction);
}

/// Escapes `_` so ksni does not treat it as a mnemonic marker.
fn escape_mnemonic(label: &str) -> String {
    label.replace('_', "__")
}

#[doc(hidden)]
pub fn map_menu<T: Activate + 'static>(
    items: &[TrayMenuItem],
    drawn: &DrawnValues,
) -> Vec<ksni::MenuItem<T>> {
    let (entries, actions) = plan_menu(items);
    map_entries(&entries, &actions, drawn)
}

/// SNI represents contiguous radio items as one native group.
fn map_entries<T: Activate + 'static>(
    mut entries: &[MenuEntry<'_>],
    actions: &[TrayAction],
    drawn: &DrawnValues,
) -> Vec<ksni::MenuItem<T>> {
    let mut mapped = Vec::with_capacity(entries.len());
    let radio = |entry: &MenuEntry<'_>| {
        matches!(
            entry,
            MenuEntry::Item {
                mark: Mark::Radio,
                ..
            }
        )
    };
    while let Some((first, rest)) = entries.split_first() {
        if radio(first) {
            let count = 1 + rest.iter().take_while(|entry| radio(entry)).count();
            let (group, rest) = entries.split_at(count);
            mapped.push(to_ksni_radio_group(group, actions, drawn));
            entries = rest;
        } else {
            mapped.push(to_ksni_item(first, actions, drawn));
            entries = rest;
        }
    }
    mapped
}

fn to_ksni_radio_group<T: Activate + 'static>(
    entries: &[MenuEntry<'_>],
    actions: &[TrayAction],
    drawn: &DrawnValues,
) -> ksni::MenuItem<T> {
    let mut selected = entries.len();
    let mut options = Vec::with_capacity(entries.len());
    let mut commands = Vec::with_capacity(entries.len());
    for entry in entries {
        let MenuEntry::Item {
            title,
            enabled,
            checked,
            tag,
            layout,
            attention,
            ..
        } = entry
        else {
            unreachable!("a radio entry is a menu item");
        };
        if *checked && selected == entries.len() {
            selected = options.len();
        }
        commands.push(tag.map(|tag| actions[tag as usize].clone()));
        options.push(ksni::menu::RadioItem {
            label: escape_mnemonic(title),
            enabled: *enabled,
            icon_data: layout.map_or_else(Vec::new, |layout| thumbnail_png(layout, drawn)),
            disposition: disposition(*attention),
            ..Default::default()
        });
    }
    ksni::menu::RadioGroup {
        selected,
        select: Box::new(move |tray: &mut T, index: usize| {
            if let Some(Some(action)) = commands.get(index) {
                tray.activate(action.clone());
            }
        }),
        options,
    }
    .into()
}

fn disposition(attention: Option<&str>) -> ksni::menu::Disposition {
    if attention.is_some() {
        ksni::menu::Disposition::Warning
    } else {
        ksni::menu::Disposition::Normal
    }
}

fn to_ksni_item<T: Activate + 'static>(
    entry: &MenuEntry<'_>,
    actions: &[TrayAction],
    drawn: &DrawnValues,
) -> ksni::MenuItem<T> {
    use ksni::menu::{CheckmarkItem, StandardItem, SubMenu};

    let MenuEntry::Item {
        title,
        enabled,
        checked,
        mark,
        tag,
        shortcut,
        submenu,
        attention,
        ..
    } = entry
    else {
        return ksni::MenuItem::Separator;
    };
    let label = escape_mnemonic(title);
    let disposition = disposition(*attention);
    if let Some(children) = submenu {
        return SubMenu {
            label,
            enabled: *enabled,
            submenu: map_entries(children, actions, drawn),
            disposition,
            ..Default::default()
        }
        .into();
    }
    let action = tag.map(|tag| actions[tag as usize].clone());
    let enabled = *enabled && action.is_some();
    let activate = Box::new(move |tray: &mut T| {
        if let Some(action) = &action {
            tray.activate(action.clone());
        }
    });
    let shortcut = shortcut
        .iter()
        .map(|shortcut| {
            if *drawn == DrawnValues::for_design(tessera_ui::Design::Kde) {
                shortcut.qt_menu_keys()
            } else {
                shortcut.dbusmenu_keys()
            }
        })
        .collect();
    if *mark == Mark::Check {
        CheckmarkItem {
            label,
            enabled,
            checked: *checked,
            shortcut,
            disposition,
            activate,
            ..Default::default()
        }
        .into()
    } else {
        StandardItem {
            label,
            enabled,
            shortcut,
            disposition,
            activate,
            ..Default::default()
        }
        .into()
    }
}
