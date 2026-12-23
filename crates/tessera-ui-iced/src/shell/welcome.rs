// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Item, NodeId, a11y};
use crate::surface_draw::Widget;
use tessera_ui::preferences::welcome;

#[test]
fn welcome_window_keyboard_cycles_enabled_controls() {
    let login = welcome::id().child("login");
    let later = welcome::id().child("footer").child("later");
    let main = welcome::main_button();
    let controls = [&login, &later, &main];
    assert_eq!(advance(&controls, None, false), Some(&main));
    assert_eq!(advance(&controls, Some(&main), false), Some(&login));
    assert_eq!(advance(&controls, Some(&login), true), Some(&main));
    assert_eq!(advance(&controls[..2], Some(&main), false), Some(&later));
    assert_eq!(advance(&[], None, true), None);
}

pub(super) fn advance<'a>(
    ids: &[&'a NodeId],
    current: Option<&NodeId>,
    reverse: bool,
) -> Option<&'a NodeId> {
    if !current.is_some_and(|id| ids.contains(&id)) {
        return ids
            .iter()
            .copied()
            .find(|id| id.name() == Some("cancel"))
            .or_else(|| ids.last().copied());
    }
    super::focus::step(ids, current, reverse)
}

pub(super) fn controls(items: &[Item]) -> Vec<&NodeId> {
    let root = welcome::id();
    let mut ids: Vec<_> = items
        .iter()
        .filter(|item| {
            a11y::focusable(item)
                && item.id.is_under(&root)
                && matches!(
                    item.widget,
                    Widget::Button(_) | Widget::Check { .. } | Widget::Switch(_)
                )
        })
        .map(|item| &item.id)
        .collect();
    ids.sort_by_key(|id| match id.name() {
        Some("login" | "cancel") => 0,
        Some("later") => 1,
        _ => 2,
    });
    ids
}
