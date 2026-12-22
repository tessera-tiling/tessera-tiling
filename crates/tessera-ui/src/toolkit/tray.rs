// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray menu and the desktop notification, each declared once as a tree every
//! provider library realizes: the status line, the entries in the order the menu has always
//! had, and the notification card. Every text is a catalog id with its arguments, so a
//! language switch needs no new tree.
//!
//! A separator is the one [`NodeKind::MenuItem`] with no text, which nobody can act on
//! (`enabled = false`). A submenu is a menu item with children.
//!
//! The menu holds no value of its own: [`TrayMenuModel`] decides what is checked, what is
//! enabled and which text the status line takes. Every entry that acts carries its
//! [`TrayAction`], and the layout submenu declares itself a single choice, so a library keeps
//! no table of ids; [`tray_items`] reads the tree for a host that wants a flat menu.

use crate::extension::FeatureGate;
use tessera_core::layout::LayoutId;

use std::rc::Rc;

use crate::extension::TrayContribution;
use crate::hud::HudMessage;
use crate::preferences::navigation::SectionId;
use crate::preferences::{layout_entry, layout_message, overflow_policy_option_id};
use crate::toolkit::component::{
    Miniature, NodeKind, NodeState, Symbol, TextArg, TextRef, Tree, TreeNode,
};
use crate::toolkit::id::{NodeId, Surface};
use crate::tray::{
    TrayAction, TrayLayoutPlace, TrayMenuItem, TrayMenuModel, TrayProfiles, TrayShortcut,
};
use tessera_i18n::Localizer;

/// A menu entry with its catalog text.
fn entry(id: NodeId, text: TextRef) -> TreeNode {
    TreeNode::new(id, NodeKind::MenuItem).with_text(text)
}

/// A menu entry that does `action` when activated.
fn acting(id: NodeId, text: TextRef, action: TrayAction) -> TreeNode {
    entry(id, text).with_action(action)
}

/// `node` with the shortcut hint of `shortcut`, when the model has one.
fn hinted(node: TreeNode, shortcut: Option<&TrayShortcut>) -> TreeNode {
    match shortcut {
        Some(shortcut) => node.with_accelerator(shortcut.clone()),
        None => node,
    }
}

/// A separator: the entry with no text and nothing to act on.
fn separator(id: NodeId) -> TreeNode {
    TreeNode::new(id, NodeKind::MenuItem).with_enabled(false)
}

/// The name of a layout, for an argument of another message.
fn layout_name(layout: LayoutId) -> TextArg {
    TextArg::Text(TextRef::new(layout_message(layout)))
}

/// Whether windows are being organized, worded for the status line and the tooltip.
fn state_name(tiling_enabled: bool) -> TextArg {
    TextArg::Text(TextRef::new(if tiling_enabled {
        tessera_i18n::ids::UI_TRAY_STATE_ON
    } else {
        tessera_i18n::ids::UI_TRAY_STATE_OFF
    }))
}

/// The state and the active layout worded by `message_id`.
fn state_text(model: &TrayMenuModel, message: tessera_i18n::Message) -> TextRef {
    TextRef::new(message)
        .arg("state", state_name(model.tiling_enabled))
        .arg("layout", layout_name(model.active_layout))
}

/// The first, inert line of the menu; a missing grant replaces it with its reason.
fn status_line(model: &TrayMenuModel) -> TextRef {
    if model.stopped {
        return TextRef::new(tessera_i18n::ids::ERROR_WINDOW_STOPPED);
    }
    if !model.permission_missing
        && let Some(text) = &model.configuration_broken
    {
        return TextRef::verbatim(text);
    }
    if model.permission_missing {
        TextRef::new(tessera_i18n::ids::UI_TRAY_STATE_PERMISSION)
    } else {
        state_text(model, tessera_i18n::ids::UI_TRAY_STATE_LINE)
    }
}

/// The text of the tray icon itself, which the menu hangs from.
fn tooltip(model: &TrayMenuModel) -> TextRef {
    if model.stopped {
        return TextRef::new(tessera_i18n::ids::ERROR_WINDOW_STOPPED);
    }
    if !model.permission_missing
        && let Some(text) = &model.configuration_broken
    {
        return TextRef::verbatim(text);
    }
    if model.permission_missing {
        TextRef::new(tessera_i18n::ids::UI_TRAY_TOOLTIP_PERMISSION)
    } else {
        state_text(model, tessera_i18n::ids::UI_TRAY_TOOLTIP)
    }
}

/// The place a layout applies to: the name the user gave it, or the number of the workspace.
fn place_name(place: &TrayLayoutPlace) -> TextArg {
    match place {
        TrayLayoutPlace::Workspace { index, name } => {
            match name.as_deref().filter(|name| !name.trim().is_empty()) {
                Some(name) => TextArg::Data(name.to_owned()),
                None => TextArg::Text(
                    TextRef::new(tessera_i18n::ids::UI_WORKSPACE_NAME)
                        .arg("number", TextArg::Count(i64::from(*index) + 1)),
                ),
            }
        }
        TrayLayoutPlace::Monitor(name) => TextArg::Data(name.clone()),
    }
}

/// The single-choice submenu of layouts, keyed by the layout each entry stands for, and the
/// way to the page that holds them all. A custom layout's key is its label because its model
/// carries no separate display name. Nothing is chosen while a custom layout arranges the
/// windows; nothing can be chosen while the system withholds what tiling needs.
fn layout_menu(menu: &NodeId, model: &TrayMenuModel, thumbnail: &Miniature) -> TreeNode {
    let id = menu.child("layout");
    let text = match &model.layout_place {
        Some(place) => {
            TextRef::new(tessera_i18n::ids::UI_TRAY_LAYOUT_IN).arg("where", place_name(place))
        }
        None => TextRef::new(tessera_i18n::ids::UI_TRAY_LAYOUT)
            .arg("layout", layout_name(model.active_layout)),
    };
    let native_choice = model.active_custom_layout.is_none();
    let options = model.layout_cycle.iter().map(|&layout| {
        let entry = acting(
            id.keyed("layout", layout_entry(layout).action),
            TextRef::new(layout_message(layout)),
            TrayAction::SelectLayout(layout),
        )
        .with_state(NodeState::Checked(
            native_choice && layout == model.active_layout,
        ));
        let entry = if layout == model.active_layout {
            entry.with_miniature(thumbnail.clone())
        } else {
            entry
        };
        hinted(entry, model.layout_hint(layout))
    });
    // A custom layout is named by the script the user wrote, so its name is their own data.
    // It has no command, so it never carries a hint. Where the platform offers none, none is
    // listed; while locked they stay listed but inert, and one entry leads to the Pro page.
    let shown: &[String] = match model.custom_layout_access {
        FeatureGate::Unsupported => &[],
        FeatureGate::Available | FeatureGate::Locked => &model.custom_layouts,
    };
    let locked = model.custom_layout_access == FeatureGate::Locked;
    let requires_pro = || TextRef::new(tessera_i18n::ids::UI_FEATURE_GATE_REQUIRES_PRO);
    let customs = shown.iter().map(|key| {
        acting(
            id.keyed("custom", key.clone()),
            TextRef::verbatim(key.clone()),
            TrayAction::SelectCustomLayout(key.clone()),
        )
        .with_state(NodeState::Checked(
            model.active_custom_layout.as_deref() == Some(key.as_str()),
        ))
        .with_enabled(!locked)
        .with_disabled_reason(locked.then(requires_pro))
    });
    let pro_route = (locked && !shown.is_empty())
        .then(|| SectionId::by_slug("pro"))
        .flatten()
        .map(|pro| {
            acting(
                id.child("pro-required"),
                TextRef::new(tessera_i18n::ids::UI_TRAY_PRO_REQUIRED),
                TrayAction::OpenPage(pro),
            )
        });

    entry(id.clone(), text)
        .with_enabled(!model.permission_missing)
        .with_choices(options.chain(customs))
        .with_children(pro_route)
}

/// The single-choice submenu of context profiles: Automatic, then each profile by the name the
/// user gave it. Without Pro the choices stay in sight, inert, under the way to the Pro page.
fn profile_menu(menu: &NodeId, profiles: &TrayProfiles) -> TreeNode {
    let id = menu.child("profile");
    let automatic = acting(
        id.child("automatic"),
        TextRef::new(tessera_i18n::ids::UI_TRAY_PROFILE_AUTOMATIC),
        TrayAction::UseProfile(None),
    )
    .with_state(NodeState::Checked(profiles.manual.is_none()));
    let named = profiles.names.iter().map(|name| {
        acting(
            id.keyed("profile", name.clone()),
            TextRef::verbatim(name.clone()),
            TrayAction::UseProfile(Some(name.clone())),
        )
        .with_state(NodeState::Checked(
            profiles.manual.as_deref() == Some(name.as_str()),
        ))
    });
    let choices = std::iter::once(automatic)
        .chain(named)
        .map(|choice| choice.with_enabled(!profiles.locked));
    entry(id.clone(), TextRef::new(tessera_i18n::ids::UI_TRAY_PROFILE))
        .with_choices(choices)
        .with_children(
            profiles
                .locked
                .then(|| SectionId::by_slug("pro"))
                .flatten()
                .map(|pro| {
                    acting(
                        id.child("requires-pro"),
                        TextRef::new(tessera_i18n::ids::UI_FEATURE_GATE_PROFILES_REQUIRES_PRO),
                        TrayAction::OpenPage(pro),
                    )
                }),
        )
}
/// The submenu that holds the diagnostics, the recovery and the facts about the application.
fn help_menu(menu: &NodeId) -> TreeNode {
    let id = menu.child("help");
    entry(id.clone(), TextRef::new(tessera_i18n::ids::UI_TRAY_HELP))
        .with_child(acting(
            id.child("about"),
            TextRef::new(tessera_i18n::ids::UI_TRAY_ABOUT),
            TrayAction::OpenPage(SectionId::About),
        ))
        .with_child(acting(
            id.child("copy-report"),
            TextRef::new(tessera_i18n::ids::UI_TRAY_COPY_REPORT),
            TrayAction::CopyReport,
        ))
        .with_child(acting(
            id.child("reset-layouts"),
            TextRef::new(tessera_i18n::ids::UI_TRAY_RESET_LAYOUTS),
            TrayAction::ResetLayouts,
        ))
        .with_child(acting(
            id.child("relaunch"),
            TextRef::new(tessera_i18n::ids::UI_TRAY_RELAUNCH),
            TrayAction::Relaunch,
        ))
}

/// The tree of the status menu `model` describes, in the order the menu has always had: the
/// state, what organizes windows, then what opens a window, then the way out.
pub fn tray_menu(model: &TrayMenuModel) -> Tree {
    tray_menu_with(model, &[])
}

/// The tree of [`tray_menu`], with the entries of `contributions` after the ones that organize
/// windows, in the order given.
pub fn tray_menu_with(model: &TrayMenuModel, contributions: &[Rc<dyn TrayContribution>]) -> Tree {
    let id = NodeId::root(Surface::Tray).child("menu");
    // Organizing off unchecks "Arrange windows" and leaves nothing to reorganize; the other
    // entries stay usable. A missing grant stops the layout entries, and "Arrange windows" never reads as on without it.
    let arranging = model.tiling_enabled && !model.permission_missing;
    // The layout in force, built once here: the panel indicator draws its thumbnail from the
    // menu root, and the entry that stands for the layout shows the same one.
    let thumbnail = Miniature {
        layout: model.active_layout,
        tiled: Vec::new(),
        floating: Vec::new(),
        hidden: 0,
        picture_aspect: None,
    };
    // Without the grant the entry only opens the page that gives it: it shows the reason and no
    // shortcut, which would toggle nothing.
    let (text, action) = if model.permission_missing {
        (
            tessera_i18n::ids::UI_TRAY_GIVE_PERMISSION,
            TrayAction::OpenPermissions,
        )
    } else {
        (
            tessera_i18n::ids::UI_TRAY_ORGANIZE,
            TrayAction::ToggleTiling,
        )
    };
    let organize = acting(id.child("organize"), TextRef::new(text), action)
        .with_state(NodeState::Checked(arranging));
    let organize = if model.permission_missing {
        organize
            .with_attention(TextRef::new(tessera_i18n::ids::UI_TRAY_STATE_PERMISSION))
            .with_symbol(Symbol::Warning)
    } else {
        hinted(organize, model.toggle_shortcut.as_ref())
    };
    let reevaluate = hinted(
        acting(
            id.child("reevaluate"),
            TextRef::new(tessera_i18n::ids::UI_COMMAND_REEVALUATE_WINDOWS),
            TrayAction::Reevaluate,
        )
        .with_enabled(arranging),
        model.reevaluate_shortcut.as_ref(),
    );

    let mut menu = TreeNode::new(id.clone(), NodeKind::TrayMenu)
        .with_text(tooltip(model))
        // The indicator is its own presentation of the tray: the root carries the thumbnail it
        // draws, the same node value the entry that stands for the layout shows.
        .with_miniature(thumbnail.clone())
        .with_child(entry(id.child("state"), status_line(model)).with_enabled(false))
        .with_child(organize)
        .with_child(layout_menu(&id, model, &thumbnail))
        .with_children(
            model
                .profiles
                .as_ref()
                .map(|profiles| profile_menu(&id, profiles)),
        )
        .with_child(reevaluate)
        .with_child(hinted(
            acting(
                id.child("restore"),
                TextRef::new(tessera_i18n::ids::UI_COMMAND_RESTORE_WINDOW_POSITIONS),
                TrayAction::RestoreWindowPositions,
            )
            .with_enabled(!model.permission_missing),
            model.restore_shortcut.as_ref(),
        ))
        .with_children(
            contributions
                .iter()
                .flat_map(|contribution| contribution.entries(&id, model)),
        )
        .with_child(separator(id.child("separator-windows")))
        .with_child(acting(
            id.child("preferences"),
            TextRef::new(tessera_i18n::ids::UI_TRAY_PREFERENCES),
            TrayAction::OpenPreferences,
        ))
        .with_child(help_menu(&id))
        .with_child(separator(id.child("separator-quit")))
        .with_child(acting(
            id.child("quit"),
            TextRef::new(tessera_i18n::ids::UI_TRAY_QUIT),
            TrayAction::Quit,
        ));
    // The item as a whole needs the user while a grant is missing: its root carries the
    // reason, which the icon and the tooltip already show.
    if model.permission_missing {
        menu = menu
            .with_attention(TextRef::new(tessera_i18n::ids::UI_TRAY_STATE_PERMISSION))
            .with_symbol(Symbol::Warning);
    }
    if model.configuration_broken.is_some() || model.stopped {
        fn lock(item: &mut TreeNode, stopped: bool) {
            if matches!(
                item.action,
                Some(
                    TrayAction::ToggleTiling
                        | TrayAction::Reevaluate
                        | TrayAction::SelectLayout(_)
                        | TrayAction::SelectCustomLayout(_)
                        | TrayAction::UseProfile(_)
                        | TrayAction::ResetLayouts
                )
            ) || stopped && matches!(item.action, Some(TrayAction::RestoreWindowPositions))
            {
                item.enabled = false;
            }
            for child in &mut item.children {
                lock(child, stopped);
            }
        }
        lock(&mut menu, model.stopped);
        menu = menu
            .with_attention(status_line(model))
            .with_symbol(Symbol::Warning);
        if model.configuration_broken.is_some() {
            menu.children.insert(
                1,
                acting(
                    id.child("file"),
                    TextRef::new(tessera_i18n::ids::UI_CONFIG_OPEN),
                    TrayAction::OpenConfigFile,
                ),
            );
        }
    }
    Tree::new(menu).expect("the tray menu ids are unique and nested")
}

/// The catalog text of `message` with its arguments, the ids the HUD announces with.
pub(crate) fn message_text(message: HudMessage<'_>) -> TextRef {
    let text = TextRef::new(message.message());
    match message {
        HudMessage::LayoutChanged(layout) => text.arg("name", layout_name(layout)),
        HudMessage::LayoutChangedIn { layout, detail } => text
            .arg("name", layout_name(layout))
            .arg("detail", TextArg::Data(detail.to_owned())),
        HudMessage::CardDetail { place, windows } => text
            .arg("place", TextArg::Data(place.to_owned()))
            .arg("windows", TextArg::Data(windows.to_owned())),
        HudMessage::ScopeChanged(name) | HudMessage::ArrangementChanged(name) => {
            text.arg("name", TextArg::Data(name.to_owned()))
        }
        HudMessage::GeometryAdjusted {
            requested,
            effective,
        } => text
            .arg("requested", TextArg::Data(requested.to_owned()))
            .arg("effective", TextArg::Data(effective.to_owned())),
        HudMessage::GeometryRejected { layout } => text.arg("layout", layout_name(layout)),
        HudMessage::WindowCount(count)
        | HudMessage::Reorganized(count)
        | HudMessage::McpAgentsChanged(count)
        | HudMessage::WindowMaximumChanged(count) => text.arg(
            "count",
            TextArg::Count(i64::try_from(count).unwrap_or(i64::MAX)),
        ),
        HudMessage::WindowNotPlaced { app }
        | HudMessage::RuleSaved { app }
        | HudMessage::ScratchpadAssigned { app } => text.arg("app", TextArg::Data(app.to_owned())),
        HudMessage::LayoutSuggestion { output, .. } => {
            text.arg("output", TextArg::Data(output.to_owned()))
        }
        HudMessage::ShortcutNeedsAccessibility { path } => {
            text.arg("path", TextArg::Data(path.to_owned()))
        }
        HudMessage::OverflowApplied { policy, window } => text
            .arg(
                "policy",
                TextArg::Text(TextRef::new(overflow_policy_option_id(policy))),
            )
            .arg("window", TextArg::Data(window.to_owned())),
        HudMessage::SizeLimitFloated { window } | HudMessage::ResizeClamped { window } => {
            text.arg("window", TextArg::Data(window.to_owned()))
        }
        HudMessage::ReorganizedReturned { windows }
        | HudMessage::ReorganizedWaiting { windows } => {
            text.arg("windows", TextArg::Data(windows.to_owned()))
        }
        HudMessage::WindowsDoNotFit { output } | HudMessage::MinimumSizeDoesNotFit { output } => {
            text.arg("output", TextArg::Data(output.to_owned()))
        }
        HudMessage::ReorganizedBlocked { output, reason } => text
            .arg("output", TextArg::Data(output.to_owned()))
            .arg("reason", TextArg::Data(reason.to_owned())),
        HudMessage::ProfileSwitched(Some(profile)) => {
            text.arg("profile", TextArg::Data(profile.to_owned()))
        }
        HudMessage::ArrangeTray => text.arg(
            "entry",
            TextArg::Text(TextRef::new(tessera_i18n::ids::UI_TRAY_ORGANIZE)),
        ),
        HudMessage::RefusedShortcuts(number)
        | HudMessage::IgnoredSettings(number)
        | HudMessage::StartupProblems(number)
        | HudMessage::PresentationProblems(number)
        | HudMessage::Problems(number) => text.arg(
            "count",
            TextArg::Count(i64::try_from(number).unwrap_or(i64::MAX)),
        ),
        HudMessage::SizesUnsaved
        | HudMessage::WriteRefused
        | HudMessage::ShortcutKeysHeld
        | HudMessage::FirstArrangementFailed
        | HudMessage::SeeDiagnostics
        | HudMessage::CardLayout
        | HudMessage::ReorganizedNothing
        | HudMessage::WindowsUnavailable
        | HudMessage::WindowsEmpty
        | HudMessage::WindowsAlready
        | HudMessage::WindowsRestored
        | HudMessage::ProfileSwitched(None)
        | HudMessage::PermissionRevoked
        | HudMessage::PermissionGranted
        | HudMessage::FocusFollowsMouseChanged(_)
        | HudMessage::TilingSwitched(_)
        | HudMessage::NewWindowsToMainChanged(_)
        | HudMessage::PresentationModeChanged(_)
        | HudMessage::RuleNotSaved
        | HudMessage::MonitorOutsideScope
        | HudMessage::ScratchpadEmpty
        | HudMessage::ZoomToggled(_) => text,
    }
}

/// The tree of the desktop notification that announces `message`: the application names the
/// card, the message is its body.
pub fn notification(message: HudMessage<'_>) -> Tree {
    card(
        TextRef::new(tessera_i18n::ids::UI_NAV_BRAND),
        message_text(message),
        None,
    )
}

/// The tree of a desktop notification whose `title` and `body` are already worded: what a
/// notifier hands a host that posts it.
pub fn notification_of(title: &str, notice: impl Into<crate::hud::HudNotice>) -> Tree {
    let notice = notice.into();
    card(
        TextRef::verbatim(title),
        TextRef::verbatim(notice.text),
        notice.actions,
    )
}

/// Button labels and commands in display order. The body invokes button zero.
pub fn notification_actions(
    tree: &Tree,
    localizer: &Localizer,
) -> Vec<(String, crate::tray::TrayAction)> {
    tree.root()
        .children
        .iter()
        .skip(1)
        .filter_map(|node| Some((node.text.as_ref()?.resolve(localizer), node.action.clone()?)))
        .collect()
}

fn card(
    title: TextRef,
    body: TextRef,
    actions: Option<(crate::hud::NoticeAction, Option<crate::hud::NoticeAction>)>,
) -> Tree {
    let id = NodeId::root(Surface::Notification).child("notification");
    let card = TreeNode::new(id.clone(), NodeKind::Notification)
        .with_text(title)
        .with_symbol(Symbol::BrandMark)
        .with_child(TreeNode::new(id.child("body"), NodeKind::Info).with_text(body));
    let mut card = card;
    if let Some((first, second)) = actions {
        card.action = Some(first.action.clone());
        for (name, button) in ["primary", "secondary"]
            .into_iter()
            .zip(std::iter::once(first).chain(second))
        {
            card = card.with_child(
                TreeNode::new(id.child(name), NodeKind::Button)
                    .with_text(button.label)
                    .with_action(button.action),
            );
        }
    }
    Tree::new(card).expect("the notification ids are unique and nested")
}

/// The title and the body of the notification `tree` declares, worded by `localizer`; `None`
/// for a tree that is no notification card.
pub fn notification_text(tree: &Tree, localizer: &Localizer) -> Option<(String, String)> {
    let card = tree.root();
    if card.kind != NodeKind::Notification {
        return None;
    }
    let text = |node: &TreeNode| node.text.as_ref().map(|text| text.resolve(localizer));
    Some((text(card)?, card.children.first().and_then(text)?))
}

/// The entries of the tray menu `tree` declares, worded by `localizer`, for a host that draws a
/// flat menu: the labels, the actions, what is checked or enabled and the shortcut hints all
/// come from the tree. The status line of the tree is its first child, the tooltip its root
/// text ([`tooltip_text`]).
pub fn tray_items(tree: &Tree, localizer: &Localizer) -> Vec<TrayMenuItem> {
    tree.root()
        .children
        .iter()
        .map(|node| item(node, localizer))
        .collect()
}

/// The text of the tray icon, in `localizer`'s language: the root text of the tree, or the
/// product name when the tree names nothing.
pub fn tooltip_text(tree: &Tree, localizer: &Localizer) -> String {
    tree.root()
        .text
        .as_ref()
        .map(|text| text.resolve(localizer))
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| crate::APP_NAME.to_owned())
}

fn item(node: &TreeNode, localizer: &Localizer) -> TrayMenuItem {
    let Some(text) = &node.text else {
        return TrayMenuItem::separator();
    };
    TrayMenuItem {
        label: text.resolve(localizer),
        enabled: node.enabled,
        checked: node.state == NodeState::Checked(true),
        submenu: node
            .children
            .iter()
            .map(|child| item(child, localizer))
            .collect(),
        choices: node
            .children
            .iter()
            .enumerate()
            .filter(|(_, child)| node.choices.contains(&child.id))
            .map(|(index, _)| index)
            .collect(),
        shortcut: node.accelerator.clone(),
        layout: match node.action {
            Some(TrayAction::SelectLayout(layout)) => Some(layout),
            _ => None,
        },
        attention: node
            .attention
            .as_ref()
            .map(|reason| reason.resolve(localizer)),
        action: node.action.clone(),
        is_separator: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_core::layout::LayoutId;

    #[test]
    fn a_missing_permission_marks_the_items_that_need_the_user_with_the_warning_glyph() {
        let tree = tray_menu(
            &TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid])
                .with_permission_missing(true),
        );
        let organize = tree
            .root()
            .children
            .iter()
            .find(|child| child.attention.is_some())
            .expect("the organize item asks for attention");
        assert_eq!(organize.symbol, Some(Symbol::Warning));
        assert_eq!(tree.root().symbol, Some(Symbol::Warning));
    }

    /// The layout submenu of a menu that knows one custom layout, `spiral`, under `gate`.
    fn layout_submenu(gate: FeatureGate) -> TreeNode {
        let tree =
            tray_menu(
                &TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid])
                    .with_custom_layouts(vec!["spiral".to_owned()], None, gate),
            );
        tree.root()
            .children
            .iter()
            .find(|child| child.id.to_string().ends_with("/layout"))
            .expect("the menu has the layout submenu")
            .clone()
    }

    fn opens_pro(node: &TreeNode) -> bool {
        node.action == SectionId::by_slug("pro").map(TrayAction::OpenPage)
    }

    #[test]
    fn on_an_unknown_platform_no_custom_layout_is_listed() {
        let submenu = layout_submenu(FeatureGate::Unsupported);
        assert!(
            !submenu
                .children
                .iter()
                .any(|child| child.text == Some(TextRef::verbatim("spiral")) || opens_pro(child)),
            "{:?}",
            submenu.children
        );
    }

    #[test]
    fn a_licensed_custom_layout_is_chosen_from_the_menu() {
        let submenu = layout_submenu(FeatureGate::Available);
        let spiral = submenu
            .children
            .iter()
            .find(|child| child.text == Some(TextRef::verbatim("spiral")))
            .expect("listed");
        assert!(spiral.enabled);
        assert_eq!(
            spiral.action,
            Some(TrayAction::SelectCustomLayout("spiral".to_owned()))
        );
        assert!(!submenu.children.iter().any(opens_pro));
    }
}

#[test]
fn broken_configuration_tray_exposes_the_file_and_keeps_restore_available() {
    let mut model = TrayMenuModel::new(false, tessera_core::layout::LayoutId::Grid, vec![]);
    model.configuration_broken = Some("line 14".into());
    let tree = tray_menu(&model);
    let items = tray_items(&tree, &Localizer::with_locale("en"));
    assert_eq!(items[0].label, "line 14");
    assert_eq!(items[1].action, Some(TrayAction::OpenConfigFile));
    assert!(
        items
            .iter()
            .any(|i| i.action == Some(TrayAction::RestoreWindowPositions) && i.enabled)
    );
    assert!(
        !items
            .iter()
            .any(|i| i.action == Some(TrayAction::ToggleTiling) && i.enabled)
    );
    model.permission_missing = true;
    assert_ne!(
        tray_items(&tray_menu(&model), &Localizer::with_locale("en"))[0].label,
        "line 14"
    );
}

#[test]
fn broken_configuration_tray_and_stopped_with_or_without_permission() {
    let l = Localizer::with_locale("en");
    for stopped in [false, true] {
        for permission in [false, true] {
            for broken in [false, true] {
                let mut model =
                    TrayMenuModel::new(false, tessera_core::layout::LayoutId::Grid, vec![]);
                model.stopped = stopped;
                model.permission_missing = permission;
                model.configuration_broken = broken.then(|| "line 14".into());
                let tree = tray_menu(&model);
                let items = tray_items(&tree, &l);
                assert_eq!(
                    items
                        .iter()
                        .any(|i| i.action == Some(TrayAction::OpenConfigFile) && i.enabled),
                    broken
                );
                assert_eq!(
                    tree.root().attention.is_some(),
                    stopped || permission || broken
                );
                if stopped {
                    assert_eq!(items[0].label, l.text("error-window-stopped"));
                    assert!(
                        tree.nodes()
                            .any(|n| n.action == Some(TrayAction::Relaunch) && n.enabled)
                    );
                    assert!(
                        !tree
                            .nodes()
                            .any(|n| n.action == Some(TrayAction::RestoreWindowPositions)
                                && n.enabled)
                    );
                } else if permission {
                    assert_eq!(
                        items[0].label,
                        l.text(tessera_i18n::ids::UI_TRAY_STATE_PERMISSION)
                    );
                }
            }
        }
    }
}
