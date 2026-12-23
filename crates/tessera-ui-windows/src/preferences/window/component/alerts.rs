// SPDX-License-Identifier: GPL-3.0-or-later
//! The regions that draw nothing and speak for the window: a failed save and the answer of a
//! retry.

use super::*;

/// The reactor skips regions that first become live in the current batch.
/// Keep a single peer mounted across page rebuilds. `said` is a new node for each
/// thing said, so its keyed text tells a repeat of the same words.
fn spoken_region(
    key: &'static str,
    live: windows_reactor::AutomationLiveSetting,
    words: &str,
    said: Option<TreeNode>,
) -> KeyedView {
    let text = said.map(|node| KeyedView::new(node.id.to_string(), TextBlock::new().text(words)));
    KeyedView::new(
        key,
        ScrollViewer::new()
            .width(0.0)
            .height(0.0)
            .automation_name(words)
            .automation_live_setting(live)
            .content(StackPanel::new().keyed_children(text)),
    )
}

/// The words of the save failure band. Only a new refusal replaces the keyed text
/// when the visible band's words stay the same.
pub(super) fn save_alert(
    page: Option<&mut TreeNode>,
    voice: &mut Option<TreeNode>,
    localizer: &Localizer,
) -> KeyedView {
    use tessera_ui::toolkit::component::Live;
    use windows_reactor::AutomationLiveSetting;

    fn find(node: &mut TreeNode) -> Option<&mut TreeNode> {
        if node.kind == NodeKind::Banner && node.id.key("banner") == Some("save-failed") {
            return Some(node);
        }
        node.children.iter_mut().find_map(find)
    }

    let words = page
        .and_then(find)
        .and_then(|band| {
            band.live = None;
            band.accessible_name
                .as_ref()
                .map(|name| name.resolve(localizer))
        })
        .unwrap_or_default();
    let repeat = voice.take_if(|node| node.live == Some(Live::Assertive));
    spoken_region(
        "save-alert",
        AutomationLiveSetting::Assertive,
        &words,
        repeat,
    )
}

/// What a retry answered.
pub(super) fn retry_answer(voice: Option<TreeNode>, localizer: &Localizer) -> KeyedView {
    let words = voice
        .as_ref()
        .and_then(|node| node.accessible_name.as_ref())
        .map(|name| name.resolve(localizer))
        .unwrap_or_default();
    spoken_region(
        "retry-answer",
        windows_reactor::AutomationLiveSetting::Polite,
        &words,
        voice,
    )
}
