// SPDX-License-Identifier: GPL-3.0-or-later
//! The Preferences window driven by keys and read as VoiceOver reads it: the value of a control
//! that changed, the result of a rule test, the new place of a rule and each page of the sidebar.
//!
//! The keys are `NSEvent`s of this process, sent to its own window. A pop-up opens its menu and
//! the colour well opens the panel of the system, so these cases need a desktop nobody works on.

use std::cell::RefCell;
use std::ptr::NonNull;
use std::rc::Rc;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAccessibility, NSAccessibilityHeadingRole, NSApplication, NSButton, NSColorPanel,
    NSColorWell, NSControl, NSEvent, NSEventModifierFlags, NSEventType, NSPopUpButton, NSSlider,
    NSSwitch, NSTableView, NSTextField, NSView, NSWindow,
};
use objc2_foundation::{NSNumber, NSPoint, NSRunLoop, NSRunLoopCommonModes, NSString, NSTimer};
use tessera_i18n::Localizer;
use tessera_ui::PreferencesHost;
use tessera_ui::accent::{parse_hex_rgb, to_hex};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::rules;
use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::preferences::{OpenWindows, PreferencesChange};
use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_macos::peers::focus_in_for_test;
use tessera_ui_macos::{AppKitRuntimeAdapter, MacHarness, ShellFacts, shell_for_test};
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::{
    KeyedReader, ReadValue, assert_changed_values_are_read, assert_moved_rule_is_heard,
    assert_rule_result_is_heard, model_value, rapid_moves,
};

use crate::common;

const SPACE: (u16, &str) = (49, " ");
const RETURN: (u16, &str) = (common::RETURN_KEY_CODE, "\r");
const LEFT: (u16, &str) = (123, "\u{f702}");
const RIGHT: (u16, &str) = (124, "\u{f703}");
const DOWN: (u16, &str) = (125, "\u{f701}");
const UP: (u16, &str) = (126, "\u{f700}");

/// The key code of a character of the American keyboard.
fn typed_key(character: char) -> u16 {
    const CODES: [(char, u16); 14] = [
        ('a', 0),
        ('d', 2),
        ('e', 14),
        ('r', 15),
        ('0', 29),
        ('1', 18),
        ('2', 19),
        ('3', 20),
        ('4', 21),
        ('5', 23),
        ('6', 22),
        ('7', 26),
        ('8', 28),
        ('9', 25),
    ];
    CODES
        .iter()
        .find(|(key, _)| *key == character.to_ascii_lowercase())
        .unwrap_or_else(|| panic!("no key types {character:?}"))
        .1
}

fn event(
    window: &NSWindow,
    kind: NSEventType,
    (code, text): (u16, &str),
    held: NSEventModifierFlags,
) -> Retained<NSEvent> {
    let text = NSString::from_str(text);
    NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        kind,
        NSPoint::ZERO,
        held,
        0.0,
        window.windowNumber(),
        None,
        &text,
        &text,
        false,
        code,
    )
    .expect("a key event")
}

fn press(window: &NSWindow, key: (u16, &str), held: NSEventModifierFlags) {
    for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
        window.sendEvent(&event(window, kind, key, held));
    }
}

/// Opens the menu of `popup` with Space and takes the option after the chosen one, or the one
/// before it at the end.
fn choose_another(window: &NSWindow, popup: &NSPopUpButton) {
    let app = NSApplication::sharedApplication(MainThreadMarker::from(popup));
    let last = popup.indexOfSelectedItem() + 1 == popup.numberOfItems();
    // The menu takes its keys from the queue of the application while it is open.
    for key in [if last { UP } else { DOWN }, RETURN] {
        for kind in [NSEventType::KeyDown, NSEventType::KeyUp] {
            app.postEvent_atStart(
                &event(window, kind, key, NSEventModifierFlags::empty()),
                false,
            );
        }
    }
    // A menu that does not take them would hold the case for ever.
    let menu = popup.menu().expect("the pop-up has a menu");
    let close = RcBlock::new(move |_: NonNull<NSTimer>| menu.cancelTracking());
    // SAFETY: the block takes the timer AppKit hands it; the common modes include the tracking of
    // a menu.
    let timer = unsafe {
        let timer = NSTimer::timerWithTimeInterval_repeats_block(5.0, false, &close);
        NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
        timer
    };
    press(window, SPACE, NSEventModifierFlags::empty());
    timer.invalidate();
}

/// Replaces the text of `field` and ends the edit with Return.
fn type_into(window: &NSWindow, field: &NSTextField, text: &str) {
    assert!(window.makeFirstResponder(Some(field)), "the box is edited");
    let editor = field.currentEditor().expect("the box is edited");
    // SAFETY: the editor of the box, on the main thread.
    unsafe { editor.selectAll(None) };
    for character in text.chars() {
        let held = if character.is_uppercase() {
            NSEventModifierFlags::Shift
        } else {
            NSEventModifierFlags::empty()
        };
        let mut bytes = [0; 4];
        press(
            window,
            (typed_key(character), character.encode_utf8(&mut bytes)),
            held,
        );
    }
    press(window, RETURN, NSEventModifierFlags::empty());
}

/// Opens the panel of the system from the well with Space and picks `hex` there.
fn pick(window: &NSWindow, well: &NSColorWell, hex: &str) {
    let panel = NSColorPanel::sharedColorPanel(MainThreadMarker::from(well));
    common::make_invisible(&panel);
    press(window, SPACE, NSEventModifierFlags::empty());
    common::wait_until("Space opens the colour panel", || {
        well.isActive() && panel.isVisible()
    });
    let [r, g, b] = parse_hex_rgb(hex)
        .expect("a colour")
        .map(|channel| f64::from(channel) / 255.0);
    panel.setColor(&objc2_app_kit::NSColor::colorWithSRGBRed_green_blue_alpha(
        r, g, b, 1.0,
    ));
    common::spin_pooled();
    panel.close();
}

/// The view under `view`, or `view` itself, that is a `T`.
fn part<T: objc2::Message + objc2::DowncastTarget>(view: &NSView) -> Option<Retained<T>> {
    view.downcast_ref::<T>()
        .map(objc2::Message::retain)
        .or_else(|| common::first_of(view))
}

fn editable(view: &NSView) -> Option<Retained<NSTextField>> {
    common::find(view, &|view| {
        view.downcast_ref::<NSTextField>()
            .is_some_and(NSTextField::isEditable)
    })?
    .downcast()
    .ok()
}

struct Window {
    adapter: AppKitRuntimeAdapter,
    window: Option<Retained<NSWindow>>,
    words: Localizer,
}

impl Window {
    fn new() -> Self {
        // The panel of the system stays hidden while its program is not in front.
        tessera_ui_platform_macos::runloop::set_activation_tap(None);
        let words = Localizer::with_locale("en");
        let mut model = common::mac_model(&words);
        model.general.accent_follow = false;
        model.general.accent_color = "#336699".into();
        let ruled = rapid_moves::model();
        model.workspace_assignment_rows = ruled.workspace_assignment_rows;
        model.general.workspace_assignments_unsupported =
            ruled.general.workspace_assignments_unsupported;
        let held = Rc::new(RefCell::new(model));
        let read = Rc::clone(&held);
        let adapter = AppKitRuntimeAdapter::new();
        common::grant(&adapter);
        let first = held.borrow().clone();
        adapter.configure_preferences(
            first,
            Rc::new(move || read.borrow().clone()),
            Rc::new(|| {
                OpenWindows::Listed(vec![
                    common::placed("Firefox", 1, 0),
                    common::placed("Mail", 2, 0),
                ])
            }),
            None,
            Rc::new(move |change: PreferencesChange| {
                rapid_moves::advance(&mut held.borrow_mut(), &change);
                Ok(())
            }),
        );
        Self {
            adapter,
            window: None,
            words,
        }
    }

    fn facts() -> ShellFacts {
        shell_for_test().expect("the window has a controller")
    }

    fn view(id: &NodeId) -> Retained<NSView> {
        Self::facts()
            .page_view(id)
            .unwrap_or_else(|| panic!("{id} has no view"))
    }

    /// The window or the sheet that holds `view`, with the keyboard.
    fn keyed(view: &NSView) -> Retained<NSWindow> {
        let window = view.window().expect("the control is in a window");
        window.makeKeyWindow();
        view.scrollRectToVisible(view.bounds());
        window
    }
}

impl KeyedReader for Window {
    fn show(&mut self, section: SectionId) {
        let mtm = MainThreadMarker::new().expect("the main thread");
        if self.window.is_none() {
            let window = common::present_invisibly(&self.adapter, mtm, section);
            common::take_focus(&window);
            self.window = Some(window);
        } else {
            common::open_unseen(&self.adapter, section);
        }
        common::settle(self.window.as_ref().expect("the window opened above"));
    }

    fn add_rule(&mut self) {
        let content = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content");
        let button: Retained<NSButton> =
            part(&Self::view(&rules::new_id(&rules::page_id(&content)))).expect("a button");
        // SAFETY: a button of the page, on the main thread.
        unsafe { button.performClick(None) };
        let owner = self.window.as_ref().expect("the page is open");
        common::wait_until("the editor of the rule opens", || {
            owner.attachedSheet().is_some()
        });
        common::make_invisible(&owner.attachedSheet().expect("the sheet found above"));
        common::spin_pooled();
    }

    fn tree(&self) -> Tree {
        Self::facts().page_tree().expect("the window shows a page")
    }

    fn change(&mut self, node: &TreeNode, typed: &str) {
        let before = model_value(node, &self.words);
        let view = Self::view(&node.id);
        let window = Self::keyed(&view);
        match node.kind {
            NodeKind::Number if part::<NSSlider>(&view).is_none() => {
                let NodeState::Number(number) = &node.state else {
                    panic!("{} is a number", node.id)
                };
                let wanted = if number.value + number.step <= number.high {
                    number.value + number.step
                } else {
                    number.value - number.step
                };
                let field = editable(&view).expect("a number has a knob or a box");
                type_into(&window, &field, &wanted.to_string());
            }
            NodeKind::Entry => {
                type_into(&window, &editable(&view).expect("an entry"), typed);
            }
            kind => {
                assert!(focus_in_for_test(&view), "{} takes no keyboard", node.id);
                match kind {
                    NodeKind::Switch => press(&window, SPACE, NSEventModifierFlags::empty()),
                    NodeKind::Choice => {
                        choose_another(&window, &part(&view).expect("a pop-up"));
                    }
                    NodeKind::Number => {
                        let slider = part::<NSSlider>(&view).expect("the knob found above");
                        let last = slider.doubleValue() >= slider.maxValue();
                        press(
                            &window,
                            if last { LEFT } else { RIGHT },
                            NSEventModifierFlags::empty(),
                        );
                    }
                    NodeKind::Color => pick(&window, &part(&view).expect("a well"), typed),
                    other => panic!("no keys change a {other:?}"),
                }
            }
        }
        common::wait_until(&format!("the keys changed nothing in {}", node.id), || {
            let now = self.tree();
            now.get(&node.id)
                .is_some_and(|node| model_value(node, &self.words) != before)
        });
        common::spin_pooled();
    }

    fn move_later(&mut self, node: &TreeNode) {
        let view = Self::view(&node.id);
        let window = Self::keyed(&view);
        assert!(focus_in_for_test(&view), "{} takes no keyboard", node.id);
        press(
            &window,
            DOWN,
            NSEventModifierFlags::Option | NSEventModifierFlags::Function,
        );
        common::spin_pooled();
    }

    fn value(&self, id: &NodeId) -> Option<ReadValue> {
        let view = Self::facts().page_view(id)?;
        let kind = self.tree().get(id)?.kind;
        let control: Retained<NSControl> = match kind {
            NodeKind::Switch => match part::<NSSwitch>(&view) {
                Some(switch) => Retained::into_super(switch),
                None => Retained::into_super(part::<NSButton>(&view)?),
            },
            NodeKind::Number => match part::<NSSlider>(&view) {
                Some(slider) => Retained::into_super(slider),
                None => Retained::into_super(editable(&view)?),
            },
            NodeKind::Choice => {
                Retained::into_super(Retained::into_super(part::<NSPopUpButton>(&view)?))
            }
            NodeKind::Color => Retained::into_super(part::<NSColorWell>(&view)?),
            _ => Retained::into_super(editable(&view)?),
        };
        let value = control.accessibilityValue()?;
        if let Some(number) = value.downcast_ref::<NSNumber>() {
            return Some(match kind {
                NodeKind::Switch => ReadValue::On(number.as_bool()),
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                _ => ReadValue::Number(number.as_f64().round() as u32),
            });
        }
        let text = value.downcast_ref::<NSString>()?.to_string();
        Some(match kind {
            NodeKind::Number => ReadValue::Number(text.parse().ok()?),
            NodeKind::Color => ReadValue::Text(hex_of(&text)?),
            _ => ReadValue::Text(text),
        })
    }

    fn heard(&mut self) -> Vec<String> {
        common::take_posted()
    }

    fn focused(&self) -> Option<NodeId> {
        let holder = self
            .window
            .as_ref()?
            .firstResponder()?
            .downcast::<NSView>()
            .ok()?;
        // The tree lists a parent before its children: the last node that holds it is the nearest.
        self.tree()
            .nodes()
            .filter(|node| {
                Self::facts()
                    .page_view(&node.id)
                    .is_some_and(|view| holder.isDescendantOf(&view))
            })
            .last()
            .map(|node| node.id.clone())
    }
}

/// The colour VoiceOver gets as `rgb 0.2 0.4 0.6 1`, as the settings write it.
fn hex_of(read: &str) -> Option<String> {
    let channels: Vec<f64> = read
        .strip_prefix("rgb ")?
        .split_whitespace()
        .filter_map(|channel| channel.parse().ok())
        .collect();
    let [r, g, b, ..] = channels[..] else {
        return None;
    };
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some(to_hex(
        [r, g, b].map(|channel| (channel * 255.0).round() as u8),
    ))
}

pub fn changed_values() {
    let mut window = Window::new();
    let words = Localizer::with_locale("en");
    assert_changed_values_are_read(&mut window, &words);
}

pub fn rule_result() {
    let mut window = Window::new();
    let words = Localizer::with_locale("en");
    assert_rule_result_is_heard(&mut window, &words);
}

pub fn moved_rule() {
    let mut window = Window::new();
    let words = Localizer::with_locale("en");
    assert_moved_rule_is_heard(&mut window, &words);
}

/// The arrows walk every page of the sidebar; each one is read by its name, as the chosen row and
/// by the heading of its page.
pub fn every_page() {
    let words = Localizer::with_locale("en");
    let harness = MacHarness::new(
        Rc::new(|| common::mac_model(&Localizer::with_locale("en"))),
        Rc::new(|_| Ok(())),
    )
    .invisible();
    harness.post(WindowInput::Width(1200));
    harness.post(WindowInput::Open { page: None });
    common::spin_pooled();
    let window = harness.window().expect("open window");
    common::take_focus(&window);
    let table = harness
        .sidebar_table()
        .and_then(|table| table.downcast::<NSTableView>().ok())
        .expect("the list of the pages");
    assert!(window.makeFirstResponder(Some(&table)));
    let order = harness.sidebar_order();
    let step = |key| {
        press(&window, key, NSEventModifierFlags::empty());
        common::spin_pooled();
        harness.section()
    };
    for _ in &order {
        step(UP);
    }
    let mut met = Vec::new();
    for at in 0..order.len() {
        let section = if at == 0 {
            harness.section()
        } else {
            step(DOWN)
        }
        .expect("a page");
        met.push(section);
        let title = section.title(&words);
        let row = harness.sidebar_row(section).expect("the row of the page");
        assert_eq!(usize::try_from(table.selectedRow()), Ok(row), "{title}");
        let element = table
            .accessibilityRows()
            .and_then(|rows| rows.iter().nth(row))
            .expect("the row for a screen reader");
        let read = |name: &str| -> Option<Retained<objc2::runtime::AnyObject>> {
            let key = NSString::from_str(name);
            // SAFETY: every accessibility element answers this method of the informal protocol.
            unsafe { objc2::msg_send![&*element, accessibilityAttributeValue: &*key] }
        };
        assert!(
            read("AXSelected")
                .and_then(|on| on.downcast::<NSNumber>().ok())
                .is_some_and(|on| on.as_bool()),
            "{title} is read as the chosen row"
        );
        let cell = table
            .viewAtColumn_row_makeIfNecessary(0, table.selectedRow(), true)
            .expect("the cell of the row");
        let name = common::find_text(&cell, &title).expect("the row shows the name");
        assert!(name.isAccessibilityElement(), "{title} is read");
        let content = window.contentView().expect("content");
        assert!(
            common::find(&content, &|view| {
                view.downcast_ref::<NSTextField>()
                    .is_some_and(|field| field.stringValue().to_string() == title)
                    // SAFETY: a constant of AppKit.
                    && view.accessibilityRole().as_deref()
                        == Some(unsafe { NSAccessibilityHeadingRole })
            })
            .is_some(),
            "{title}: the page has its heading"
        );
    }
    assert_eq!(met, order, "the arrows reach every page in order");
    window.close();
}
