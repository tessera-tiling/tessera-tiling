// SPDX-License-Identifier: GPL-3.0-or-later
//! The regions that draw nothing and speak for the window: its failure bands, the answer of a
//! retry and the status of the search.

use super::*;

/// The reactor skips regions that first become live in the current batch.
/// Keep a single peer mounted across page rebuilds. `said` is a new key for each
/// thing said, so its keyed text tells a repeat of the same words.
pub(super) fn spoken_region(
    key: &'static str,
    live: windows_reactor::AutomationLiveSetting,
    words: &str,
    said: Option<String>,
) -> KeyedView {
    let text = said.map(|id| KeyedView::new(id, TextBlock::new().text(words)));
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

/// One region for each failure band and one for the answer of a retry.
pub(super) fn regions(
    mut page: Option<&mut TreeNode>,
    mut voice: Option<TreeNode>,
    localizer: &Localizer,
) -> Vec<KeyedView> {
    let mut regions: Vec<_> = ["stopped", "configuration", "save-failed"]
        .into_iter()
        .map(|key| band_alert(key, page.as_deref_mut(), &mut voice, localizer))
        .collect();
    regions.push(retry_answer(voice, localizer));
    regions
}

/// The words of the failure band `key`, in a region of its own: another band does not tell
/// them again. Only a new refusal replaces the keyed text when the visible band's words
/// stay the same.
fn band_alert(
    key: &'static str,
    page: Option<&mut TreeNode>,
    voice: &mut Option<TreeNode>,
    localizer: &Localizer,
) -> KeyedView {
    use tessera_ui::toolkit::component::Live;
    use windows_reactor::AutomationLiveSetting;

    fn find<'a>(node: &'a mut TreeNode, key: &str) -> Option<&'a mut TreeNode> {
        if node.kind == NodeKind::Banner && node.id.key("banner") == Some(key) {
            return Some(node);
        }
        node.children.iter_mut().find_map(|child| find(child, key))
    }

    let words = page
        .and_then(|page| find(page, key))
        .and_then(|band| {
            band.live = None;
            band.accessible_name
                .as_ref()
                .map(|name| name.resolve(localizer))
        })
        .unwrap_or_default();
    let repeat = voice.take_if(|node| key == "save-failed" && node.live == Some(Live::Assertive));
    spoken_region(
        key,
        AutomationLiveSetting::Assertive,
        &words,
        repeat.map(|node| node.id.to_string()),
    )
}

/// What the core says of the search in the shell tree `shell`: how many results it has, or that
/// it has none.
pub(super) fn search_status(shell: &Tree, localizer: &Localizer) -> KeyedView {
    let words = shell
        .get(&search_node().child("popup"))
        .and_then(|popup| popup.children.iter().find(|node| node.live.is_some()))
        .and_then(|node| node.accessible_name.as_ref().or(node.text.as_ref()))
        .map(|text| text.resolve(localizer))
        .unwrap_or_default();
    spoken_region(
        "search-status",
        windows_reactor::AutomationLiveSetting::Polite,
        &words,
        None,
    )
}

/// What a retry answered.
fn retry_answer(voice: Option<TreeNode>, localizer: &Localizer) -> KeyedView {
    let words = voice
        .as_ref()
        .and_then(|node| node.accessible_name.as_ref())
        .map(|name| name.resolve(localizer))
        .unwrap_or_default();
    spoken_region(
        "retry-answer",
        windows_reactor::AutomationLiveSetting::Polite,
        &words,
        voice.map(|node| node.id.to_string()),
    )
}
