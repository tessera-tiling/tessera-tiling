// SPDX-License-Identifier: GPL-3.0-or-later
//! The menu the extension draws: the neutral menu tree flattened into its wire items.

use super::model::{IndicatorItem, IndicatorKind, IndicatorPublish};
use tessera_i18n::Localizer;
use tessera_ui::thumbnail::layout_thumbnail_rgba;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::{tooltip_text, tray_items};
use tessera_ui::tray::{TrayAction, TrayIcon, TrayMenuItem};

/// The actions of the entries of the menu the extension shows, by entry id, and the
/// publication they belong to.
pub(super) type ActionTable = Option<(u64, Vec<Option<TrayAction>>)>;

/// The wire menu of `tree` and `icon` as publication `seq`, and the action of each entry by id.
pub(super) fn build(
    icon: TrayIcon,
    tree: &Tree,
    drawn: &DrawnValues,
    localizer: &Localizer,
    seq: u64,
) -> (IndicatorPublish, Vec<Option<TrayAction>>) {
    let mut actions = Vec::new();
    let items = flatten(
        &tray_items(tree, localizer),
        &[],
        true,
        localizer,
        drawn,
        &mut actions,
    );
    let indicator = IndicatorPublish {
        seq,
        button_name: localizer.text(tessera_i18n::ids::UI_NAV_BRAND),
        tooltip: tooltip_text(tree, localizer),
        attention: tree
            .root()
            .attention
            .as_ref()
            .map(|reason| reason.resolve(localizer)),
        icon_rgba: tree
            .root()
            .miniature
            .as_ref()
            .map(|miniature| layout_thumbnail_rgba(miniature.layout, drawn))
            .unwrap_or_default(),
        organizing: icon == TrayIcon::Enabled,
        items,
    };
    (indicator, actions)
}

/// `radio`: the indices of `items` that are the choices of a single-choice group, live only
/// while the group is `group_enabled`.
fn flatten(
    items: &[TrayMenuItem],
    radio: &[usize],
    group_enabled: bool,
    localizer: &Localizer,
    drawn: &DrawnValues,
    actions: &mut Vec<Option<TrayAction>>,
) -> Vec<IndicatorItem> {
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let kind = if item.is_separator {
                IndicatorKind::Separator
            } else if !item.submenu.is_empty() {
                IndicatorKind::Submenu
            } else if radio.contains(&index) {
                // A greyed group draws its choices as plain entries, never live radios.
                if group_enabled {
                    IndicatorKind::Radio
                } else {
                    IndicatorKind::Action
                }
            } else if item.action.as_ref().is_some_and(TrayAction::is_checkable) {
                IndicatorKind::Check
            } else if item.action.is_none() {
                IndicatorKind::Header
            } else {
                IndicatorKind::Action
            };
            let id = u32::try_from(actions.len()).unwrap_or(u32::MAX);
            let runs = item.enabled
                && matches!(
                    kind,
                    IndicatorKind::Action | IndicatorKind::Check | IndicatorKind::Radio
                );
            actions.push(item.action.clone().filter(|_| runs));
            IndicatorItem {
                id,
                kind,
                label: item.label.clone(),
                enabled: item.enabled,
                checked: item.checked,
                shortcut: item.shortcut.as_ref().map(|s| s.display(localizer)),
                thumbnail_rgba: item.thumbnail_rgba(drawn),
                attention: item.attention.clone(),
                accessible_name: item.attention.as_ref().map(|reason| {
                    localizer.text_with_pairs(
                        tessera_i18n::ids::UI_TRAY_ATTENTION_NAME,
                        &[("label", item.label.clone()), ("reason", reason.clone())],
                    )
                }),
                children: flatten(
                    &item.submenu,
                    &item.choices,
                    item.enabled,
                    localizer,
                    drawn,
                    actions,
                ),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::toolkit::tray::tray_menu;
    use tessera_ui::tray::TrayMenuModel;

    use super::*;

    /// The freedesktop menu and this indicator are built from the same tree: a greyed layout
    /// submenu keeps the layout entries the tree gives it, and the indicator draws none of
    /// them as live radios.
    #[test]
    fn a_greyed_submenu_keeps_the_entries_the_tree_gives_it() {
        let localizer = Localizer::with_locale("en");
        let model = TrayMenuModel::new(true, LayoutId::Grid, [LayoutId::Tall, LayoutId::Grid])
            .with_permission_missing(true);
        let (indicator, _) = build(
            model.icon(),
            &tray_menu(&model),
            &DrawnValues::DEFAULT,
            &localizer,
            1,
        );
        let layouts = &indicator.items[3];
        assert!(!layouts.enabled, "the tree greys the submenu");
        let kinds: Vec<_> = layouts.children.iter().map(|child| child.kind).collect();
        assert_eq!(
            kinds,
            [IndicatorKind::Action, IndicatorKind::Action],
            "only the layouts, none of them radios while greyed"
        );
    }

    /// The panel has no status of its own: the publication says why the icon warns.
    #[test]
    fn the_reason_the_tree_gives_for_the_whole_item_reaches_the_publication() {
        let localizer = Localizer::with_locale("en");
        let model = TrayMenuModel::new(true, LayoutId::Grid, [LayoutId::Grid]);
        let publish = |model: &TrayMenuModel| {
            build(
                model.icon(),
                &tray_menu(model),
                &DrawnValues::DEFAULT,
                &localizer,
                1,
            )
            .0
        };
        assert_eq!(publish(&model).attention, None);
        let broken = model.with_configuration(Some("error on line 2".to_owned()), false);
        assert_eq!(
            publish(&broken).attention.as_deref(),
            Some("error on line 2")
        );
    }

    /// The button and an attention entry are named by the daemon's catalog, so the extension
    /// renders them as given and carries no text of its own.
    #[test]
    fn the_button_and_an_attention_entry_carry_the_daemon_text() {
        let localizer = Localizer::with_locale("en");
        let model = TrayMenuModel::new(true, LayoutId::Grid, [LayoutId::Tall, LayoutId::Grid])
            .with_permission_missing(true);
        let (indicator, _) = build(
            model.icon(),
            &tray_menu(&model),
            &DrawnValues::DEFAULT,
            &localizer,
            1,
        );
        assert_eq!(indicator.button_name, "Tessera");
        let flagged: Vec<_> = indicator
            .items
            .iter()
            .filter(|item| item.attention.is_some())
            .collect();
        assert!(!flagged.is_empty(), "a missing permission flags an entry");
        for item in flagged {
            let name = item.accessible_name.as_deref().expect("a composed name");
            assert!(
                name.contains(&item.label) && name.contains(item.attention.as_deref().unwrap())
            );
        }
        assert!(
            indicator
                .items
                .iter()
                .filter(|item| item.attention.is_none())
                .all(|item| item.accessible_name.is_none())
        );
    }
}
