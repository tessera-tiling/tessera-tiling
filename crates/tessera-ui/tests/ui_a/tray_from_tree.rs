// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray backend shows the tree it is handed: a change in the tree reaches it verbatim,
//! with no menu model on the way. The words of the trees below exist only here, so a backend
//! that re-derives its menu from a model cannot show them.

use std::sync::{Arc, Mutex};

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::tray::{tooltip_text, tray_items};
use tessera_ui::tray::{
    NativeTrayBackend, NativeTrayProvider, TrayAction, TrayActionCallback, TrayAvailability,
    TrayError, TrayIcon, TrayProvider,
};

/// What the host showed, once per `publish`.
#[derive(Debug, Eq, PartialEq)]
struct Published {
    icon: TrayIcon,
    tooltip: String,
    labels: Vec<String>,
}

/// A host that records every publication instead of drawing one.
#[derive(Default)]
struct Recorder(Mutex<Vec<Published>>);

impl NativeTrayBackend for Recorder {
    fn availability(&self) -> TrayAvailability {
        TrayAvailability::Available
    }

    fn set_action_sink(&self, _on_action: TrayActionCallback) {}

    fn publish(&self, icon: TrayIcon, tree: &Tree, localizer: &Localizer) -> Result<(), TrayError> {
        self.0.lock().unwrap().push(Published {
            icon,
            tooltip: tooltip_text(tree, localizer),
            labels: tray_items(tree, localizer)
                .iter()
                .map(|item| item.label.clone())
                .collect(),
        });
        Ok(())
    }

    fn remove(&self) -> Result<(), TrayError> {
        Ok(())
    }
}

/// A tray menu whose words only this test knows: `tooltip` of the icon, `entry` of its single
/// row.
fn menu(tooltip: &str, entry: &str) -> Tree {
    let id = NodeId::root(Surface::Tray).child("menu");
    Tree::new(
        TreeNode::new(id.clone(), NodeKind::TrayMenu)
            .with_text(TextRef::verbatim(tooltip))
            .with_child(
                TreeNode::new(id.child("only"), NodeKind::MenuItem)
                    .with_text(TextRef::verbatim(entry))
                    .with_action(TrayAction::Quit),
            ),
    )
    .expect("the ids of the test menu are unique and nested")
}

#[test]
fn a_change_in_the_tree_reaches_the_backend_without_passing_through_the_model() {
    let recorder = Arc::new(Recorder::default());
    let backend: Arc<dyn NativeTrayBackend + Send + Sync> = recorder.clone();
    let provider = NativeTrayProvider::with_backend(backend);
    let handle = provider
        .spawn(
            TrayIcon::Enabled,
            &menu("tooltip-one", "entry-one"),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            Arc::new(Localizer::with_locale("en")),
            Arc::new(|_| {}),
        )
        .expect("the host takes the tray");

    handle
        .update(
            TrayIcon::Disabled,
            &menu("tooltip-two", "entry-two"),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        )
        .expect("the host takes the new tree");

    assert_eq!(
        *recorder.0.lock().unwrap(),
        vec![
            Published {
                icon: TrayIcon::Enabled,
                tooltip: "tooltip-one".to_owned(),
                labels: vec!["entry-one".to_owned()],
            },
            Published {
                icon: TrayIcon::Disabled,
                tooltip: "tooltip-two".to_owned(),
                labels: vec!["entry-two".to_owned()],
            },
        ],
        "the host shows the tree it is handed, word for word"
    );
}
