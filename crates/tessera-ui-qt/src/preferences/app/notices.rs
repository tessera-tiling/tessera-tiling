// SPDX-License-Identifier: GPL-3.0-or-later
//! What the page shows beside its rows: the page notice and head, the order hint, the failure bands and their buttons, and the question JSON.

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

    /// What the notices of the window say now, as the controller holds them: the failure bands
    /// with their buttons and the look that waits for the next start.
    pub fn feedback(&self) -> Feedback {
        let controller = self.controller.borrow();
        let notices = controller.notices();
        let words = self.localizer.borrow().clone();
        let said = |node: &TreeNode| node.text.as_ref().map(|text| text.resolve(&words));
        let band = |band: TreeNode| {
            let (code, lines): (Vec<&TreeNode>, Vec<&TreeNode>) = band
                .children
                .iter()
                .filter(|part| part.kind == NodeKind::Group)
                .flat_map(|group| &group.children)
                .partition(|line| line.look == tessera_ui::toolkit::component::Look::Command);
            let lines: Vec<String> = lines.into_iter().filter_map(said).collect();
            Band {
                text: lines.join("\n"),
                code: code.into_iter().find_map(said).unwrap_or_default(),
                buttons: band
                    .children
                    .iter()
                    .filter(|part| part.kind == NodeKind::Button)
                    .map(|button| BandButton {
                        node: button.id.clone(),
                        label: said(button).unwrap_or_default(),
                        enabled: button.enabled,
                    })
                    .collect(),
            }
        };
        Feedback {
            bands: notices
                .bands_under(&content())
                .into_iter()
                .map(band)
                .collect(),
            restart_pending: notices.restart_pending(),
        }
    }

    /// The reader pressed the button `button` of the failure band `band`, by their places.
    pub fn press_band(&self, band: usize, button: usize) {
        let feedback = self.feedback();
        let pressed = feedback
            .bands
            .get(band)
            .and_then(|band| band.buttons.get(button));
        if let Some(button) = pressed.filter(|button| button.enabled) {
            self.post(WindowInput::Edit(button.node.clone(), Edit::Press));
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
