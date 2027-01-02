// SPDX-License-Identifier: Elastic-2.0
//! The tray submenu that restores a saved window session.

use tessera_app::{Feature, PageHost, TrayContribution};
use tessera_ui::toolkit::component::{NodeKind, TextRef, TreeNode};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::tray::TrayAction;

/// Adds the submenu that restores a saved window session: each session by its name, which is
/// the user's own data.
pub struct WindowSessionsTray;

impl TrayContribution for WindowSessionsTray {
    fn requires(&self) -> Feature {
        Feature::WINDOW_SESSIONS
    }
    fn entries(&self, menu: &NodeId, host: &dyn PageHost) -> Vec<TreeNode> {
        let Some(facts) = host.window_sessions() else {
            return vec![];
        };
        let id = menu.child("restore-session");
        let sessions = facts.saved.iter().map(|saved| {
            let name = saved.name.as_str().to_owned();
            entry(
                id.keyed("session", name.clone()),
                TextRef::verbatim(name.clone()),
            )
            .with_action(TrayAction::RestoreSession(name.clone()))
        });
        let children: Vec<_> = sessions.collect();
        vec![
            entry(
                id.clone(),
                TextRef::new(crate::i18n::ids::UI_TRAY_RESTORE_SESSION),
            )
            .with_enabled(!children.is_empty())
            .with_children(children),
        ]
    }
}

fn entry(id: NodeId, text: TextRef) -> TreeNode {
    TreeNode::new(id, NodeKind::MenuItem).with_text(text)
}
