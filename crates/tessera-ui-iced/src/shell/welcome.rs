// SPDX-License-Identifier: GPL-3.0-or-later
use super::{Item, Msg, NodeId, Scene};
use crate::{input::IcedInput, surface_draw::Widget};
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

fn advance<'a>(ids: &[&'a NodeId], current: Option<&NodeId>, reverse: bool) -> Option<&'a NodeId> {
    let Some(index) = ids.iter().position(|id| Some(*id) == current) else {
        return ids
            .iter()
            .copied()
            .find(|id| id.name() == Some("cancel"))
            .or_else(|| ids.last().copied());
    };
    let step = if reverse { ids.len() - 1 } else { 1 };
    Some(ids[(index + step) % ids.len()])
}

fn controls(items: &[Item]) -> Vec<&NodeId> {
    let root = welcome::id();
    let mut ids: Vec<_> = items
        .iter()
        .filter(|item| {
            item.enabled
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

pub(super) fn initial(items: &[Item], previous: Option<&NodeId>) -> Option<NodeId> {
    let ids = controls(items);
    previous
        .filter(|id| ids.contains(id))
        .or_else(|| advance(&ids, None, false))
        .cloned()
}

pub(super) fn key(scene: &mut Scene, reverse: bool, tab: bool) -> Option<Msg> {
    let id = scene.focus.as_ref()?;
    if tab {
        scene.focus = advance(&controls(&scene.items), Some(id), reverse).cloned();
        return None;
    }
    let item = scene
        .items
        .iter()
        .find(|item| item.enabled && item.id == *id)?;
    let input = match &item.widget {
        Widget::Button(_) => IcedInput::Press,
        Widget::Check { checked, .. } | Widget::Switch(checked) => IcedInput::Toggle(!*checked),
        _ => return None,
    };
    Some(Msg(id.clone(), input))
}
