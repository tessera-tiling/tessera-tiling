// SPDX-License-Identifier: GPL-3.0-or-later
//! What VoiceOver hears of each control of each page: its role, name, help, state, and why it is
//! off. The case walks the tree that the core declares, as a reader does, so it also reads a
//! control that Tab skips. The window is realized and never ordered in.
//!
//! Red when a control that the core turns off is read as available, when its reason is missing or
//! comes twice, or when a name, a role or a state differs from the core's.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{NSAccessibility, NSButton, NSTableView, NSTextField, NSView};
use objc2_foundation::{NSNumber, NSString};
use tessera_i18n::Localizer;
use tessera_ui::preferences::ModifierNames;
use tessera_ui::preferences::pages::nav::list_id;
use tessera_ui::preferences::pages::shortcuts::{keycap_titles, keycap_titles_on};
use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::profile::{Profile, RoleSite};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::{Platform, UnsupportedOpener};
use tessera_ui_macos::AppKitProfile;
use tessera_ui_macos::peers::{AppKitFactory, PeerRecord};
use tessera_ui_test_support::conformance::{ReaderControl, ReaderState, assert_reader_conforms};

use crate::common::first_of;

fn said(text: Option<Retained<NSString>>) -> Option<String> {
    text.map(|text| text.to_string())
        .filter(|text| !text.is_empty())
}

/// The label of `view`, else the title it draws.
fn name(view: &NSView) -> String {
    said(view.accessibilityLabel())
        .or_else(|| {
            let heading = view.accessibilityTitleUIElement()?;
            let heading = heading.downcast::<NSTextField>().ok()?;
            said(Some(heading.stringValue()))
        })
        .or_else(|| said(Some(view.downcast_ref::<NSButton>()?.title())))
        .unwrap_or_default()
}

/// The combination a recorder says as its value. It says the key caps; the core compares words.
fn shortcut_value(view: &NSView, node: &TreeNode, words: &Localizer) -> Option<String> {
    let NodeState::Text(binding) = &node.state else {
        return None;
    };
    if node.recording || keycap_titles(binding, words).is_empty() {
        return None;
    }
    let value = NSAccessibility::accessibilityValue(view)?
        .downcast::<NSString>()
        .ok()?
        .to_string();
    let caps = keycap_titles_on(ModifierNames::Glyphs, binding, words).concat();
    Some(if value == caps {
        keycap_titles(binding, words).join("+")
    } else {
        value
    })
}

/// The row of the page list that shows `id`.
fn row_of(tree: &Tree, id: &NodeId) -> isize {
    let row = tree
        .realized_nodes(false)
        .filter(|node| {
            matches!(
                node.kind,
                NodeKind::NavItem | NodeKind::Info | NodeKind::Separator
            ) && node.id.is_child_of(&list_id())
        })
        .position(|node| node.id == *id)
        .expect("the page has a row in the list");
    isize::try_from(row).expect("a short list")
}

fn read(
    tree: &Tree,
    node: &TreeNode,
    record: &PeerRecord,
    words: &Localizer,
) -> Option<ReaderControl<String>> {
    let object = record.object.as_deref()?;
    let view = object.downcast_ref::<NSView>()?;
    let role = record.ax_role.clone()?;
    let declares = matches!(node.state, NodeState::Checked(_));
    let mut state = ReaderState::default();
    // The element of the control that VoiceOver stops at.
    let element: Retained<NSView> = match node.kind {
        NodeKind::NavItem => {
            let table = view.downcast_ref::<NSTableView>()?;
            let row = row_of(tree, &node.id);
            state.selected = Some(table.isRowSelected(row));
            table.viewAtColumn_row_makeIfNecessary(0, row, true)?
        }
        NodeKind::Fold => {
            let arrow = first_of::<NSButton>(view)?;
            state.expanded = Some(arrow.isAccessibilityExpanded());
            Retained::into_super(Retained::into_super(arrow))
        }
        _ => view.retain(),
    };
    match node.kind {
        // AppKit answers "not selected" for a chip that nobody can select.
        NodeKind::Chip => {
            let selected = element.isAccessibilitySelected();
            state.selected = (declares || selected).then_some(selected);
        }
        NodeKind::Switch | NodeKind::Radio => {
            state.checked = NSAccessibility::accessibilityValue(&*element)
                .and_then(|value| value.downcast::<NSNumber>().ok())
                .map(|value| value.as_bool());
        }
        _ => {}
    }
    Some(ReaderControl {
        role,
        name: name(&element),
        description: said(element.accessibilityHelp())
            .or_else(|| said(view.accessibilityHelp()))
            .unwrap_or_default(),
        shortcut_value: (node.kind == NodeKind::ShortcutRecorder)
            .then(|| shortcut_value(&element, node, words))
            .flatten(),
        // A row of the list is no control: it is available while its list is.
        enabled: if node.kind == NodeKind::NavItem {
            view.isAccessibilityEnabled()
        } else {
            element.isAccessibilityEnabled()
        },
        state,
    })
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    let words = Localizer::with_locale("en");
    let mut realizer = Realizer::new(AppKitFactory::new(
        mtm,
        Arc::new(UnsupportedOpener),
        Rc::new(|_| {}),
    ));
    assert_reader_conforms::<AppKitProfile, _, _>(
        Platform::MacOs,
        |node| {
            AppKitProfile::role_at(&RoleSite::of_tree(node, None))
                .ax_role
                .as_ax_str()
                .to_owned()
        },
        |tree| {
            realizer
                .realize(tree, &DrawnValues::DEFAULT, &words, Placement::Containers)
                .expect("the page realizes");
            let heard: HashMap<NodeId, ReaderControl<String>> = realizer
                .factory()
                .peers()
                .iter()
                .filter_map(|record| {
                    let node = tree.get(&record.id)?;
                    Some((record.id.clone(), read(tree, node, record, &words)?))
                })
                .collect();
            let heard = RefCell::new(heard);
            move |id: &NodeId| heard.borrow_mut().remove(id)
        },
    );
}
