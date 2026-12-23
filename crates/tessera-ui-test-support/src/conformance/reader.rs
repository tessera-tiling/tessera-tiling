// SPDX-License-Identifier: GPL-3.0-or-later
//! Reader observations, independent of geometry and of the provider's widget cache.
use super::disabled_reason::controls;
use super::sweep::{SessionState, swept_session, window_tree};
use crate::Platform;
use crate::preferences::navigation::SECTIONS;
use crate::preferences::pages::notices::{state::NoticesState, with_band};
use crate::preferences::{ChangeFailure, PreferencesChange, SessionTerms};
use crate::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use crate::toolkit::factory::described_text;
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::profile::Profile;
use tessera_i18n::Localizer;

/// States read from the accessibility API. Absence differs from false.
#[derive(Debug, Default, PartialEq)]
pub struct ReaderState {
    pub checked: Option<bool>,
    pub expanded: Option<bool>,
    pub selected: Option<bool>,
}

/// A single control as exposed to a reader.
#[derive(Debug, PartialEq)]
pub struct ReaderControl<R> {
    pub role: R,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub state: ReaderState,
}

fn state(node: &TreeNode) -> ReaderState {
    let mut result = ReaderState::default();
    if let NodeState::Checked(on) = &node.state {
        match node.kind {
            NodeKind::Fold => result.expanded = Some(*on),
            NodeKind::Chip | NodeKind::NavItem => result.selected = Some(*on),
            _ => result.checked = Some(*on),
        }
    }
    result
}

/// Present each tree in order, returning the provider's observation by stable id.
/// The role map translates core vocabulary to the toolkit's native role constants.
pub fn assert_reader_conforms<P: Profile, R: std::fmt::Debug + PartialEq, Read>(
    platform: Platform,
    role: impl Fn(&TreeNode) -> R,
    mut show: impl FnMut(&Tree) -> Read,
) where
    Read: Fn(&NodeId) -> Option<ReaderControl<R>>,
{
    let words = Localizer::with_locale("en");
    let mut check = |tree: &Tree, case: &str| {
        let read = show(tree);
        for node in tree.realized_nodes(false) {
            use NodeKind::*;
            if !matches!(
                node.kind,
                NavItem
                    | Search
                    | Switch
                    | Fold
                    | Radio
                    | Choice
                    | Entry
                    | TextField
                    | Number
                    | Color
                    | Button
                    | FieldButton
                    | MenuButton
                    | Link
                    | Chip
                    | ShortcutRecorder
            ) {
                continue;
            }
            let expected = ReaderControl {
                role: role(node),
                name: node
                    .accessible_name
                    .as_ref()
                    .or(node.text.as_ref())
                    .map(|text| text.resolve(&words))
                    .unwrap_or_default(),
                description: described_text(tree, node, &words).unwrap_or_default(),
                enabled: node.enabled,
                state: state(node),
            };
            crate::assert_eq!(read(&node.id), Some(expected), "{case} {}", node.id);
        }
    };
    for section in SECTIONS.iter().map(|section| section.id) {
        for &variant in SessionState::of(section) {
            let tree = window_tree::<P>(section, variant, swept_session(variant, platform));
            check(&tree, &format!("{section:?} {variant:?}"));
        }
        let page = |off| {
            window_tree::<P>(
                section,
                SessionState::Fresh,
                (controls(platform, off), Vec::new()),
            )
        };
        check(&page(true), &format!("{section:?} disabled"));
        let on = page(false);
        check(&on, &format!("{section:?} enabled"));
        for failure in [
            ChangeFailure::Rejected("Value refused".into()),
            ChangeFailure::NotSaved {
                message: "Write failed".into(),
                detail: "private diagnostic".into(),
            },
        ] {
            let window = NodeId::root(Surface::Preferences).child("window");
            let mut notices =
                NoticesState::new(window.clone(), window.child("content"), true, false);
            notices.record(
                &PreferencesChange::SetWindowMargins(false),
                &Err(failure.clone()),
                SessionTerms::default(),
            );
            check(
                &with_band(&on, &notices),
                &format!("{section:?} {failure:?}"),
            );
            check(&on, &format!("{section:?} restored"));
        }
    }
}

/// Check both positions of the disclosure and the selected shortcut filter.
/// A native toggle button reports selection as pressed.
pub fn assert_shortcut_states<P: Profile>(
    platform: Platform,
    mut show: impl FnMut(&Tree) -> std::collections::HashMap<NodeId, bool>,
) {
    use crate::preferences::navigation::SectionId;
    let mut expanded = Vec::new();
    let mut chips = 0;
    for variant in [
        SessionState::Fresh,
        SessionState::ShortcutsBasesOpen,
        SessionState::Fresh,
    ] {
        let tree = window_tree::<P>(
            SectionId::Shortcuts,
            variant,
            swept_session(variant, platform),
        );
        let shown = show(&tree);
        for node in tree.realized_nodes(false) {
            let expected = state(node);
            let on = match node.kind {
                NodeKind::Fold => {
                    let open = expected.expanded.expect("fold declares expansion");
                    expanded.push(open);
                    open
                }
                NodeKind::Chip if expected.selected.is_some() => {
                    chips += 1;
                    expected.selected.expect("filter declares selection")
                }
                _ => continue,
            };
            crate::assert_eq!(shown.get(&node.id), Some(&on), "{variant:?} {}", node.id);
        }
    }
    assert!(expanded.contains(&true) && expanded.contains(&false));
    assert!(chips > 0, "the shortcut filters were checked");
}
