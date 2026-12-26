// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// The entry that carries this action, wherever it sits in the menu.
pub(crate) fn entry<'a>(items: &'a [TrayMenuItem], action: &TrayAction) -> &'a TrayMenuItem {
    items
        .iter()
        .find(|item| item.action.as_ref() == Some(action))
        .unwrap_or_else(|| panic!("the menu has no {action:?} entry"))
}

/// The child that carries this action.
pub(crate) fn child<'a>(items: &'a [TrayMenuItem], action: &TrayAction) -> &'a TrayMenuItem {
    items
        .iter()
        .find(|item| item.action.as_ref() == Some(action))
        .unwrap_or_else(|| panic!("the submenu has no {action:?} entry"))
}

/// The state line: the one entry that neither acts nor opens a submenu.
pub(crate) fn state_line(items: &[TrayMenuItem]) -> &TrayMenuItem {
    items
        .iter()
        .find(|item| item.action.is_none() && !item.is_separator() && item.children().is_empty())
        .expect("the menu has a state line")
}

/// The layout submenu: the only single-choice group.
pub(crate) fn layout_submenu(items: &[TrayMenuItem]) -> &TrayMenuItem {
    items
        .iter()
        .find(|item| item.is_exclusive())
        .expect("the menu has a layout submenu")
}

/// The Help submenu: the submenu that is not the single-choice group.
pub(crate) fn help_submenu(items: &[TrayMenuItem]) -> &TrayMenuItem {
    items
        .iter()
        .find(|item| item.is_submenu() && !item.is_exclusive())
        .expect("the menu has a Help submenu")
}

/// Where an entry sits in the menu.
pub(crate) fn place_of(items: &[TrayMenuItem], item: &TrayMenuItem) -> usize {
    items
        .iter()
        .position(|candidate| std::ptr::eq(candidate, item))
        .expect("the entry is in the menu")
}

/// The entry right before this one.
pub(crate) fn before<'a>(items: &'a [TrayMenuItem], item: &TrayMenuItem) -> &'a TrayMenuItem {
    items[..place_of(items, item)]
        .last()
        .expect("the entry is not the first one")
}

pub(crate) fn all_labels(items: &[TrayMenuItem], found: &mut Vec<String>) {
    for item in items {
        found.push(item.label.clone());
        all_labels(item.children(), found);
    }
}

/// What a provider answered to a spawn, and how often it was asked.
pub(crate) struct Answering {
    pub(crate) answer: Result<(), TrayError>,
    pub(crate) asked: std::sync::atomic::AtomicUsize,
}

impl Answering {
    pub(crate) fn new(answer: Result<(), TrayError>) -> Self {
        Self {
            answer,
            asked: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    pub(crate) fn asked(&self) -> usize {
        self.asked.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl TrayProvider for Answering {
    fn spawn(
        &self,
        _: tessera_ui::tray::TrayIcon,
        _: &tessera_ui::toolkit::component::Tree,
        _: &tessera_ui::toolkit::drawn::DrawnValues,
        _: std::sync::Arc<Localizer>,
        _: TrayActionCallback,
    ) -> Result<Box<dyn TrayHandle>, TrayError> {
        self.asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        self.answer.clone().map(|()| Box::new(NoopTrayHandle) as _)
    }
}

pub(crate) fn spawn_offered(
    offered: Option<&Answering>,
    own: &Answering,
) -> Result<Box<dyn TrayHandle>, TrayError> {
    let model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall]);
    spawn_offered_or(
        offered.map(|offered| offered as &dyn TrayProvider),
        own,
        model.icon(),
        &tray_menu(&model),
        &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        std::sync::Arc::new(Localizer::with_locale("en")),
        std::sync::Arc::new(|_: TrayAction| {}),
    )
}
