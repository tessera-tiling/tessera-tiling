// SPDX-License-Identifier: Elastic-2.0
//! The tray submenu that restores a saved window session.

use tessera_ui::extension::{FeatureGate, TrayContribution};
use tessera_ui::toolkit::component::{NodeKind, TextRef, TreeNode};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::tray::{TrayAction, TrayMenuModel};

/// Adds the submenu that restores a saved window session: each session by its name, which is
/// the user's own data. Without Pro the sessions stay listed but inert, and a last entry says
/// Pro is required and opens its page. Where sessions are not offered there is no submenu.
pub struct WindowSessionsTray;

impl TrayContribution for WindowSessionsTray {
    fn entries(&self, menu: &NodeId, model: &TrayMenuModel) -> Vec<TreeNode> {
        let unlocked = match model.window_sessions_access {
            FeatureGate::Available => true,
            FeatureGate::Locked => false,
            FeatureGate::Unsupported => return Vec::new(),
        };
        let id = menu.child("restore-session");
        let sessions = model.window_sessions.iter().map(|name| {
            entry(
                id.keyed("session", name.clone()),
                TextRef::verbatim(name.clone()),
            )
            .with_action(TrayAction::RestoreSession(name.clone()))
            .with_enabled(unlocked)
        });
        let pro = (!unlocked).then(|| {
            entry(
                id.child("pro"),
                TextRef::new(tessera_i18n::ids::ERROR_PRO_REQUIRED),
            )
            .with_action(TrayAction::OpenPage(super::pro::SECTION))
        });
        let children: Vec<TreeNode> = sessions.chain(pro).collect();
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
