// SPDX-License-Identifier: GPL-3.0-or-later
//! The "Application" page of the Preferences window: how Tessera presents itself —
//! the language and the look of the interface, how it starts and shows its icon, and the
//! notices. The permission consent of a system that asks for one before Tessera may move a
//! window is declared in [`super::permission`].
//!
//! Everything comes from the page the draft describes; this builder keeps nothing. Every text
//! is a catalog id; the name of a value the reader gave travels as data in the sentence that
//! carries it.

use crate::view_model::draft::application::ACCESS_NOTE;
use tessera_i18n::Localizer;

use super::rows::{RowsError, row_at, rows};
use crate::preferences::edit::ControlId;
use crate::preferences::navigation::SectionId;
use crate::toolkit::component::{Level, Look, NodeKind, TextRef, TreeNode};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{Align, Axis, Compact, LayoutSpec};
use crate::toolkit::names::Spacing;
use crate::toolkit::profile::Profile;
use crate::view_model::{ControlKind, PreferencesPage, SectionControlDescriptor};

/// The id of the page under `content`; every node of the page hangs from it.
pub fn page_id(content: &NodeId) -> NodeId {
    content.keyed("page", SectionId::Application.id())
}

/// The page, a group under `content`: the groups and rows of the controls in page order. Two
/// things are composed instead of listed: the test of a notice sits in the row that chooses
/// the channel, under the radios, and the way to the system settings is a group of its own
/// after the notices, under the line that says what the system allows.
pub fn page<P: Profile>(content: &NodeId, page: &PreferencesPage) -> Result<TreeNode, RowsError> {
    let id = page_id(content);
    let composed = |control: &SectionControlDescriptor| {
        [
            ControlId::TestNotification.id(),
            ControlId::OpenNotificationSettings.id(),
            ControlId::OpenAutostartSettings.id(),
            ControlId::UiStyleRelaunch.id(),
            ACCESS_NOTE,
        ]
        .contains(&control.id.as_str())
    };
    let listed = PreferencesPage {
        controls: page
            .controls
            .iter()
            .filter(|control| !composed(control))
            .cloned()
            .collect(),
        ..page.clone()
    };
    let mut nodes = rows::<P>(&id, &listed)?;
    let control = |wanted: &str| page.controls.iter().find(|control| control.id == wanted);
    if let Some(channel) = channel_row_mut(&mut nodes)
        && let Some(test) = control(ControlId::TestNotification.id())
    {
        let test = test_of_notice::<P>(&channel.id, test)?;
        channel.children.push(test);
    }
    if let Some(relaunch) = control(ControlId::UiStyleRelaunch.id())
        && let Some(look) = look_row_mut(&mut nodes)
    {
        relaunch_in_look(look, relaunch);
    }
    if let Some(autostart_open) = control(ControlId::OpenAutostartSettings.id())
        && let Some(autostart_row) = autostart_row_mut(&mut nodes)
    {
        autostart_approval_in_row(autostart_row, autostart_open);
    }
    if let (Some(note), Some(open)) = (
        control(ACCESS_NOTE),
        control(ControlId::OpenNotificationSettings.id()),
    ) {
        nodes.push(access_group(&id, note, open));
    }
    Ok(TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Section),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(nodes))
}

/// The row that chooses the channel the notices show in.
fn channel_row_mut(nodes: &mut [TreeNode]) -> Option<&mut TreeNode> {
    nodes.iter_mut().find_map(|node| {
        if node.kind == NodeKind::ListRow
            && node.id.key("row") == Some(ControlId::NotificationStyle.id())
        {
            Some(node)
        } else {
            channel_row_mut(&mut node.children)
        }
    })
}

/// The row that chooses the look of the interface.
fn look_row_mut(nodes: &mut [TreeNode]) -> Option<&mut TreeNode> {
    nodes.iter_mut().find_map(|node| {
        if node.kind == NodeKind::ListRow && node.id.key("row") == Some(ControlId::UiStyle.id()) {
            Some(node)
        } else {
            look_row_mut(&mut node.children)
        }
    })
}

/// The row that toggles start at login.
fn autostart_row_mut(nodes: &mut [TreeNode]) -> Option<&mut TreeNode> {
    nodes.iter_mut().find_map(|node| {
        if node.kind == NodeKind::ListRow && node.id.key("row") == Some(ControlId::Autostart.id()) {
            Some(node)
        } else {
            autostart_row_mut(&mut node.children)
        }
    })
}

/// The autostart approval-required notice, rendered as a warning banner with an ordinary action.
fn autostart_approval_in_row(autostart: &mut TreeNode, open: &SectionControlDescriptor) {
    let group = autostart.id.keyed("row", &open.id);
    let mut banner = super::notices::banner(
        &group,
        "autostart-approval",
        Level::Warning,
        [
            tessera_i18n::ids::UI_AUTOSTART_APPROVAL_TITLE,
            tessera_i18n::ids::ERROR_APP_AUTOSTART_REQUIRES_APPROVAL,
        ]
        .map(TextRef::new),
        Some(TextRef::new(
            tessera_i18n::ids::UI_LABEL_OPEN_AUTOSTART_SETTINGS,
        )),
    );
    super::notices::band_shape(&mut banner, true);
    if let Some(button) = banner
        .children
        .iter_mut()
        .find(|child| child.kind == NodeKind::Button)
    {
        button.read_only = true;
    }
    autostart
        .children
        .push(TreeNode::new(group, NodeKind::Group).with_child(banner));
}

/// The look saved: a status banner under the look row says it takes effect at the next start and
/// offers an ordinary button that restarts now.
fn relaunch_in_look(look: &mut TreeNode, relaunch: &SectionControlDescriptor) {
    // The group takes the id of the row it replaces, so the events of the button still name
    // the control they edit.
    let group = look.id.keyed("row", &relaunch.id);
    let mut banner = super::notices::titled(super::notices::banner(
        &group,
        "relaunch",
        Level::Info,
        [TextRef::new(ControlId::UiStyleRelaunch.label_id())],
        Some(TextRef::new(tessera_i18n::ids::UI_BUTTON_RELAUNCH_NOW)),
    ));
    if let Some(button) = banner
        .children
        .iter_mut()
        .find(|child| child.kind == NodeKind::Button)
    {
        button.read_only = true;
    }
    look.children
        .push(TreeNode::new(group, NodeKind::Group).with_child(banner));
}

/// The test of a notice: the button that shows one and the line that says what it shows,
/// side by side (the line goes under the button when the width is short). The row that would
/// carry the title is not drawn: the button names the action.
fn test_of_notice<P: Profile>(
    channel: &NodeId,
    control: &SectionControlDescriptor,
) -> Result<TreeNode, RowsError> {
    // The group takes the id of the row it replaces, so the events of the button still name
    // the control they edit.
    let group = channel.keyed("row", &control.id);
    let mut parts = row_at::<P>(&group, control)?.children;
    parts.sort_by_key(|part| part.kind != NodeKind::Button);
    parts.iter_mut().for_each(|part| part.read_only = true);
    Ok(TreeNode::new(group, NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Related),
            wrap: true,
            compact: Compact::Stack,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(parts))
}

/// What the system allows, rendered as a status banner with a prominent button to open system
/// notification settings: the banner stands in the row of a card (`.list.form > .row`), and the
/// group has no heading.
fn access_group(
    page: &NodeId,
    note: &SectionControlDescriptor,
    open: &SectionControlDescriptor,
) -> TreeNode {
    let group = page.keyed("group", ACCESS_NOTE);
    let row_parent = group.keyed("row", &open.id);
    let level = match note.label_id {
        Some(
            tessera_i18n::ids::UI_NOTIFICATION_ACCESS_DENIED
            | tessera_i18n::ids::UI_NOTIFICATION_ACCESS_ALERTS_OFF,
        ) => Level::Warning,
        _ => Level::Info,
    };
    let mut banner = super::notices::banner(
        &row_parent,
        "access",
        level,
        [tessera_i18n::ids::UI_NOTIFICATION_ACCESS_TITLE]
            .into_iter()
            .chain(note.label_id)
            .map(TextRef::new),
        Some(TextRef::new(
            tessera_i18n::ids::UI_BUTTON_OPEN_NOTIFICATION_SETTINGS,
        )),
    );
    // `.banner.info`: a neutral title over smaller details.
    super::notices::band_shape(&mut banner, true);
    if let Some(button) = banner
        .children
        .iter_mut()
        .find(|child| child.kind == NodeKind::Button)
    {
        button.read_only = true;
        button.prominent = true;
    }
    // `.list.form > .row`: the banner stands in the row of a card, the row padding itself.
    TreeNode::new(group, NodeKind::Card)
        .with_layout(LayoutSpec {
            flush: true,
            ..LayoutSpec::of(NodeKind::Card)
        })
        .with_child(
            TreeNode::new(row_parent, NodeKind::Group)
                .with_look(Look::FormRow)
                .with_child(banner),
        )
}

/// The line that says the look takes effect at the next start, with the button that restarts
/// now, under the look row of `page`. The state adds it once the session saved a look; a page
/// with no look row (another section, a host with one look) is left as it is.
pub(crate) fn offer_relaunch(page: &mut PreferencesPage, localizer: &Localizer) {
    let Some(at) = page
        .controls
        .iter()
        .position(|control| control.id == ControlId::UiStyle.id())
    else {
        return;
    };
    let mut offer = SectionControlDescriptor::plain(
        localizer,
        ControlId::UiStyleRelaunch.id(),
        ControlKind::Action,
        true,
        ControlId::UiStyleRelaunch.label_id(),
        String::new(),
    );
    offer.group.clone_from(&page.controls[at].group);
    page.controls.insert(at + 1, offer);
}
