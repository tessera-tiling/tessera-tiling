// SPDX-License-Identifier: GPL-3.0-or-later
//! The modal confirmation dialog the window shows for a core question.

use super::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::dialogs::{behavior, default_button};
use tessera_ui::toolkit::component::{NodeKind, TreeNode};
use tessera_ui::toolkit::id::NodeId;
use windows_reactor::{
    ContentDialog, ContentDialogButton, ContentDialogResult, TextBlock, ViewContext,
};

/// A native `ContentDialog` question extracted from a core `NodeKind::Question` node.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ConfirmDialog {
    pub(crate) heading: String,
    pub(crate) body: String,
    pub(crate) confirm: (NodeId, String),
    pub(crate) cancel: (NodeId, String),
}

impl ConfirmDialog {
    /// Reads the words and buttons of `question`; `None` for a node that is no question.
    pub(crate) fn of(question: &TreeNode, localizer: &Localizer) -> Option<Self> {
        if question.kind != NodeKind::Question {
            return None;
        }
        let escape = behavior(question)?.escape?;
        // The core's default button is the one Enter must never make a destructive answer; the
        // dialog defaults to it, so Enter answers cancel, never confirm.
        default_button(question)?;
        let text = |node: &TreeNode| {
            node.text
                .as_ref()
                .map(|text| text.resolve(localizer))
                .unwrap_or_default()
        };
        let mut body = String::new();
        let mut confirm = None;
        let mut cancel = None;
        for child in &question.children {
            match child.kind {
                NodeKind::Note => body = text(child),
                NodeKind::Button if child.id == escape => {
                    cancel = Some((child.id.clone(), text(child)));
                }
                NodeKind::Button => confirm = Some((child.id.clone(), text(child))),
                _ => {}
            }
        }
        Some(Self {
            heading: text(question),
            body,
            confirm: confirm?,
            cancel: cancel?,
        })
    }

    /// A dismissed dialog answers with the cancel button.
    pub(crate) fn node_of(&self, result: ContentDialogResult) -> NodeId {
        if result == ContentDialogResult::Primary {
            self.confirm.0.clone()
        } else {
            self.cancel.0.clone()
        }
    }

    /// The modal `ContentDialog`; the close button is the default, so Enter answers cancel
    /// (what the core names the default of a question), never confirm.
    pub(crate) fn dialog(
        &self,
        context: &ViewContext<PreferencesWindow>,
        generation: u64,
    ) -> ContentDialog {
        ContentDialog::new()
            .title(self.heading.clone())
            .content(
                windows_reactor::ScrollViewer::new().content(
                    TextBlock::new()
                        .text(self.body.clone())
                        .text_wrapping(windows_reactor::TextWrapping::Wrap),
                ),
            )
            .primary_button_text(self.confirm.1.clone())
            .close_button_text(self.cancel.1.clone())
            .default_button(ContentDialogButton::Close)
            .is_open(true)
            .on_closed(context.callback(move |result| Message::QuestionClosed(generation, result)))
    }
}

#[cfg(test)]
mod reset_layouts_tests {
    use super::*;
    use tessera_ui::preferences::pages::dialogs::{reset_layouts, window_id};
    use tessera_ui::toolkit::component::TextRef;

    fn english() -> Localizer {
        Localizer::with_locale("en")
    }

    #[test]
    fn reset_layouts_question_gives_its_words_and_buttons() {
        let en = english();
        let node = reset_layouts(&window_id());
        let question = ConfirmDialog::of(&node, &en).expect("a question");
        let text = |id: tessera_i18n::Message| TextRef::new(id).resolve(&en);
        assert_eq!(
            question.heading,
            text(tessera_i18n::ids::UI_RESET_LAYOUTS_CONFIRM_TITLE)
        );
        assert_eq!(
            question.body,
            text(tessera_i18n::ids::UI_RESET_LAYOUTS_CONFIRM_BODY)
        );
        assert_eq!(
            question.confirm.1,
            text(tessera_i18n::ids::UI_RESET_LAYOUTS_CONFIRM)
        );
        assert_eq!(
            question.cancel.1,
            text(tessera_i18n::ids::UI_RESET_LAYOUTS_CANCEL)
        );
    }

    #[test]
    fn reset_layouts_answers_reach_the_core_nodes() {
        let node = reset_layouts(&window_id());
        let question = ConfirmDialog::of(&node, &english()).expect("a question");
        assert_eq!(
            question.node_of(ContentDialogResult::Primary),
            node.id.child("confirm")
        );
        for dismissed in [ContentDialogResult::None, ContentDialogResult::Secondary] {
            assert_eq!(question.node_of(dismissed), node.id.child("cancel"));
        }
    }

    #[test]
    fn reset_layouts_no_question_gives_no_content() {
        let node = TreeNode::new(window_id(), NodeKind::Window);
        assert_eq!(ConfirmDialog::of(&node, &english()), None);
    }
}
