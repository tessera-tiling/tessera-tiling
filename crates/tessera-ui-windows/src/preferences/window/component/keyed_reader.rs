// SPDX-License-Identifier: GPL-3.0-or-later
//! The live window under real keys, read as a screen reader does. The trees come from the
//! controller of the window; every value, focus and sentence comes from UI Automation.

use super::*;

use common::keys::{focused, press, press_with, type_text};
use common::spoken::Spoken;
use common::uia::{
    bring_to_foreground, named_condition, named_toggle, number_element, process_window,
    stepper_part, wait_until, with_uia,
};
use tessera_core::rules::{RuleDestination, StableMonitor};
use tessera_ui::preferences::navigation::preferences_page_action;
use tessera_ui::preferences::pages::{rule_editor, rules};
use tessera_ui::preferences::{PreferencesChange, WorkspaceAssignmentRow};
use tessera_ui::toolkit::component::NodeState;
use tessera_ui::{ActionBus as _, PreferencesHost as _};
use tessera_ui_test_support::conformance::{
    KeyedReader, ReadValue, assert_changed_values_are_read, assert_moved_rule_is_heard,
    assert_rule_result_is_heard, model_value,
};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::{
    IUIAutomation, IUIAutomationElement, IUIAutomationRangeValuePattern,
    IUIAutomationSelectionPattern, IUIAutomationValuePattern, ToggleState_On,
    TreeScope_Descendants, UIA_AutomationIdPropertyId, UIA_ButtonControlTypeId, UIA_CONTROLTYPE_ID,
    UIA_ComboBoxControlTypeId, UIA_EditControlTypeId, UIA_ListItemControlTypeId,
    UIA_LiveSettingPropertyId, UIA_RangeValuePatternId, UIA_SelectionPatternId,
    UIA_SliderControlTypeId, UIA_SpinnerControlTypeId, UIA_ValuePatternId,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VK_A, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_MENU, VK_SPACE, VK_UP,
};
use windows::core::Interface as _;

#[path = "../../../../tests/common/mod.rs"]
#[allow(clippy::duplicate_mod)]
mod common;

const WAIT: Duration = Duration::from_secs(20);
/// The box of the colour picker of WinUI that takes the colour as text.
const HEX_BOX: &str = "HexTextBox";

struct LiveReader {
    adapter: crate::Win32RuntimeAdapter,
    window: Option<HWND>,
    words: Localizer,
    spoken: Spoken,
}

impl LiveReader {
    fn open() -> Self {
        let words = Localizer::with_locale("en");
        let mut model = PreferencesModel::new(&words);
        model.general.ui_style = tessera_settings::UiStyle::new(crate::platform::STYLE);
        model.general.accent_color = "#336699".to_owned();
        // Windows sends no window to a workspace, so the rules that work there name a monitor.
        tessera_ui_test_support::test_support::platform_session::apply_platform_session(
            &mut model,
            &words,
            tessera_ui::Platform::Windows,
        );
        model.rule_monitor_choices = [("left", "Left"), ("right", "Right")]
            .map(|(key, name)| StableMonitor::new(key, name).expect("a monitor"))
            .into();
        model.workspace_assignment_rows = ["Reader", "Writer"]
            .into_iter()
            .zip(model.rule_monitor_choices.iter().cloned())
            .map(|(app, monitor)| WorkspaceAssignmentRow {
                id: app.to_owned(),
                window_titles: Vec::new(),
                destination: RuleDestination::current_on(monitor),
                enabled: true,
            })
            .collect();
        let held = Rc::new(RefCell::new(model.clone()));
        let read = Rc::clone(&held);
        let adapter = crate::Win32RuntimeAdapter::new();
        adapter.configure_preferences(
            model,
            Rc::new(move || read.borrow().clone()),
            Rc::new(|| {
                OpenWindows::Listed(vec![
                    common::window(1, "Reader", 0),
                    common::window(2, "Other", 1),
                ])
            }),
            None,
            Rc::new(move |change| {
                let mut model = held.borrow_mut();
                if let PreferencesChange::MoveWorkspaceAssignment { index, to } = change {
                    let row = model.workspace_assignment_rows.remove(index);
                    model.workspace_assignment_rows.insert(to, row);
                } else {
                    tessera_ui::preferences::capture::keep(&mut model, &change);
                }
                Ok(())
            }),
        );
        Self {
            adapter,
            window: None,
            words,
            spoken: Spoken::listen(),
        }
    }

    fn window(&self) -> HWND {
        self.window.expect("a page is open")
    }

    /// What the controller of the window answers. The window can call this thread meanwhile, so
    /// the wait keeps answering.
    fn ask(message: impl FnOnce(Sender<Option<TreeNode>>) -> Message) -> Option<Tree> {
        let (reply, answer) = std::sync::mpsc::channel();
        let completion = bridge_for(false)
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .completion
            .clone()?;
        assert!(completion.complete(message(reply)), "the window is open");
        let root = wait_until(WAIT, || answer.try_recv().ok()).expect("the window answers")?;
        Some(Tree::new(root).expect("the tree of a controller is whole"))
    }

    fn name(&self, node: &TreeNode) -> String {
        node.accessible_name
            .as_ref()
            .or(node.text.as_ref())
            .map(|text| crate::peers::tree::text_on_windows(text, &self.words))
            .unwrap_or_default()
    }

    /// The native control of `node`, found as a screen reader names it.
    fn control(
        &self,
        automation: &IUIAutomation,
        root: &IUIAutomationElement,
        node: &TreeNode,
    ) -> windows::core::Result<IUIAutomationElement> {
        let name = self.name(node);
        if node.kind == NodeKind::Number {
            return stepper_part(automation, root, &name, None)
                .or_else(|_| number_element(automation, root, &name));
        }
        // SAFETY: plain reads of the live tree; the indexes stay below the length of its list.
        unsafe {
            let same = root.FindAll(TreeScope_Descendants, &named_condition(automation, &name)?)?;
            for index in 0..same.Length()? {
                let element = same.GetElement(index)?;
                if takes(node.kind, element.CurrentControlType()?) {
                    return Ok(element);
                }
            }
        }
        Err(windows::core::Error::empty())
    }

    /// Gives the control of `node` the keyboard.
    fn focus(&self, node: &TreeNode) {
        with_uia(self.window(), |automation, root| {
            // SAFETY: a focus call on a live element.
            unsafe { self.control(automation, root, node)?.SetFocus() }
        })
        .unwrap_or_else(|| panic!("{} takes no focus: {:?}", node.id, self.name(node)));
        wait_until(WAIT, || self.focused().filter(|id| *id == node.id)).unwrap_or_else(|| {
            panic!(
                "{} did not get the focus, it is on {:?}",
                node.id,
                focused(self.window())
            )
        });
    }

    /// Opens the picker of the colour `node`, lets `act` work in its text box and closes it.
    fn in_picker<T>(&self, node: &TreeNode, act: impl FnOnce(&Self) -> T) -> T {
        self.focus(node);
        press(self.window(), VK_SPACE);
        wait_until(WAIT, || {
            with_uia(self.window(), |automation, root| {
                // SAFETY: a focus call on a live element.
                unsafe { hex_box(automation, root)?.SetFocus() }
            })?;
            focused(self.window()).filter(|at| at.id == HEX_BOX)
        })
        .expect("the picker opens and its box takes the focus");
        let done = act(self);
        press(self.window(), VK_ESCAPE);
        done
    }

    /// Replaces the text of the field with the focus.
    fn write(&self, text: &str) {
        press_with(self.window(), &[VK_CONTROL], VK_A);
        type_text(self.window(), text);
    }

    /// The words of each region that a screen reader follows while it changes.
    fn statuses(&self) -> Vec<String> {
        with_uia(self.window(), |automation, root| {
            // SAFETY: plain reads of the live tree; the indexes stay below the length of each list.
            unsafe {
                let every = automation.CreateTrueCondition()?;
                let all = root.FindAll(TreeScope_Descendants, &every)?;
                let mut statuses = Vec::new();
                for index in 0..all.Length()? {
                    let region = all.GetElement(index)?;
                    let live = region.GetCurrentPropertyValue(UIA_LiveSettingPropertyId)?;
                    if i32::try_from(&live).unwrap_or_default() == 0 {
                        continue;
                    }
                    let mut words = vec![region.CurrentName()?.display().to_string()];
                    let inside = region.FindAll(TreeScope_Descendants, &every)?;
                    for index in 0..inside.Length()? {
                        words.push(
                            inside
                                .GetElement(index)?
                                .CurrentName()?
                                .display()
                                .to_string(),
                        );
                    }
                    statuses.push(words.join("\n"));
                }
                Ok(statuses)
            }
        })
        .unwrap_or_default()
    }

    fn read(&self, node: &TreeNode) -> Option<ReadValue> {
        if node.kind == NodeKind::Color {
            return self.in_picker(node, |reader| {
                let text = with_uia(reader.window(), |automation, root| {
                    value_of(&hex_box(automation, root)?)
                })?;
                // WinUI writes the digits in capitals.
                Some(ReadValue::Text(text.to_lowercase()))
            });
        }
        with_uia(self.window(), |automation, root| {
            if node.kind == NodeKind::Switch {
                // SAFETY: a plain read of a live pattern.
                let state = unsafe {
                    named_toggle(automation, root, &self.name(node))?.CurrentToggleState()?
                };
                return Ok(ReadValue::On(state == ToggleState_On));
            }
            let control = self.control(automation, root, node)?;
            match node.kind {
                NodeKind::Choice => chosen(&control)
                    .or_else(|_| value_of(&control))
                    .map(ReadValue::Text),
                NodeKind::Number => number(&control).map(ReadValue::Number),
                _ => value_of(&control).map(ReadValue::Text),
            }
        })
    }
}

impl KeyedReader for LiveReader {
    fn show(&mut self, section: SectionId) {
        self.adapter
            .activate_action(&preferences_page_action(section));
        let window = wait_until(WAIT, process_window).expect("the window appears");
        self.window = Some(window);
        assert!(bring_to_foreground(window), "the window is in front");
        wait_until(WAIT, || {
            Self::ask(Message::ReadPage)?
                .root()
                .id
                .key("page")
                .filter(|page| *page == section.id())
                .map(|_| ())
        })
        .unwrap_or_else(|| panic!("the page {} did not open", section.id()));
    }

    fn add_rule(&mut self) {
        let page = self.tree();
        let new = page
            .get(&rules::new_id(&page.root().id))
            .expect("the Rules page adds a rule");
        self.focus(new);
        press(self.window(), VK_SPACE);
        wait_until(WAIT, || Self::ask(Message::ReadDialog)).expect("the editor opens");
    }

    fn tree(&self) -> Tree {
        Self::ask(Message::ReadDialog)
            .or_else(|| Self::ask(Message::ReadPage))
            .expect("the window shows a page")
    }

    fn change(&mut self, node: &TreeNode, typed: &str) {
        let before = model_value(node, &self.words);
        if node.kind == NodeKind::Color {
            self.in_picker(node, |reader| reader.write(typed));
        } else {
            self.focus(node);
            match (node.kind, &node.state) {
                (NodeKind::Switch, _) => press(self.window(), VK_SPACE),
                (NodeKind::Choice, _) if node.selected == Some(node.options.len() - 1) => {
                    press(self.window(), VK_UP);
                }
                (NodeKind::Choice, _) => press(self.window(), VK_DOWN),
                (_, NodeState::Number(number)) if number.value == number.high => {
                    press(self.window(), VK_DOWN);
                }
                (_, NodeState::Number(_)) => press(self.window(), VK_UP),
                _ => self.write(typed),
            }
        }
        // The check that follows says which value did not come.
        let _ = wait_until(WAIT, || {
            let tree = self.tree();
            (model_value(tree.get(&node.id)?, &self.words) != before).then_some(())
        });
    }

    fn move_later(&mut self, node: &TreeNode) {
        self.focus(node);
        press_with(self.window(), &[VK_MENU], VK_DOWN);
    }

    fn value(&self, id: &NodeId) -> Option<ReadValue> {
        let tree = self.tree();
        let node = tree.get(id)?;
        let expected = model_value(node, &self.words);
        // The view follows the controller: the first value that agrees counts, or the last one.
        let mut last = None;
        wait_until(Duration::from_secs(5), || {
            last = self.read(node);
            (last == expected).then(|| last.clone())
        })
        .unwrap_or(last)
    }

    fn heard(&mut self) -> Vec<String> {
        let mut heard = self.spoken.texts();
        heard.extend(self.statuses());
        heard
    }

    fn focused(&self) -> Option<NodeId> {
        let at = focused(self.window())?;
        let tree = self.tree();
        tree.nodes()
            .find(|node| {
                let name = self.name(node);
                // The box inside a number box adds the range to the name.
                let named =
                    at.name == name || node.kind == NodeKind::Number && at.name.starts_with(&name);
                !name.is_empty() && named && takes(node.kind, at.kind)
            })
            .map(|node| node.id.clone())
    }
}

/// Whether the native control of a `kind` has the UI Automation type `native`.
fn takes(kind: NodeKind, native: UIA_CONTROLTYPE_ID) -> bool {
    match kind {
        NodeKind::Switch | NodeKind::Color | NodeKind::Button => native == UIA_ButtonControlTypeId,
        NodeKind::Choice => native == UIA_ComboBoxControlTypeId,
        NodeKind::Number => [
            UIA_EditControlTypeId,
            UIA_SliderControlTypeId,
            UIA_SpinnerControlTypeId,
        ]
        .contains(&native),
        NodeKind::ListRow => native == UIA_ListItemControlTypeId,
        NodeKind::TextField | NodeKind::Entry => native == UIA_EditControlTypeId,
        _ => false,
    }
}

fn hex_box(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
) -> windows::core::Result<IUIAutomationElement> {
    // SAFETY: a plain query over the live tree.
    unsafe {
        root.FindFirst(
            TreeScope_Descendants,
            &automation
                .CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(HEX_BOX))?,
        )
    }
}

fn value_of(element: &IUIAutomationElement) -> windows::core::Result<String> {
    // SAFETY: a plain read of the value of a live element.
    unsafe {
        Ok(element
            .GetCurrentPattern(UIA_ValuePatternId)?
            .cast::<IUIAutomationValuePattern>()?
            .CurrentValue()?
            .display()
            .to_string())
    }
}

/// The name of the option that a closed box shows.
fn chosen(element: &IUIAutomationElement) -> windows::core::Result<String> {
    // SAFETY: plain reads of the selection of a live element.
    unsafe {
        let chosen = element
            .GetCurrentPattern(UIA_SelectionPatternId)?
            .cast::<IUIAutomationSelectionPattern>()?
            .GetCurrentSelection()?
            .GetElement(0)?;
        Ok(chosen.CurrentName()?.display().to_string())
    }
}

fn number(element: &IUIAutomationElement) -> windows::core::Result<u32> {
    // SAFETY: a plain read of the value of a live element.
    let range = unsafe {
        element
            .GetCurrentPattern(UIA_RangeValuePatternId)
            .and_then(|pattern| pattern.cast::<IUIAutomationRangeValuePattern>())
            .and_then(|pattern| pattern.CurrentValue())
    };
    match range {
        Ok(value) => Ok(value.round() as u32),
        Err(_) => value_of(element)?
            .trim()
            .parse()
            .map_err(|_| windows::core::Error::empty()),
    }
}

#[test]
fn a_changed_value_is_read_from_the_live_window() {
    let _live = common::uia::live_window();
    let mut reader = LiveReader::open();
    assert_changed_values_are_read(&mut reader, &Localizer::with_locale("en"));
}

#[test]
fn the_result_of_a_rule_test_is_heard_in_the_live_window() {
    let _live = common::uia::live_window();
    let mut reader = LiveReader::open();
    assert_rule_result_is_heard(&mut reader, &Localizer::with_locale("en"));
}

#[test]
fn a_rule_moved_by_keys_is_heard_in_the_live_window() {
    let _live = common::uia::live_window();
    let mut reader = LiveReader::open();
    assert_moved_rule_is_heard(&mut reader, &Localizer::with_locale("en"));
}

/// The tray asks for Preferences, or for the page on the screen, while a rule is being written.
#[test]
fn a_request_for_preferences_keeps_the_rule_in_the_editor_of_the_live_window() {
    const WRITTEN: &str = "firef";
    let _live = common::uia::live_window();
    let mut reader = LiveReader::open();
    reader.show(SectionId::Rules);
    reader.add_rule();
    let field = rule_editor::dialog_id(&window_id())
        .child("when")
        .child("app")
        .child("entry");
    let editor = reader.tree();
    reader.change(editor.get(&field).expect("the field"), WRITTEN);
    let written = Some(ReadValue::Text(WRITTEN.to_owned()));
    assert_eq!(reader.value(&field), written);
    for action in [
        tessera_ui::PREFERENCES_ACTION.to_owned(),
        preferences_page_action(SectionId::Rules),
    ] {
        reader.adapter.activate_action(&action);
        // No event says that the window has answered a request that changes nothing.
        common::uia::pump_for(Duration::from_secs(1));
        assert!(
            LiveReader::ask(Message::ReadDialog).is_some(),
            "{action} closed the editor"
        );
        assert_eq!(reader.value(&field), written, "{action}");
    }
}
