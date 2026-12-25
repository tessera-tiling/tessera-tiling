// SPDX-License-Identifier: GPL-3.0-or-later
//! The health strip of the About page: hidden controls, capabilities and the integration group.

use super::super::rows::LINE_ROW;
use super::*;

/// The row of the advanced log: the title and the line under it say what the switch does, the
/// switch is at the end. It carries the control id of the setting, so the peer sends the change
/// the setting stands for.
pub(super) fn debug_info_row(
    bindings: &mut Commands,
    fold: &NodeId,
    model: &PreferencesModel,
) -> TreeNode {
    let row = fold.keyed("row", ControlId::DebugShowInfo.id());
    let description = row.child("description");
    TreeNode::new(row.clone(), NodeKind::ListRow)
        .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO))
        .with_child(
            TreeNode::new(description.clone(), NodeKind::Note)
                .with_text(TextRef::new(tessera_i18n::ids::UI_TOOLTIP_SHOW_DEBUG_INFO)),
        )
        .with_child(
            bindings
                .control(
                    row.keyed("control", ControlId::DebugShowInfo.id()),
                    NodeKind::Switch,
                    Message::Setting,
                )
                .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO))
                .with_state(NodeState::Checked(model.debug.debug_layout_info))
                .with_described_by([description])
                .with_anchor(ControlId::DebugShowInfo.id()),
        )
}

/// What the system does not offer, as nodes: the group with its hint under the heading, over a
/// card with one row per capability and the reason the session gave for it.
pub(super) fn hidden(page: &NodeId, state: &AboutState) -> TreeNode {
    let group = headed_section(page, "hidden", tessera_i18n::ids::UI_ABOUT_HIDDEN_TITLE)
        .with_anchor("about.hidden");
    let card = group.id.child("card");
    let rows = state.hidden_control_rows();
    let rows = if rows.is_empty() {
        vec![
            TreeNode::new(card.child("none"), NodeKind::ListRow)
                // One line: it stands in the middle of the least height of a row.
                .with_layout(LINE_ROW)
                .with_child(
                    TreeNode::new(card.child("none").child("title"), NodeKind::Info)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_ABOUT_HIDDEN_NONE))
                        .with_layout(LayoutSpec {
                            weight: Weight::Medium,
                            ..LayoutSpec::of(NodeKind::Info)
                        }),
                ),
        ]
    } else {
        rows.iter()
            .enumerate()
            .map(|(at, row)| capability(&card.keyed("row", at.to_string()), row))
            .collect()
    };
    let hint = TreeNode::new(group.id.child("hint"), NodeKind::Note)
        .with_text(TextRef::new(tessera_i18n::ids::UI_ABOUT_HIDDEN_HINT).arg(
            "command",
            TextArg::Data(crate::view_model::DEBUG_INFO_COMMAND.to_owned()),
        ))
        .with_code(crate::view_model::DEBUG_INFO_COMMAND)
        // `.group>h3` margin-bottom 8, `.group>.hint` margin-top -4: the hint stands 4 under it.
        .with_layout(LayoutSpec {
            lead: Some(Spacing::Tight),
            title_inset: Some(Spacing::HeadingIndent),
            // The descriptions of the About page read at one size, the page's own.
            text: Some(Text::Body),
            ..LayoutSpec::of(NodeKind::Note)
        });
    // The heading is a sibling of the card, so the card is named by it for a reader.
    let card = super::super::rows::card_at(group.id.child("card"), rows)
        .with_accessible_name(TextRef::new(tessera_i18n::ids::UI_ABOUT_HIDDEN_TITLE));
    group.with_child(hint).with_child(card)
}

/// One capability the system does not offer: its name over the reason, both the session's text.
pub(super) fn capability(id: &NodeId, row: &HiddenControlRow) -> TreeNode {
    let title = TreeNode::new(id.child("title"), NodeKind::Info)
        .with_state(NodeState::Text(row.title.clone()))
        .with_layout(LayoutSpec {
            weight: Weight::Medium,
            ..LayoutSpec::of(NodeKind::Info)
        });
    let reason = TreeNode::new(id.child("reason"), NodeKind::Note)
        .with_state(NodeState::Text(row.reason.clone()));
    TreeNode::new(id.clone(), NodeKind::ListRow)
        .with_layout(LayoutSpec {
            axis: Axis::Vertical,
            align: Align::Start,
            gap: Some(Spacing::Help),
            compact: Compact::Keep,
            ..LayoutSpec::of(NodeKind::ListRow)
        })
        .with_child(title)
        .with_child(reason)
}

/// The integration group as the About page draws it: its heading over a ruled card whose rows pad
/// and rule themselves as the rows of the Session card (the title with its description, the
/// state), and the buttons that change the state at the end of the line under the card. The
/// buttons keep the ids of the shared group, so each is still a child of the group by its id.
pub(super) fn integration_group(
    bindings: &mut Commands,
    page: &NodeId,
    strip: &IntegrationStrip,
) -> Option<TreeNode> {
    let mut group = integration::group_with(page, strip, |action| {
        action_button_node(
            bindings,
            page,
            match action {
                IntegrationAction::Install => Action::Install,
                IntegrationAction::Remove => Action::Remove,
            },
        )
    })?;
    let card_id = group.id.child("card");
    let mut parts = std::mem::take(&mut group.children).into_iter();
    let (mut title, mut description, mut state) = (parts.next()?, parts.next()?, parts.next()?);
    title.id = card_id.child("title");
    description.id = title.id.child("description");
    state.id = card_id.child("state");
    for row in [&mut title, &mut state] {
        row.kind = NodeKind::ListRow;
        row.layout = LayoutSpec::of(NodeKind::ListRow);
    }
    let mut card = ruled_card(
        &group.id,
        [title.with_child(description), state].map(|mut row| {
            row.look = Look::FormRow;
            row
        }),
    );
    card.layout.size = SizeRule::Fill;
    Some(
        group
            .with_layout(LayoutSpec {
                align: Align::End,
                gap: Some(Spacing::Heading),
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_heading(HeadingLevel::Two)
            .with_look(Look::Headed)
            .with_child(card)
            .with_children(parts),
    )
}

pub(super) fn health_card(
    strip: &NodeId,
    key: &'static str,
    title_id: tessera_i18n::Message,
    status_id: tessera_i18n::Message,
    level: Level,
    symbol: Symbol,
) -> TreeNode {
    let card = strip.keyed("card", key);
    TreeNode::new(card.clone(), NodeKind::Card)
        .with_look(Look::StatusBanner)
        .with_level(level)
        .with_symbol(symbol)
        .with_layout(LayoutSpec {
            flush: true,
            align: Align::Stretch,
            gap: Some(Spacing::Tight),
            pad: Some(Spacing::Related),
            bar: Some(Measure::HealthBar),
            // A card of the strip (`.health-strip`: `repeat(4, 1fr)`) is only as wide as the
            // gallery's: four share the line in the wide window, two in the narrow one.
            size: SizeRule::AtLeast(Measure::GalleryCardMinWidth),
            ..LayoutSpec::of(NodeKind::Card)
        })
        .with_child(
            TreeNode::new(card.child("title"), NodeKind::Info)
                .with_text(TextRef::new(title_id))
                .with_layout(LayoutSpec {
                    weight: Weight::Semibold,
                    ..LayoutSpec::of(NodeKind::Info)
                }),
        )
        .with_child(
            TreeNode::new(card.child("status"), NodeKind::Note)
                .with_text(TextRef::new(status_id))
                .with_level(level)
                .with_look(Look::BannerDetail),
        )
}

/// The 4-card Session Health Strip below the identity card: Compositor/Permission,
/// Global Shortcuts, Window Reconciliation, and Autostart, each with traffic-light status.
pub(super) fn health_strip(
    page: &NodeId,
    state: &AboutState,
    model: &PreferencesModel,
) -> TreeNode {
    let strip = page.child("health");

    let (comp_level, comp_symbol, comp_status) = if model.debug.window_manager_reachable() {
        (
            Level::Success,
            Symbol::StatusGranted,
            tessera_i18n::ids::UI_ABOUT_HEALTH_OK,
        )
    } else if state.integration().status.is_some() || model.debug.backend.is_some() {
        (
            Level::Warning,
            Symbol::Warning,
            tessera_i18n::ids::UI_ABOUT_HEALTH_COMPOSITOR_ATTENTION,
        )
    } else {
        (
            Level::Failure,
            Symbol::StatusDenied,
            tessera_i18n::ids::UI_ABOUT_HEALTH_COMPOSITOR_UNAVAILABLE,
        )
    };

    let (sc_level, sc_symbol, sc_status) = match model.shortcuts.registration {
        ShortcutRegistration::Registered if shown_collisions(model).is_empty() => (
            Level::Success,
            Symbol::StatusGranted,
            tessera_i18n::ids::UI_ABOUT_HEALTH_OK,
        ),
        ShortcutRegistration::Registered => (
            Level::Failure,
            Symbol::StatusDenied,
            tessera_i18n::ids::UI_ABOUT_HEALTH_SHORTCUTS_COLLISION,
        ),
        ShortcutRegistration::NotRegistered => (
            Level::Failure,
            Symbol::StatusDenied,
            tessera_i18n::ids::UI_ABOUT_HEALTH_SHORTCUTS_UNREGISTERED,
        ),
        ShortcutRegistration::Disconnected => (
            Level::Warning,
            Symbol::Warning,
            tessera_i18n::ids::UI_ABOUT_HEALTH_SHORTCUTS_DISCONNECTED,
        ),
    };

    let (rec_level, rec_symbol, rec_status) = match &model.debug.diagnostic_summary {
        _ if model.stopped => (
            Level::Failure,
            Symbol::Warning,
            tessera_i18n::ids::UI_CONFIG_NO_CONTACT,
        ),
        _ if model.configuration_fault.is_some() => (
            Level::Warning,
            Symbol::Warning,
            tessera_i18n::ids::UI_CONFIG_STATE_PAUSED,
        ),
        Some(summary)
            if summary.divergences.is_empty() && area_rules_without_effect(model) == 0 =>
        {
            (
                Level::Success,
                Symbol::StatusGranted,
                tessera_i18n::ids::UI_ABOUT_HEALTH_OK,
            )
        }
        Some(_) => (
            Level::Warning,
            Symbol::Warning,
            tessera_i18n::ids::UI_ABOUT_HEALTH_RECONCILIATION_WARN,
        ),
        None => (
            Level::Warning,
            Symbol::StatusUnknown,
            tessera_i18n::ids::UI_ABOUT_HEALTH_RECONCILIATION_UNKNOWN,
        ),
    };

    let (auto_level, auto_symbol, auto_status) = match &model.application.autostart {
        AutostartState::Enabled => (
            Level::Success,
            Symbol::StatusGranted,
            tessera_i18n::ids::UI_ABOUT_HEALTH_AUTOSTART_ON,
        ),
        AutostartState::Disabled => (
            Level::Warning,
            Symbol::StatusUnknown,
            tessera_i18n::ids::UI_ABOUT_HEALTH_AUTOSTART_OFF,
        ),
        AutostartState::Unavailable { .. } => (
            Level::Failure,
            Symbol::StatusDenied,
            tessera_i18n::ids::UI_ABOUT_HEALTH_AUTOSTART_UNAVAILABLE,
        ),
    };

    TreeNode::new(strip.clone(), NodeKind::Group)
        .with_text(TextRef::new(tessera_i18n::ids::UI_ABOUT_HEALTH_TITLE))
        .with_heading(HeadingLevel::Two)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Stretch,
            gap: Some(Spacing::Related),
            wrap: true,
            // Four cards a line, two at the narrowest width the window holds
            // (`repeat(4, 1fr)`, `repeat(2, 1fr)` in the narrow window).
            grid: Some((Measure::GalleryCardMinWidth, 4)),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(health_card(
            &strip,
            "compositor",
            tessera_i18n::ids::UI_ABOUT_HEALTH_COMPOSITOR,
            comp_status,
            comp_level,
            comp_symbol,
        ))
        .with_child(health_card(
            &strip,
            "shortcuts",
            tessera_i18n::ids::UI_ABOUT_HEALTH_SHORTCUTS,
            sc_status,
            sc_level,
            sc_symbol,
        ))
        .with_child(health_card(
            &strip,
            "reconciliation",
            tessera_i18n::ids::UI_ABOUT_HEALTH_RECONCILIATION,
            rec_status,
            rec_level,
            rec_symbol,
        ))
        .with_child(health_card(
            &strip,
            "autostart",
            tessera_i18n::ids::UI_ABOUT_HEALTH_AUTOSTART,
            auto_status,
            auto_level,
            auto_symbol,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_card_has_no_outer_margin() {
        let strip = NodeId::root(crate::toolkit::id::Surface::Preferences);
        let card = health_card(
            &strip,
            "autostart",
            tessera_i18n::ids::UI_ABOUT_HEALTH_AUTOSTART,
            tessera_i18n::ids::UI_ABOUT_HEALTH_OK,
            Level::Success,
            Symbol::StatusGranted,
        );
        assert!(card.layout.flush);
        assert_eq!(card.layout.pad, Some(Spacing::Related));
    }
}
