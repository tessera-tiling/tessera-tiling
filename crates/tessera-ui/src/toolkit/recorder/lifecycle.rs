// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_i18n::Localizer;

use super::{CaptureTransition, RawKeyStroke, ShortcutCaptureMachine};
use crate::SectionId;
use crate::preferences::chord::{ChordKey, accelerator_of, parse_accelerator};
use crate::preferences::edit::Edit;
use crate::preferences::pages::{dialogs, shortcuts};
use crate::preferences::window_controller::WindowInput;
use crate::toolkit::component::{Level, NodeKind, TextArg, TextRef, TreeNode};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{LayoutSpec, SizeRule};
use crate::toolkit::names::Measure;
use crate::tray::app_menu::{AppMenuEntry, AppMenuModel};

/// What the window receives from a capture key event.
#[derive(Debug, PartialEq)]
pub enum CaptureReport {
    Edit(Edit),
    Escape,
}

impl CaptureTransition {
    /// Let Tab, unhandled keys and modifier-only preview continue to native focus.
    pub const fn keeps_press(&self) -> bool {
        !matches!(self, Self::Left | Self::Ignored | Self::PreviewModifiers(_))
    }

    pub fn report(self, stroke: impl FnOnce() -> Option<RawKeyStroke>) -> Option<CaptureReport> {
        let edit = match self {
            Self::Cancelled => return Some(CaptureReport::Escape),
            Self::Committed(text) => Some(Edit::Text(text)),
            Self::Cleared => Some(Edit::Text(String::new())),
            Self::Left => Some(Edit::Toggle(false)),
            Self::RejectedNeedsModifier => stroke()
                .and_then(|stroke| accelerator_of(stroke.mods, stroke.key))
                .map(Edit::Text),
            Self::PreviewModifiers(_) | Self::Ignored => None,
        };
        edit.map(CaptureReport::Edit)
    }
}

impl CaptureReport {
    pub fn into_input(self, id: NodeId, active: Option<&NodeId>) -> Option<WindowInput> {
        match self {
            Self::Edit(edit) => Some(WindowInput::Edit(id, edit)),
            // A late Escape after the capture ended would close the whole window.
            Self::Escape => (active == Some(&id)).then_some(WindowInput::Escape),
        }
    }
}

impl ShortcutCaptureMachine {
    pub const fn idle_caption<'a, T>(
        action: bool,
        text: Option<&'a T>,
        off: Option<&'a T>,
    ) -> Option<&'a T> {
        if action { text } else { off }
    }

    pub const fn shows_keys(recording: bool, action: bool, has_keys: bool) -> bool {
        !recording && !action && has_keys
    }

    pub const fn shows_conflict(recording: bool, conflict: bool) -> bool {
        !recording && conflict
    }

    pub const fn shows_change(recording: bool) -> bool {
        !recording
    }

    pub fn change_enabled(recorder_enabled: bool, change_enabled: Option<bool>) -> bool {
        change_enabled.unwrap_or(recorder_enabled)
    }

    pub fn change_caption(localizer: &Localizer) -> String {
        localizer.text(tessera_i18n::ids::UI_SHORTCUT_CHANGE)
    }

    /// Shortcuts rows begin from Change, unlike shortcut rows of contributed pages.
    pub fn recorder_press(id: &NodeId) -> Option<Edit> {
        (id.key("row").is_some() && id.key("page") != Some(SectionId::Shortcuts.id()))
            .then_some(Edit::Toggle(true))
    }

    pub fn app_menu_chord(accelerator: &str) -> bool {
        let Some((mods, chord)) = parse_accelerator(accelerator) else {
            return false;
        };
        mods.super_key
            && !mods.control
            && AppMenuModel::MENU
                .iter()
                .flat_map(|menu| menu.entries)
                .any(|entry| {
                    let AppMenuEntry::Item(spec) = entry else {
                        return false;
                    };
                    let key = spec.key;
                    let named = if key == "," { "comma" } else { key };
                    !key.is_empty()
                        && (spec.shift, spec.option) == (mods.shift, mods.alt)
                        && ChordKey::from_name(named) == Some(chord)
                })
    }

    pub fn cancel_before_edit(
        input: &WindowInput,
        active: impl FnOnce() -> Option<NodeId>,
    ) -> Option<WindowInput> {
        let WindowInput::Edit(target, edit) = input else {
            return None;
        };
        if *edit == Edit::Toggle(false) {
            return None;
        }
        let id = active().filter(|id| id != target)?;
        Some(WindowInput::Edit(id, Edit::Toggle(false)))
    }
}

/// The AppKit sheet stands in for the exact active page recorder.
pub struct RecordingSheet;

impl RecordingSheet {
    fn id() -> NodeId {
        dialogs::question_id(&dialogs::window_id(), "shortcuts-change")
    }

    pub fn target(node: &TreeNode) -> Option<(NodeId, TextRef)> {
        if node.kind == NodeKind::ShortcutRecorder && node.recording {
            return Some((
                node.id.clone(),
                node.subject.clone().or_else(|| node.text.clone())?,
            ));
        }
        node.children.iter().find_map(Self::target)
    }

    pub fn stand_in(active: Option<&NodeId>, node: &NodeId) -> NodeId {
        let id = Self::id();
        if (*node == id.child("recorder") || *node == id.child(dialogs::CANCEL_KEY))
            && let Some(target) = active
        {
            return target.clone();
        }
        node.clone()
    }

    pub fn control(active: Option<&NodeId>, node: &NodeId, input: Edit) -> WindowInput {
        let target = Self::stand_in(active, node);
        if input == Edit::Press && *node != target {
            Self::cancel(&target)
        } else {
            WindowInput::Edit(target, input)
        }
    }

    pub fn cancel(target: &NodeId) -> WindowInput {
        let page = shortcuts::page_id(&dialogs::window_id().child("content"));
        if target.is_under(&page)
            && let Some(command) = target.key("row")
        {
            return WindowInput::Edit(
                shortcuts::row_id(&page, command)
                    .child("controls")
                    .child("cancel"),
                Edit::Press,
            );
        }
        WindowInput::Edit(target.clone(), Edit::Toggle(false))
    }

    pub fn question(name: TextRef) -> (TreeNode, NodeId) {
        let id = Self::id();
        let recorder = id.child("recorder");
        let cancel = id.child(dialogs::CANCEL_KEY);
        let question = TreeNode::new(id, NodeKind::Question)
            .with_text(name.clone())
            .with_level(Level::Info)
            .with_layout(LayoutSpec {
                title_gap: LayoutSpec::of(NodeKind::Question).title_gap,
                pad: LayoutSpec::of(NodeKind::Question).pad,
                buttons: LayoutSpec::of(NodeKind::Question).buttons,
                size: SizeRule::Metric(Measure::FormDialogWidth),
                ..LayoutSpec::of(NodeKind::Dialog)
            })
            .with_child(
                TreeNode::new(recorder.clone(), NodeKind::ShortcutRecorder)
                    .with_text(TextRef::new(
                        tessera_i18n::ids::UI_SHORTCUTS_RECORDING_PROMPT,
                    ))
                    .with_accessible_name(
                        TextRef::new(tessera_i18n::ids::UI_SHORTCUT_CHANGE_FOR)
                            .arg("action", TextArg::Text(name.clone())),
                    )
                    .with_subject(name.clone())
                    .with_recording(true),
            )
            .with_child(
                TreeNode::new(cancel, NodeKind::Button)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_SHORTCUT_CANCEL))
                    .with_accessible_name(
                        TextRef::new(tessera_i18n::ids::UI_SHORTCUT_CANCEL_FOR)
                            .arg("action", TextArg::Text(name)),
                    ),
            );
        (question, recorder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_menu_combination_is_reserved() {
        // A global hotkey would take these keys from the menu of every app.
        for chord in [
            "<Super>q",
            "<Super>w",
            "<Super>h",
            "<Super>m",
            "<Super>comma",
        ] {
            assert!(ShortcutCaptureMachine::app_menu_chord(chord), "{chord}");
        }
        assert!(!ShortcutCaptureMachine::app_menu_chord("<Control><Super>q"));
        assert!(!ShortcutCaptureMachine::app_menu_chord("<Super>j"));
        assert!(!ShortcutCaptureMachine::app_menu_chord(""));
    }

    #[test]
    fn every_key_of_the_main_menu_is_reserved() {
        let keys = AppMenuModel::MENU
            .iter()
            .flat_map(|submenu| submenu.entries)
            .filter_map(|entry| match entry {
                AppMenuEntry::Item(spec) if !spec.key.is_empty() => Some(spec),
                _ => None,
            });
        for spec in keys {
            let key = if spec.key == "," { "comma" } else { spec.key };
            let chord = format!(
                "{}{}<Super>{key}",
                if spec.option { "<Alt>" } else { "" },
                if spec.shift { "<Shift>" } else { "" }
            );
            assert!(ShortcutCaptureMachine::app_menu_chord(&chord), "{chord}");
        }
    }
}
