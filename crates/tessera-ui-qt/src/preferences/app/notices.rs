// SPDX-License-Identifier: GPL-3.0-or-later
//! What the page shows beside its rows: the page notice and head, the order hint, the feedback band and its button, and the question JSON.

use super::*;
use tessera_ui::preferences::pages::notices::with_band;

impl QtApp {
    /// The page's own notice (the Undo toast of a removed rule or a moved window), as the
    /// peers realized it, with the identity the controller gives it.
    pub fn page_notice(&self) -> Option<serde_json::Value> {
        let controller = self.controller.borrow();
        let toast = controller
            .page()?
            .tree()
            .nodes()
            .find(|node| node.kind == NodeKind::Toast)?
            .clone();
        let renderer = self.renderer.borrow();
        let factory = renderer.factory();
        let record = factory.record(&toast.id)?;
        let (undo, undo_id) = toast
            .children
            .first()
            .and_then(|action| {
                let text = factory.record(&action.id)?.text.unwrap_or_default();
                Some((text, action.id.to_string()))
            })
            .unwrap_or_default();
        Some(serde_json::json!({
            "text": record.text.unwrap_or_default(),
            "undo": undo,
            "undoId": undo_id,
            "failure": record.level == Level::Failure,
            "id": controller.page_toast_id().map(PageToastId::value),
        }))
    }

    /// How to reorder the area rules, as words and key caps.
    pub fn order_hint_json(&self) -> serde_json::Value {
        let hint = self.controller.borrow().order_hint();
        hint.into_iter()
            .map(|segment| match segment {
                Segment::Text(text) => serde_json::json!({ "key": false, "text": text }),
                Segment::Key(text) => serde_json::json!({ "key": true, "text": text }),
            })
            .collect()
    }

    /// The Undo control of the page notice `toast` gained or lost the focus or the pointer; a
    /// hold for a notice that is gone is ignored.
    pub fn hold_page_toast(&self, toast: i64, held: bool) {
        let id = self.controller.borrow().page_toast_id();
        if let Some(id) = id
            && i64::try_from(id.value()).is_ok_and(|value| value == toast)
        {
            self.post(WindowInput::PageToastHeld { toast: id, held });
        }
    }

    /// The open question as QML draws it; `None` while none is open.
    pub fn question_json(&self) -> Option<serde_json::Value> {
        let controller = self.controller.borrow();
        let tree = controller.question()?;
        crate::peers::json::node_json(self.question.borrow().factory(), tree.root())
    }

    /// The title and the line under it that head the page shown, as the sidebar words them.
    pub fn page_head(&self) -> (String, String) {
        let shown = self.controller.borrow().shown();
        shell::nav(&self.model(), &self.localizer.borrow())
            .into_iter()
            .find(|entry| entry.section == shown)
            .map(|entry| (entry.title, entry.description))
            .unwrap_or_default()
    }

    /// The tree of the page shown, as the window draws it. The Layouts page has the band of the
    /// layout suggestion under its head; the failure band is the window's own on every page.
    pub(crate) fn drawn_tree(&self) -> Option<Tree> {
        let controller = self.controller.borrow();
        let page = controller.page()?;
        Some(match page.section() {
            SectionId::Layouts => with_band(page.tree(), &controller.notices()),
            _ => page.tree().clone(),
        })
    }

    /// Reads the pending layout suggestion the session holds into the band.
    pub fn offer_layout_suggestion(&self) {
        let model = self.model();
        let mut notices = self.notices.borrow_mut();
        notices.follow_configuration(&model);
        notices.offer_layout_suggestion(&model.layout_suggestions);
    }

    /// What the notices of the window say now, as the controller holds them: the failure band
    /// with the button that tries again and the look that waits for the next start.
    pub fn feedback(&self) -> Feedback {
        let controller = self.controller.borrow();
        let notices = controller.notices();
        let words = self.localizer.borrow().clone();
        let parent = content();
        let said = |node: &TreeNode| node.text.as_ref().map(|text| text.resolve(&words));
        let lines = |band: &TreeNode| -> Vec<String> {
            band.children
                .iter()
                .filter(|part| part.kind == NodeKind::Group)
                .flat_map(|group| &group.children)
                .filter(|line| {
                    line.kind == NodeKind::Note
                        && line.look != tessera_ui::toolkit::component::Look::Command
                })
                .filter_map(&said)
                .collect()
        };
        let band = notices.band_under(&parent);
        let button = band.as_ref().and_then(|band| {
            band.children
                .iter()
                .find(|part| part.kind == NodeKind::Button)
        });
        let second = band.as_ref().and_then(|b| {
            b.children
                .iter()
                .filter(|n| n.kind == NodeKind::Button)
                .nth(1)
        });
        Feedback {
            text: band
                .as_ref()
                .map(|band| lines(band).join("\n"))
                .unwrap_or_default(),
            code: band
                .as_ref()
                .and_then(|b| {
                    b.children
                        .iter()
                        .flat_map(|n| &n.children)
                        .find(|n| n.look == tessera_ui::toolkit::component::Look::Command)
                })
                .and_then(said)
                .unwrap_or_default(),
            second: second.map(|n| n.id.clone()),
            second_label: second.and_then(said).unwrap_or_default(),
            action: button.and_then(said).unwrap_or_default(),
            retry: button.map(|button| button.id.clone()),
            restart_pending: notices.restart_pending(),
        }
    }

    /// The reader pressed the button of the failure band: the change is sent again, or the
    /// permissions page opens.
    pub fn press_second(&self) {
        if let Some(node) = self.feedback().second {
            self.post(WindowInput::Edit(node, Edit::Press));
        }
    }

    pub fn press_retry(&self) {
        if let Some(node) = self.feedback().retry {
            self.post(WindowInput::Edit(node, Edit::Press));
        }
    }

    /// The tree and projected rows of the page the controller currently shows.
    #[must_use]
    pub fn shown_page_rows(
        &self,
    ) -> (
        Option<tessera_ui::toolkit::component::Tree>,
        Vec<crate::preferences::widgets::PageRow>,
    ) {
        let tree = self
            .controller
            .borrow()
            .page()
            .map(|page| page.tree().clone());
        let rows = tree
            .as_ref()
            .map(|tree| crate::preferences::widgets::rows_of_tree(tree, &self.localizer()))
            .unwrap_or_default();
        (tree, rows)
    }
}
