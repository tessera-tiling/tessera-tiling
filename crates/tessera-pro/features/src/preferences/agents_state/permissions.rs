// SPDX-License-Identifier: Elastic-2.0
use super::*;
impl AgentsPageState {
    pub(super) fn tool_input(&mut self, node: &NodeId, input: &Edit) -> Option<Vec<PageEffect>> {
        use agents::subjects::{LEVELS, actions};
        use tessera_ui::preferences::mcp_levels::Permissions;
        if node.name() == Some("retry") {
            return Some(self.send(PreferencesChange::SetMcpEnabled(true), None, Some(node)));
        }
        let subject = node.key("row")?;
        if node.name() == Some("title") && node.key("group") == Some("ui-mcp-tools-title") {
            self.folds.toggle(
                &agents::page_id(&self.parent)
                    .keyed("group", "ui-mcp-tools-title")
                    .child("card")
                    .keyed("row", subject),
                false,
            );
            return Some(vec![]);
        }
        let all = actions(
            self.model
                .general
                .workspace_assignments_unsupported
                .is_none(),
        );
        let general = &self.model.general;
        let mut policy = Permissions::new(&all, general.mcp_mode, &general.mcp_allowed_tools);
        let changed = if let Some(key) = node.key("level") {
            let level = LEVELS.iter().position(|k| *k == key)?;
            if level == policy.level(subject) {
                return Some(vec![]);
            }
            policy.level_change(subject, level, &self.removed)
        } else {
            let name = node.key("tool").or_else(|| node.key("remove"))?;
            if let Edit::Toggle(on) = input
                && policy.allows(name) == *on
            {
                return Some(vec![]);
            }
            policy.toggle(name, &mut self.removed)
        };
        self.refused = !changed;
        if !changed {
            return Some(vec![]);
        }
        let (mode, tools) = policy.saved();
        Some(self.send(
            PreferencesChange::SetMcpPermissions { mode, tools },
            Some(ControlId::McpToolsScope.id()),
            Some(node),
        ))
    }
}
