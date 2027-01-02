// SPDX-License-Identifier: GPL-3.0-or-later
//! Checks that a provider runs over the pages that an extension contributes.

use super::*;

/// The displayed position removed, the new length and the expected position.
/// An empty list returns to New. Run the same cases on contributed sheets and the real page.
pub fn check_removal_focus(mut check: impl FnMut(usize, usize, Option<usize>)) {
    for (removed, remaining, target) in [(1, 3, Some(1)), (1, 1, Some(0)), (0, 0, None)] {
        check(removed, remaining, target);
    }
}

/// Exercise a contributed page through a provider's dialog selection and event lookup.
/// The page owns the draft even when a session update replaces the tree behind it.
pub fn assert_page_sheet(mut presented: impl FnMut(&dyn PreferencesPage) -> Option<TreeNode>) {
    use tessera_ui::preferences::pages::dialogs;
    struct Page {
        tree: Tree,
        dialog: Option<Tree>,
        opener: Option<NodeId>,
        draft: String,
    }
    impl Page {
        fn show(&mut self, key: &str) {
            let page = &self.tree.root().id;
            let id = dialogs::sheet_id(page, key);
            self.dialog = Some(
                Tree::new(dialogs::sheet(
                    page,
                    key,
                    TextRef::verbatim(self.draft.clone()),
                    [
                        TreeNode::new(id.child("cancel"), NodeKind::Button),
                        TreeNode::new(id.child("delete"), NodeKind::Button),
                        TreeNode::new(id.child("confirm"), NodeKind::Button),
                    ],
                ))
                .unwrap(),
            );
        }
    }
    impl PreferencesPage for Page {
        fn section(&self) -> SectionId {
            FAKE_SECTION
        }
        fn tree(&self) -> &Tree {
            &self.tree
        }
        fn dialog(&self) -> Option<&Tree> {
            self.dialog.as_ref()
        }
        fn focus_return(&self) -> Option<NodeId> {
            self.opener.clone()
        }
        fn handle_event(&mut self, node: &NodeId, _: Edit) -> Option<Vec<PageEffect>> {
            match node.name()? {
                "new" | "edit" => {
                    self.opener = Some(node.clone());
                    self.show("edit");
                }
                "cancel" => self.dialog = None,
                "delete" => self.show("delete"),
                "confirm" => {
                    let root = self.tree.root();
                    let removed = self.opener.as_ref()?.key("edit")?.parse().ok()?;
                    let remaining = root.children.len() - 2; // Exclude New and the deleted row.
                    let edit = |at: usize| root.id.keyed("edit", at.to_string());
                    let new = root.id.child("new");
                    self.opener =
                        Some(tessera_ui::preferences::pages::driver::focus_after_removal(
                            removed,
                            0..remaining,
                            edit,
                            || new.clone(),
                        ));
                    self.tree = list(&root.id, remaining);
                    self.dialog = None;
                }
                _ => return None,
            }
            Some(vec![PageEffect::Realize])
        }
        fn handle_escape(&mut self) -> Vec<PageEffect> {
            if self.dialog().unwrap().root().id.key("sheet") == Some("delete") {
                self.show("edit");
            } else {
                self.dialog = None;
            }
            vec![PageEffect::Realize]
        }
        fn session_changed(&mut self) -> Vec<PageEffect> {
            self.tree = Tree::new(
                self.tree
                    .root()
                    .clone()
                    .with_text(TextRef::verbatim("updated".to_owned())),
            )
            .unwrap();
            self.show("edit");
            vec![PageEffect::Realize]
        }
    }
    let id = fake_page_id(&dialogs::window_id().child("content"));
    let new = id.child("new");
    let edit = id.child("edit");
    let mut page = Page {
        tree: Tree::new(
            TreeNode::new(id.clone(), NodeKind::Group)
                .with_child(TreeNode::new(new.clone(), NodeKind::Button))
                .with_child(TreeNode::new(edit.clone(), NodeKind::Button)),
        )
        .unwrap(),
        dialog: None,
        opener: None,
        draft: String::new(),
    };
    let mut check = |page: &Page, key: &str| {
        if key.is_empty() {
            assert!(presented(page).is_none());
            return id.clone();
        }
        let shown = presented(page).expect("page sheet visible");
        assert_eq!(shown.id, dialogs::sheet_id(&id, key));
        assert_eq!(shown.text, page.dialog().unwrap().root().text);
        assert_eq!(
            dialogs::behavior(&shown).unwrap().escape,
            Some(shown.id.child("close"))
        );
        shown.id
    };
    page.handle_event(&new, Edit::Press).unwrap();
    let sheet = check(&page, "edit");
    page.handle_event(&sheet.child("cancel"), Edit::Press)
        .unwrap();
    assert_eq!(page.focus_return(), Some(new));
    check(&page, "");
    page.handle_event(&edit, Edit::Press).unwrap();
    check(&page, "edit");
    page.draft = "pending changes".into();
    page.session_changed();
    let sheet = check(&page, "edit");
    page.handle_event(&sheet.child("delete"), Edit::Press)
        .unwrap();
    check(&page, "delete");
    page.handle_escape();
    check(&page, "edit");
    page.handle_escape();
    check(&page, "");
    assert_eq!(page.focus_return(), Some(edit));

    fn list(id: &NodeId, count: usize) -> Tree {
        Tree::new(
            TreeNode::new(id.clone(), NodeKind::Group)
                .with_child(TreeNode::new(id.child("new"), NodeKind::Button))
                .with_children(
                    (0..count).map(|at| {
                        TreeNode::new(id.keyed("edit", at.to_string()), NodeKind::Button)
                    }),
                ),
        )
        .unwrap()
    }
    check_removal_focus(|removed, remaining, expected| {
        page.tree = list(&id, remaining + 1);
        let edit = |at: usize| id.keyed("edit", at.to_string());
        page.handle_event(&edit(removed), Edit::Press).unwrap();
        let editor = check(&page, "edit");
        page.handle_event(&editor.child("delete"), Edit::Press)
            .unwrap();
        let question = check(&page, "delete");
        page.handle_event(&question.child("confirm"), Edit::Press)
            .unwrap();
        check(&page, "");
        let target = expected.map_or_else(|| id.child("new"), edit);
        assert_eq!(page.focus_return(), Some(target.clone()));
        assert!(page.tree().nodes().any(|n| n.id == target && n.enabled));
    });
}
