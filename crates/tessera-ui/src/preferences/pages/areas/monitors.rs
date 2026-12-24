// SPDX-License-Identifier: GPL-3.0-or-later
//! The monitor tabs and selector of the Areas page.

use super::*;

/// The available monitor scopes and the current selection.
/// A selector is needed only when the page can narrow to multiple monitors.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MonitorTabs {
    pub monitors: Vec<(u32, String)>,
    pub current: Option<u32>,
}

impl MonitorTabs {
    /// Whether monitor scope selection is needed.
    pub fn shown(&self) -> bool {
        self.monitors.len() > 1
    }

    /// The monitor the board and the list narrow to, `None` while they show every monitor.
    pub fn tab(&self) -> Option<u32> {
        self.shown().then_some(self.current).flatten()
    }
}

/// The proportional monitor topology used by the scope selector.
pub(crate) fn topology_model(tabs: &MonitorTabs, model: &PreferencesModel) -> MonitorTopology {
    let mut next_x: i32 = 0;
    let monitors = tabs
        .monitors
        .iter()
        .map(|(id, name)| {
            let (width, height) = model.monitor_sizes.get(id).copied().unwrap_or((1920, 1080));
            let rect = MonitorRect {
                id: *id,
                name: name.clone(),
                connector: model.monitor_connectors.get(id).cloned().flatten(),
                x: next_x,
                y: 0,
                width,
                height,
                active: tabs.tab() == Some(*id),
                focused: model.focused_output == Some(*id),
            };
            next_x = next_x.saturating_add_unsigned(width).saturating_add(120);
            rect
        })
        .collect();
    MonitorTopology { monitors }
}

pub(super) fn scope_label(scope: &MonitorScopeSpec) -> TextRef {
    TextRef::new(tessera_i18n::ids::UI_AREAS_MONITOR_SCOPE)
        .arg("monitor", TextArg::Data(scope.monitor_name.clone()))
}

pub(super) fn scope_resolution(scope: &MonitorScopeSpec) -> TextRef {
    TextRef::new(areas_text::CARD_RESOLUTION)
        .arg("width", TextArg::Count(i64::from(scope.width)))
        .arg("height", TextArg::Count(i64::from(scope.height)))
}

pub(super) fn scope_caption(scope: &MonitorScopeSpec) -> TextRef {
    TextRef::new(tessera_i18n::ids::UI_AREAS_CARD_CAPTION_2)
        .arg("first", TextArg::Text(scope_label(scope)))
        .arg("second", TextArg::Text(scope_tag(scope)))
}

/// The tag beside the scope: `DP-2 · 2560 × 1440` when the connector says more than the name,
/// else the resolution alone.
pub(super) fn scope_tag(scope: &MonitorScopeSpec) -> TextRef {
    match scope
        .connector
        .as_deref()
        .filter(|connector| *connector != scope.monitor_name)
    {
        Some(connector) => TextRef::new(tessera_i18n::ids::UI_AREAS_CARD_CAPTION_2)
            .arg("first", TextArg::Data(connector.to_owned()))
            .arg("second", TextArg::Text(scope_resolution(scope))),
        None => scope_resolution(scope),
    }
}

/// Single monitor topology selector with scope and anti-clipping minimum width.
pub(super) fn monitor_selector(
    bindings: &mut Bindings,
    page: &NodeId,
    tabs: &MonitorTabs,
    model: &PreferencesModel,
) -> Option<TreeNode> {
    tabs.shown().then(|| {
        let topo = topology_model(tabs, model);
        let frame = PreviewFrame::monitor_topology(topo.aspect());
        let card = page.child("monitors");
        let scope = card.child("monitor-scope");
        bindings.0.insert(scope.clone(), Message::CycleMonitor);
        let chosen = tabs.tab();
        let mut node = TreeNode::new(scope.clone(), NodeKind::Group)
            .with_preview(frame)
            .with_monitor_topology(topo.clone())
            .with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                align: Align::Center,
                gap: Some(Spacing::Tight),
                wrap: true,
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_children(topo.monitors.iter().map(|mon| {
                let chip = bindings
                    .control(
                        scope.keyed("monitor", mon.id.to_string()),
                        NodeKind::Chip,
                        Message::Monitor(mon.id),
                    )
                    .with_text(TextRef::verbatim(&mon.name))
                    .with_accessible_name(
                        TextRef::new(tessera_i18n::ids::UI_AREAS_FILTER_FOR)
                            .arg("name", TextArg::Data(mon.name.clone())),
                    )
                    .with_state(NodeState::Checked(chosen == Some(mon.id)));
                // A connector the name does not already carry is the chip's second line.
                match mon
                    .connector
                    .as_deref()
                    .filter(|connector| *connector != mon.name)
                {
                    Some(connector) => chip.with_summary(TextRef::verbatim(connector)),
                    None => chip,
                }
            }));
        let Some(active) = topo.active_scope() else {
            return node;
        };
        node = node.with_accessible_name(scope_caption(&active));
        // The strip is one card: the monitors, then the footer that names the scope (`.mon-scope`).
        let foot = card.child("scope-head");
        TreeNode::new(card, NodeKind::Card)
            .with_look(Look::MonitorScope)
            // The monitors stand centred in the card (`.mon-topology`); the head spans it.
            .with_layout(LayoutSpec {
                flush: true,
                align: Align::Center,
                ..LayoutSpec::of(NodeKind::Card)
            })
            .with_child(node)
            .with_child(
                // One line: the name at the start, the tag at the end (`justify-content:
                // space-between`).
                TreeNode::new(foot.clone(), NodeKind::Group)
                    .with_look(Look::MonitorScopeHead)
                    .with_layout(LayoutSpec {
                        axis: Axis::Horizontal,
                        align: Align::Center,
                        span: Span::Full,
                        gap: Some(Spacing::Tight),
                        ..LayoutSpec::of(NodeKind::Group)
                    })
                    .with_child(
                        TreeNode::new(foot.child("label"), NodeKind::Info)
                            .with_text(scope_label(&active))
                            .with_layout(LayoutSpec {
                                size: SizeRule::Fill,
                                ..LayoutSpec::of(NodeKind::Info)
                            }),
                    )
                    .with_child(
                        TreeNode::new(foot.child("resolution"), NodeKind::Info)
                            .with_text(scope_tag(&active))
                            .with_look(Look::Tag(TagTone::Muted)),
                    ),
            )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monitor_card_has_no_outer_margin() {
        let tabs = MonitorTabs {
            monitors: vec![(1, "A".into()), (2, "B".into())],
            current: Some(1),
        };
        let model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
        let page = NodeId::root(crate::toolkit::id::Surface::Preferences);
        let card = monitor_selector(&mut Bindings::default(), &page, &tabs, &model).unwrap();
        assert!(card.layout.flush);
    }
}
