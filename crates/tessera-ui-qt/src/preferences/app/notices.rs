// SPDX-License-Identifier: GPL-3.0-or-later
//! What the page shows beside its rows: the page notice and head, the order hint, the failure bands and their buttons, and the question JSON.

use super::*;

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
    pub fn order_hint_json(&self) -> Option<serde_json::Value> {
        let hint = self.controller.borrow().order_hint();
        let tail = tessera_ui::toolkit::event::reorder::order_keycap_tail(&hint)?;
        Some(
            tail.iter()
                .map(|segment| match segment {
                    Segment::Text(text) => serde_json::json!({ "key": false, "text": text }),
                    Segment::Key(text) => serde_json::json!({ "key": true, "text": text }),
                })
                .collect(),
        )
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

    /// The heading and the line under it that head the page shown, and its name in the window title.
    pub fn page_head(&self) -> (String, String, String) {
        let shown = self.controller.borrow().shown();
        let words = self.localizer.borrow();
        (
            section_header_title(shown, &words),
            page_description_id(shown, &self.model()).text(&words),
            shown.title(&words),
        )
    }

    /// What the notices of the window say now, as the controller holds them: the failure bands
    /// with their buttons and the look that waits for the next start.
    pub fn feedback(&self) -> Feedback {
        let controller = self.controller.borrow();
        let notices = controller.notices();
        let words = self.localizer.borrow().clone();
        let tree = controller.finished_page();
        let renderer = self.renderer.borrow();
        let factory = renderer.factory();
        let said = |node: &TreeNode| node.text.as_ref().map(|text| text.resolve(&words));
        let band = |band: &TreeNode, before_description| {
            let lines: Vec<_> = band
                .children
                .iter()
                .filter(|part| part.kind == NodeKind::Group)
                .flat_map(|group| &group.children)
                .filter_map(|line| {
                    Some((
                        line.id.to_string(),
                        said(line)?,
                        line.heading.is_some(),
                        line.look == tessera_ui::toolkit::component::Look::Command,
                        tessera_ui::toolkit::layout::child_form(&line.layout, false)
                            .weight
                            .css(),
                    ))
                })
                .collect();
            Band {
                text: lines
                    .iter()
                    .map(|(_, text, ..)| text.as_str())
                    .collect::<Vec<_>>()
                    .join("\n"),
                lines,
                before_description,
                symbol_art: factory.record(&band.id).and_then(|peer| peer.symbol_art),
                buttons: band
                    .children
                    .iter()
                    .filter(|part| part.kind == NodeKind::Button)
                    .map(|button| BandButton {
                        node: button.id.clone(),
                        prominent: button.prominent,
                        label: said(button).unwrap_or_default(),
                        enabled: button.enabled,
                    })
                    .collect(),
            }
        };
        let shown = notices.bands_under(&content());
        let keys: Vec<_> = shown.iter().map(|band| band.id.key("banner")).collect();
        let mut bands = Vec::new();
        if let Some(tree) = &tree {
            use tessera_ui::preferences::pages::shell::{page_head_id, page_head_line};

            for page in tree.nodes() {
                let id = page_head_id(&page.id);
                let Some(head) = page.children.iter().find(|child| child.id == id) else {
                    continue;
                };
                let line = page_head_line(&page.id);
                let description = head.children.iter().position(|child| child.id == line);
                for (index, node) in head.children.iter().enumerate() {
                    if node.kind == NodeKind::Banner && keys.contains(&node.id.key("banner")) {
                        bands.push(band(node, description.is_some_and(|at| index < at)));
                    }
                }
                break;
            }
        }
        Feedback {
            bands,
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
        let tree = self.controller.borrow().finished_page();
        let rows = tree
            .as_ref()
            .map(|tree| crate::preferences::widgets::rows_of_tree(tree, &self.localizer()))
            .unwrap_or_default();
        (tree, rows)
    }
}
