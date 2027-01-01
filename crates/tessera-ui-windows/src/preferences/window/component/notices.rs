// SPDX-License-Identifier: GPL-3.0-or-later
//! Refusals and toasts arrive already live. Give their words to peers mounted on opening.

use super::*;
use tessera_ui::preferences::window_controller::PageToastId;
use tessera_ui::toolkit::component::Live;
use windows_reactor::AutomationLiveSetting;

#[derive(PartialEq)]
struct Line {
    id: NodeId,
    toast: Option<PageToastId>,
    words: String,
    live: Live,
}

#[derive(Default)]
pub(super) struct Speech {
    pub(super) edited: Option<NodeId>,
    visible: Vec<Line>,
    host_seq: u64,
    voice: Option<NodeId>,
    urgent: Region,
    polite: Region,
}

#[derive(Default)]
struct Region {
    words: Vec<String>,
    sequence: u64,
}

impl Region {
    fn view(&mut self, live: Live, visible: &[Line], fresh: &[&Line]) -> KeyedView {
        let (key, setting) = match live {
            Live::Assertive => ("notice-alert", AutomationLiveSetting::Assertive),
            Live::Polite => ("notice-status", AutomationLiveSetting::Polite),
        };
        let words: Vec<_> = fresh
            .iter()
            .filter(|line| line.live == live)
            .map(|line| line.words.clone())
            .collect();
        if !words.is_empty() {
            self.words = words;
            self.sequence = self.sequence.wrapping_add(1);
        } else if !visible
            .iter()
            .any(|line| line.live == live && self.words.contains(&line.words))
        {
            self.words.clear();
        }
        alerts::spoken_region(
            key,
            setting,
            &self.words.join("\n"),
            (!self.words.is_empty()).then(|| self.sequence.to_string()),
        )
    }
}

impl Speech {
    pub(super) fn regions(
        &mut self,
        app: &WinUiApp,
        page: Option<&mut TreeNode>,
        toasts: &mut [TreeNode],
        voice: Option<&TreeNode>,
        localizer: &Localizer,
    ) -> [KeyedView; 2] {
        let mut visible = Vec::new();
        let mut fresh = Vec::new();
        // The host already requests a notification for some page toasts.
        let host = app.host();
        let announced = host
            .announced()
            .filter(|_| host.announce_seq() != self.host_seq)
            .map(|text| crate::peers::tree::text_on_windows(text, localizer));
        self.host_seq = host.announce_seq();
        // A successful retry already has a spoken answer, even when the undo toast
        // describes the saved value in different words.
        let retry = voice.is_some_and(|node| {
            self.voice.as_ref() != Some(&node.id)
                && node.accessible_name.as_ref().is_some_and(|text| {
                    text.id == tessera_i18n::ids::UI_FEEDBACK_RETRY_SAVED.as_str()
                })
        });
        self.voice = voice.map(|node| node.id.clone());
        let edited = self.edited.take();
        let mut collect = |node: &mut TreeNode, repeated: bool| {
            let Some(text) = &node.text else { return };
            let Some(live) = node.live.take() else {
                return;
            };
            let page_toast = node.kind == NodeKind::Toast && node.id.key("page").is_some();
            let line = Line {
                id: node.id.clone(),
                toast: if page_toast {
                    app.controller.borrow().page_toast_id()
                } else {
                    None
                },
                words: crate::peers::tree::text_on_windows(text, localizer),
                live,
            };
            let already_spoken = announced.as_ref() == Some(&line.words)
                || (retry && node.kind == NodeKind::Toast && !page_toast);
            if !already_spoken && (repeated || !self.visible.contains(&line)) {
                fresh.push(visible.len());
            }
            visible.push(line);
        };
        if let Some(page) = page {
            refusals(page, edited.as_ref(), &mut collect);
        }
        for toast in toasts {
            collect(toast, false);
        }
        self.visible = visible;
        let fresh: Vec<_> = fresh
            .into_iter()
            .map(|index| &self.visible[index])
            .collect();
        [
            self.urgent.view(Live::Assertive, &self.visible, &fresh),
            self.polite.view(Live::Polite, &self.visible, &fresh),
        ]
    }
}

impl PreferencesWindow {
    /// The live regions of the window, and the toasts that it draws.
    pub(super) fn live_regions(
        &self,
        mut page: Option<&mut TreeNode>,
        shell: &Tree,
        localizer: &Localizer,
    ) -> (Vec<KeyedView>, Vec<TreeNode>) {
        let floating = page.as_deref_mut().map(take_toasts).unwrap_or_default();
        let voice = self.app.notices().voice();
        let mut toasts: Vec<_> = self
            .app
            .notices()
            .toast()
            .into_iter()
            .chain(floating)
            .collect();
        let speech = self.speech.borrow_mut().regions(
            &self.app,
            page.as_deref_mut(),
            &mut toasts,
            voice.as_ref(),
            localizer,
        );
        let mut regions = alerts::regions(page, voice, localizer);
        regions.extend(speech);
        regions.push(alerts::search_status(shell, localizer));
        (regions, toasts)
    }
}

fn refusals(
    node: &mut TreeNode,
    edited: Option<&NodeId>,
    collect: &mut impl FnMut(&mut TreeNode, bool),
) {
    for child in &mut node.children {
        if matches!(
            (child.kind, child.id.name()),
            (NodeKind::Feedback, Some("error")) | (NodeKind::Note, Some("refusal" | "reason"))
        ) {
            collect(child, edited.is_some_and(|id| id.is_under(&node.id)));
        } else {
            refusals(child, edited, collect);
        }
    }
}
