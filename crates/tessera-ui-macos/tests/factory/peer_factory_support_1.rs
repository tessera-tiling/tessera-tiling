// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::RefCell;
use std::ffi::CString;
use std::rc::Rc;
use std::sync::Arc;

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{MainThreadMarker, Message};
#[allow(unused_imports)]
use objc2_app_kit::NSWindowStyleMask;
#[allow(unused_imports)]
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSBox, NSButton,
    NSControlStateValueOn, NSEvent, NSEventModifierFlags, NSEventType, NSImage, NSImageView,
    NSSlider, NSSplitViewController, NSSplitViewItemBehavior, NSStackView, NSSwitch,
    NSTableCellView, NSTableView, NSTextField, NSUserInterfaceLayoutOrientation, NSView, NSWindow,
};
#[allow(unused_imports)]
use objc2_core_foundation::CGPoint;
use objc2_foundation::{NSNumber, NSString};
#[allow(unused_imports)]
use tessera_core::layout::LayoutId;
#[allow(unused_imports)] // shared by several test crates
use tessera_core::window_limit::SMALL_WINDOW_SIZE_MAX;
use tessera_i18n::Localizer;
#[allow(unused_imports)]
use tessera_ui::preferences::diagram::RowDiagram;
#[allow(unused_imports)]
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
#[allow(unused_imports)]
use tessera_ui::preferences::pages::cards;
#[allow(unused_imports)]
use tessera_ui::preferences::pages::dialogs::{
    DialogBehavior, DialogHeight, behavior, default_button,
};
#[allow(unused_imports)]
use tessera_ui::preferences::pages::driver::PageEffect;
use tessera_ui::preferences::pages::nav::list_id;
#[allow(unused_imports)]
use tessera_ui::preferences::pages::previews::{layout_preview, row_diagram};
#[allow(unused_imports)]
use tessera_ui::preferences::pages::rows::rows;
use tessera_ui::preferences::pages::shell::shell;
#[allow(unused_imports)]
use tessera_ui::preferences::pages::state::RowsState;
#[allow(unused_imports)]
use tessera_ui::toolkit::component::{
    ChoiceOption, GroupFrame, NodeKind, NodeState, TextRef, Tree, TreeNode,
};
use tessera_ui::toolkit::drawn::DrawnValues;
#[allow(unused_imports)] // shared by several test crates
use tessera_ui::toolkit::event::{EventSink, UiEvent};
#[allow(unused_imports)]
use tessera_ui::toolkit::factory::{Position, ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::id::{NodeId, Surface};
#[allow(unused_imports)]
use tessera_ui::toolkit::input::control_change;
#[allow(unused_imports)]
use tessera_ui::toolkit::layout::Inset;
#[allow(unused_imports)]
use tessera_ui::toolkit::layout::{
    Axis, LayoutSpec, Rect, ShellFrame, Size, TranslationTable, Viewport, WindowSpec,
    container_hints,
};
#[allow(unused_imports)]
use tessera_ui::toolkit::names::{Measure, Text};
#[allow(unused_imports)]
use tessera_ui::toolkit::peers::{DialogPeer, WindowPeer};
#[allow(unused_imports)]
use tessera_ui::toolkit::profile::{Profile, RoleSite};
use tessera_ui::toolkit::realize::{Placement, Realizer};
#[allow(unused_imports)]
use tessera_ui::toolkit::reference::reference_trees;
#[allow(unused_imports)]
use tessera_ui::view_model::{PreferencesDraft, PreferencesPage};
#[allow(unused_imports)]
use tessera_ui::{ChangeFailure, Design, UnsupportedOpener};
use tessera_ui_macos::peers::{AppKitFactory, PeerRecord};
use tessera_ui_macos::profile::AppKitProfile;
#[allow(unused_imports)]
use tessera_ui_tables::macos::AppKitTable;
use tessera_ui_test_support::conformance::PeerFacts;
#[allow(unused_imports)]
use tessera_ui_test_support::test_support::session::Rig;

use crate::common::run_case;

/// A sink that drops what the peers report: the cases below only read the views.
fn deaf() -> EventSink {
    Rc::new(|_| {})
}

fn factory(mtm: MainThreadMarker) -> AppKitFactory {
    AppKitFactory::new(mtm, Arc::new(UnsupportedOpener), deaf())
}

fn realizer(mtm: MainThreadMarker) -> Realizer<AppKitFactory> {
    Realizer::new(factory(mtm))
}

fn realize(realizer: &mut Realizer<AppKitFactory>, tree: &Tree, locale: &str) {
    realizer
        .realize(
            tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale(locale),
            Placement::Containers,
        )
        .expect("containers need no frame");
}

fn record(realizer: &Realizer<AppKitFactory>, id: &NodeId) -> PeerRecord {
    realizer
        .factory()
        .peers()
        .into_iter()
        .find(|record| &record.id == id)
        .expect("the node has a peer")
}

#[allow(dead_code)]
fn is_kind_of(object: &AnyObject, class: &str) -> bool {
    let name = CString::new(class).expect("a class name has no nul");
    AnyClass::get(&name).is_some_and(|class| {
        std::iter::successors(Some(object.class()), |own| own.superclass())
            .any(|own| std::ptr::eq(own, class))
    })
}

/// The nodes that are the backends of this crate, not objects made here.
#[allow(dead_code)]
fn is_backend(kind: NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Hud | NodeKind::TrayMenu | NodeKind::Notification
    )
}

/// The state the native control shows, in the form the tree declares it. `view` is the
/// object of the peer and `outer` the view that holds its parts (the knob and the box of a
/// number); `row` is the row of a nav item in the table of the sidebar.
#[allow(dead_code)]
fn native_state(view: &NSView, outer: &NSView, node: &TreeNode, row: Option<isize>) -> NodeState {
    if let (Some(row), NodeState::Checked(_)) = (row, &node.state)
        && let Some(table) = view.downcast_ref::<NSTableView>()
    {
        return NodeState::Checked(table.selectedRow() == row);
    }
    if matches!(node.state, NodeState::Checked(_))
        && let Some(switch) = view
            .downcast_ref::<NSSwitch>()
            .map(Retained::from)
            .or_else(|| crate::common::first_of::<NSSwitch>(view))
    {
        return NodeState::Checked(switch.state() == NSControlStateValueOn);
    }
    if let Some(button) = view.downcast_ref::<NSButton>()
        && matches!(node.state, NodeState::Checked(_))
    {
        return NodeState::Checked(button.state() == NSControlStateValueOn);
    }
    if node.kind == NodeKind::Fold
        && let NodeState::Checked(_) = node.state
    {
        let arrow = crate::common::first_of::<NSButton>(view).expect("a fold has its arrow");
        return NodeState::Checked(arrow.state() == NSControlStateValueOn);
    }
    // A card or a row that is chosen says so to the system, on the view that holds it.
    if matches!(node.kind, NodeKind::Card | NodeKind::ListRow)
        && let NodeState::Checked(_) = node.state
    {
        return NodeState::Checked(outer.isAccessibilitySelected());
    }
    match &node.state {
        NodeState::Number(_) => {
            let Some(knob) = view
                .downcast_ref::<NSSlider>()
                .map(Retained::from)
                .or_else(|| crate::common::first_of::<NSSlider>(outer))
            else {
                // A box with no knob is the object: its text, and the range it tells the
                // accessibility tree. It shows no step.
                let Some(field) = view
                    .downcast_ref::<NSTextField>()
                    .filter(|field| field.isEditable())
                else {
                    return NodeState::None;
                };
                let bound = |value: Option<Retained<AnyObject>>| {
                    value
                        .and_then(|value| value.downcast::<NSNumber>().ok())
                        .map(|value| value.as_u32())
                };
                let (Some(low), Some(high)) = (
                    bound(field.accessibilityMinValue()),
                    bound(field.accessibilityMaxValue()),
                ) else {
                    return NodeState::None;
                };
                let text = field.stringValue().to_string();
                // The box shows one text: the value in the range as it is written, or a
                // draft, beside which the box shows no value.
                let value = text
                    .parse::<u32>()
                    .ok()
                    .filter(|value| (low..=high).contains(value) && value.to_string() == text);
                return NodeState::Number(tessera_ui::toolkit::component::NumberState {
                    value: value.unwrap_or_default(),
                    low,
                    high,
                    // A button of a stepper carries its step in its tag, minus below zero.
                    step: crate::common::first_of::<NSButton>(outer)
                        .map_or(0, |button| button.tag().unsigned_abs() as u32),
                    draft: value.is_none().then_some(text),
                });
            };
            let shown = knob.doubleValue().round() as u32;
            let typed = crate::common::first_of::<NSTextField>(outer)
                .filter(|field| field.isEditable())
                .map(|field| field.stringValue().to_string());
            NodeState::Number(tessera_ui::toolkit::component::NumberState {
                value: shown,
                low: knob.minValue().round() as u32,
                high: knob.maxValue().round() as u32,
                step: knob.altIncrementValue().round() as u32,
                draft: typed.filter(|text| *text != shown.to_string()),
            })
        }
        // A recorder shows the key caps of its combination, and says them as its value.
        NodeState::Text(declared) if node.kind == NodeKind::ShortcutRecorder => {
            let caps = tessera_ui::preferences::pages::shortcuts::keycap_titles_on(
                tessera_ui::preferences::ModifierNames::Glyphs,
                declared,
                &Localizer::with_locale("en"),
            )
            .concat();
            let shown = NSAccessibility::accessibilityValue(view)
                .and_then(|value| value.downcast::<NSString>().ok())
                .map(|value| value.to_string())
                .unwrap_or_default();
            NodeState::Text(if shown == caps {
                declared.clone()
            } else {
                shown
            })
        }
        // A colour well shows its colour as the stored `#rrggbb`, read in sRGB.
        NodeState::Text(_) if view.downcast_ref::<objc2_app_kit::NSColorWell>().is_some() => view
            .downcast_ref::<objc2_app_kit::NSColorWell>()
            .and_then(|well| {
                well.color()
                    .colorUsingColorSpace(&objc2_app_kit::NSColorSpace::sRGBColorSpace())
            })
            .map_or(NodeState::None, |srgb| {
                let byte = |c: f64| (c * 255.0).round().clamp(0.0, 255.0) as u8;
                NodeState::Text(tessera_ui::accent::to_hex([
                    byte(srgb.redComponent()),
                    byte(srgb.greenComponent()),
                    byte(srgb.blueComponent()),
                ]))
            }),
        NodeState::Text(_) => view
            .downcast_ref::<NSTextField>()
            .map_or(NodeState::None, |field| {
                NodeState::Text(field.stringValue().to_string())
            }),
        _ => NodeState::None,
    }
}

/// Realizes the preferences window `tree` declares and reads every peer back from its views,
/// in the frame the resolver lays the window out in.
#[allow(dead_code)]
fn window_inventory(mtm: MainThreadMarker, tree: &Tree) -> crate::common::Inventory {
    let mut realizer = realizer(mtm);
    realize(&mut realizer, tree, "en");
    realized_inventory(&realizer, tree)
}

/// Reads every peer of the preferences window `realizer` realized for `tree` back from its
/// views, then closes the window.
#[allow(dead_code)]
fn realized_inventory(realizer: &Realizer<AppKitFactory>, tree: &Tree) -> crate::common::Inventory {
    let peers = realizer.factory().peers();
    let window = peers
        .iter()
        .find(|record| record.id == tree.root().id)
        .and_then(|record| record.object.as_ref())
        .and_then(|object| object.downcast_ref::<NSWindow>().map(Retained::from))
        .expect("the preferences window");
    crate::common::settle(&window);
    let content = window.contentView().expect("a content view");
    let size = content.bounds().size;
    // The resolver's frame is the content layout area, top-left origin: the titlebar and
    // toolbar inset is not part of it.
    let layout = window.contentLayoutRect();
    let top_inset = if content.isFlipped() {
        layout.origin.y
    } else {
        size.height - (layout.origin.y + layout.size.height)
    };
    let left_inset = layout.origin.x;
    let to_u32 = |v: f64| v.round().max(0.0) as u32;
    let mut inventory = crate::common::Inventory {
        peers: Default::default(),
        measures: Default::default(),
        titles: Default::default(),
        viewport: Viewport {
            size: Size {
                width: to_u32(layout.size.width),
                height: to_u32(layout.size.height),
            },
            compact: false,
        },
        drawn: DrawnValues::DEFAULT,
    };
    for record in &peers {
        let Some(node) = tree.get(&record.id) else {
            continue;
        };
        if let Some(win) = record
            .object
            .as_ref()
            .and_then(|object| object.downcast_ref::<NSWindow>())
        {
            let own = layout.size;
            let rect = Rect {
                x: 0,
                y: 0,
                width: to_u32(own.width),
                height: to_u32(own.height),
            };
            inventory.measures.insert(
                record.id.clone(),
                Size {
                    width: rect.width,
                    height: rect.height,
                },
            );
            inventory.peers.insert(
                record.id.clone(),
                PeerFacts {
                    role: record.role,
                    accessible_name: win.title().to_string(),
                    rect,
                    state: NodeState::None,
                    selected: None,
                    enabled: true,
                },
            );
            continue;
        }
        let Some(view) = record
            .object
            .as_ref()
            .and_then(|object| object.downcast_ref::<NSView>())
        else {
            continue;
        };
        // The place of a node is its outermost native view; a nav item, the caption of a
        // group, or the line before the last group, is the row of its table.
        let outer = realizer.factory().view_of(&record.id);
        let in_list = |id: &NodeId, kind: NodeKind| {
            matches!(
                kind,
                NodeKind::NavItem | NodeKind::Info | NodeKind::Separator
            ) && id.is_child_of(&list_id())
        };
        let table = in_list(&record.id, record.kind)
            .then(|| view.downcast_ref::<NSTableView>())
            .flatten();
        let nav_row = table.and_then(|_| {
            tree.realized_nodes(false)
                .filter(|other| in_list(&other.id, other.kind))
                .position(|other| other.id == record.id)
                .map(|row| row as isize)
        });
        let row_view = table
            .zip(nav_row)
            .and_then(|(table, row)| table.rowViewAtRow_makeIfNecessary(row, true))
            .map(Retained::into_super);
        // The solved separator is the line itself, as wide as the rows: its height is the one the
        // box draws, without the room AppKit keeps around it, and its ends are those of its row.
        // How far the line stands in from them is the subject of `sidebar_separator_width`.
        let line = if record.kind == NodeKind::Separator
            && let Some((table, row)) = table.zip(nav_row)
        {
            let cell = table
                .viewAtColumn_row_makeIfNecessary(0, row, true)
                .expect("separator cell");
            Some(
                cell.subviews()
                    .iter()
                    .find(|child| child.downcast_ref::<NSBox>().is_some())
                    .expect("separator line"),
            )
        } else {
            None
        };
        let framed: &NSView = line
            .as_deref()
            .or(row_view.as_deref())
            .or(outer.as_deref())
            .unwrap_or(view);
        // A text field's frame reaches out of the rectangle Auto Layout places by 2 pt on
        // each side; the place of a label is that rectangle. A row of the table holds the
        // intercell spacing, half above and half under its cell; its place is without it.
        let bounds = if framed.downcast_ref::<NSTextField>().is_some() || line.is_some() {
            framed.alignmentRectForFrame(framed.bounds())
        } else if let Some(table) = table.filter(|_| row_view.is_some() && line.is_none()) {
            let mut bounds = framed.bounds();
            let spacing = table.intercellSpacing().height;
            bounds.origin.y += spacing / 2.0;
            bounds.size.height -= spacing;
            bounds
        } else if record.id == list_id()
            && let Some(rows) = view.downcast_ref::<NSTableView>()
        {
            // The place of the list is where its rows stand: its table keeps half the gap of
            // the rows above the first one, inside the scroll view that frames it.
            let mut bounds = framed.bounds();
            let half = rows.intercellSpacing().height / 2.0;
            if framed.isFlipped() {
                bounds.origin.y += half;
            }
            bounds.size.height -= half;
            bounds
        } else if node.kind == NodeKind::Note
            && let Some(stack) = framed.downcast_ref::<objc2_app_kit::NSStackView>()
        {
            // The place of a line is where its words stand: inside the inset that starts it
            // under the title of the radio it explains.
            let mut bounds = framed.bounds();
            let inset = stack.edgeInsets();
            bounds.origin.x += inset.left;
            bounds.size.width -= inset.left + inset.right;
            bounds
        } else if framed
            .downcast_ref::<objc2_app_kit::NSPopUpButton>()
            .is_some()
        {
            // Auto Layout places the alignment rect of a pop-up; the frame holds the arrow's
            // shadow beside it.
            framed.alignmentRectForFrame(framed.bounds())
        } else {
            framed.bounds()
        };
        let mut frame = content.convertRect_fromView(bounds, Some(framed));
        if let Some(row) = row_view.as_deref().filter(|_| line.is_some()) {
            let row = content.convertRect_fromView(row.bounds(), Some(row));
            frame.origin.x = row.origin.x;
            frame.size.width = row.size.width;
        }
        let y = if content.isFlipped() {
            frame.origin.y
        } else {
            size.height - frame.origin.y - frame.size.height
        };
        let rect = Rect {
            x: to_u32(frame.origin.x - left_inset),
            y: to_u32(y - top_inset),
            width: to_u32(frame.size.width),
            height: to_u32(frame.size.height),
        };
        // The core adds a knob line's title and gap to what it measures, so the knob line
        // answers with its knob alone.
        let measured = match crate::common::first_of::<objc2_app_kit::NSSlider>(framed) {
            Some(knob) if node.look == tessera_ui::toolkit::component::Look::KnobLine => {
                let size = knob.bounds().size;
                Size {
                    width: to_u32(size.width),
                    height: to_u32(size.height),
                }
            }
            _ => Size {
                width: rect.width,
                height: rect.height,
            },
        };
        inventory.measures.insert(record.id.clone(), measured);
        if node.kind == NodeKind::ListRow && node.text.is_some() {
            inventory.titles.extend(
                crate::common::first_of::<NSTextField>(view)
                    .map(|label| (record.id.clone(), label)),
            );
        }
        // A row of the sidebar is a cell of the table its peer reports, not a view of its own.
        let row_cell = table
            .zip(nav_row)
            .and_then(|(table, row)| table.viewAtColumn_row_makeIfNecessary(0, row, true));
        let name = row_cell
            .as_ref()
            .and_then(|cell| crate::common::first_of::<NSTextField>(cell))
            .map(|field| field.stringValue().to_string())
            .or_else(|| {
                NSAccessibility::accessibilityLabel(view)
                    .map(|l| l.to_string())
                    .filter(|l| !l.is_empty())
            })
            // A stack labelled by its heading is named by what the heading says.
            .or_else(|| {
                view.accessibilityTitleUIElement()
                    .and_then(|title| title.downcast::<NSTextField>().ok())
                    .map(|heading| heading.stringValue().to_string())
            })
            .or_else(|| {
                view.downcast_ref::<NSButton>()
                    .map(|b| b.title().to_string())
            })
            .or_else(|| {
                view.downcast_ref::<NSTextField>()
                    .map(|f| f.stringValue().to_string())
            })
            .unwrap_or_default();
        inventory.peers.insert(
            record.id.clone(),
            PeerFacts {
                role: record.role,
                accessible_name: name,
                rect,
                state: native_state(view, outer.as_deref().unwrap_or(view), node, nav_row),
                selected: view
                    .downcast_ref::<objc2_app_kit::NSPopUpButton>()
                    // A pull-down keeps its title as its first item and chooses none.
                    .filter(|popup| !popup.pullsDown())
                    .map(|popup| popup.indexOfSelectedItem())
                    .and_then(|index| usize::try_from(index).ok())
                    .or(node.selected.filter(|_| {
                        view.downcast_ref::<objc2_app_kit::NSPopUpButton>()
                            .is_none()
                    })),
                enabled: view
                    .downcast_ref::<objc2_app_kit::NSControl>()
                    .is_none_or(|control| control.isEnabled()),
            },
        );
    }
    window.close();
    inventory
}

/// `window` with the node of the id of `page` replaced by `page`.
#[allow(dead_code)]
fn with_page(window: &Tree, page: &TreeNode) -> Tree {
    fn swap(node: &mut TreeNode, page: &TreeNode) {
        if node.id == page.id {
            *node = page.clone();
            return;
        }
        let inner = node
            .children
            .iter_mut()
            .find(|inner| page.id.is_under(&inner.id))
            .expect("the window holds the page");
        swap(inner, page);
    }
    let mut root = window.root().clone();
    swap(&mut root, page);
    Tree::new(root).expect("the page ids are not the shell's")
}

#[allow(dead_code)]
fn shell_tree() -> Tree {
    shell(|_| true, SectionId::Application, None)
}

fn shell_window_id() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

/// The shell realized into a window, with the window and its split controller.
#[allow(dead_code)]
fn realized_shell(
    mtm: MainThreadMarker,
) -> (
    Realizer<AppKitFactory>,
    Retained<NSWindow>,
    Retained<NSSplitViewController>,
) {
    let mut realizer = realizer(mtm);
    realize(&mut realizer, &shell_tree(), "en");
    let object = record(&realizer, &shell_window_id())
        .object
        .expect("a window");
    let window = object
        .downcast_ref::<NSWindow>()
        .expect("an NSWindow")
        .retain();
    let split = window
        .contentViewController()
        .and_then(|controller| controller.downcast::<NSSplitViewController>().ok())
        .expect("the window is a split view");
    (realizer, window, split)
}

/// The symbol image of `name`, as a nav row draws it.
#[allow(dead_code)]
fn symbol(name: &str) -> Retained<NSImage> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None)
        .expect("the system has the symbol")
}

/// A window with one page that holds a switch per key, in that order.
#[allow(dead_code)]
fn switches(keys: &[&str]) -> Tree {
    let window = NodeId::root(Surface::Preferences).child("window");
    let page = window.child("page");
    Tree::new(TreeNode::new(window, NodeKind::Window).with_child(
        TreeNode::new(page.clone(), NodeKind::Page).with_children(keys.iter().map(|key| {
            TreeNode::new(page.keyed("row", *key), NodeKind::Switch).with_text(
                tessera_ui::toolkit::component::TextRef::new(
                    tessera_i18n::ids::UI_PREFERENCES_TITLE,
                ),
            )
        })),
    ))
    .expect("the ids are unique and nested")
}

#[allow(dead_code)]
fn arranged(realizer: &Realizer<AppKitFactory>, page: &NodeId) -> Vec<Retained<NSView>> {
    let object = record(realizer, page).object.expect("a stack");
    let stack = object.downcast_ref::<NSStackView>().expect("a stack");
    stack.arrangedSubviews().iter().collect()
}

/// A node of `kind` as the realizer would hand it over, with no parent.
#[allow(dead_code)]
fn lone(kind: NodeKind) -> ResolvedNode {
    lone_at(NodeId::root(Surface::Preferences).child("lone"), kind)
}

/// The same node under the id `id`.
#[allow(dead_code)]
fn lone_at(id: NodeId, kind: NodeKind) -> ResolvedNode {
    resolved(&TreeNode::new(id, kind))
}
