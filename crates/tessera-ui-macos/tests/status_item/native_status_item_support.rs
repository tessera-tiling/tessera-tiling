// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use crate::common;
use crate::common::StatusProbe;
use std::cell::{Cell, RefCell};
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::runtime::AnyObject;
#[allow(unused_imports)]
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSControlStateValueOff, NSControlStateValueOn,
    NSMenu, NSMenuDidBeginTrackingNotification, NSMenuDidEndTrackingNotification,
    NSPasteboardTypeString,
};
#[allow(unused_imports)]
use objc2_foundation::{
    NSDate, NSNotification, NSNotificationCenter, NSNotificationName, NSRunLoop,
    NSRunLoopCommonModes, NSTimer,
};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, NodeState, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::tray::{TrayAction, TrayActionCallback, TrayIcon};
#[allow(unused_imports)]
use tessera_ui::{Clipboard, NativeTrayBackend, UiRuntimeFailure};

use tessera_ui::toolkit::drawn::DrawnValues;
#[allow(unused_imports)]
use tessera_ui_macos::AppKitRuntimeAdapter;
use tessera_ui_platform_macos::tray::NativeStatusBarBackend;

type Backend = Rc<NativeStatusBarBackend>;

type Fired = Arc<Mutex<Vec<TrayAction>>>;

fn english() -> Localizer {
    Localizer::with_locale("en")
}

fn menu_id() -> NodeId {
    NodeId::root(Surface::Tray).child("menu")
}

/// The tree of a tray menu: its root text is the tooltip, its children the entries.
fn menu(tooltip: &str, entries: Vec<TreeNode>) -> Tree {
    let root = TreeNode::new(menu_id(), NodeKind::TrayMenu)
        .with_text(TextRef::verbatim(tooltip))
        .with_children(entries);
    Tree::new(root).expect("a well-formed tray tree")
}

/// An entry of the menu that does `action`.
fn entry(name: &'static str, label: &str, action: TrayAction) -> TreeNode {
    TreeNode::new(menu_id().child(name), NodeKind::MenuItem)
        .with_text(TextRef::verbatim(label))
        .with_action(action)
}

/// The single-choice submenu `name` over `options`: each a layout with its label, the
/// chosen one checked.
#[allow(dead_code)]
fn layouts(
    name: &'static str,
    label: &str,
    options: &[(&'static str, LayoutId, bool)],
) -> TreeNode {
    let id = menu_id().child(name);
    let choices: Vec<_> = options
        .iter()
        .map(|&(key, layout, checked)| {
            TreeNode::new(id.keyed("layout", key), NodeKind::MenuItem)
                .with_text(TextRef::verbatim(key))
                .with_action(TrayAction::SelectLayout(layout))
                .with_state(NodeState::Checked(checked))
        })
        .collect();
    TreeNode::new(id, NodeKind::MenuItem)
        .with_text(TextRef::verbatim(label))
        .with_choices(choices)
}

fn after(delay: Duration, tick: impl Fn() + 'static) {
    let block = RcBlock::new(move |_: NonNull<NSTimer>| tick());
    // SAFETY: the block matches `Fn(NSTimer*)`; common modes keep it firing while a menu tracks.
    unsafe {
        let timer =
            NSTimer::timerWithTimeInterval_repeats_block(delay.as_secs_f64(), false, &block);
        NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
    }
}

/// Runs `update` once AppKit reports the status menu tracking, however long the click
/// takes to open it, so the update always lands while the menu is open.
#[allow(dead_code)]
fn when_tracking(backend: Backend, update: impl FnOnce() + 'static) {
    let update = RefCell::new(Some(update));
    let block = RcBlock::new(move |timer: NonNull<NSTimer>| {
        if !backend.is_tracking() {
            return;
        }
        // SAFETY: AppKit hands the block its own live timer.
        unsafe { timer.as_ref() }.invalidate();
        let update = update.borrow_mut().take();
        if let Some(update) = update {
            update();
        }
    });
    // SAFETY: as in `after`.
    unsafe {
        let timer = NSTimer::timerWithTimeInterval_repeats_block(0.02, true, &block);
        NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
    }
}

fn fail(name: &str, message: &str) -> ! {
    eprintln!("test {name} ... FAILED: {message}");
    std::process::exit(1);
}

/// How many scenarios have passed: the watchdog waits on this count to change.
static PASSED: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());

/// The longest one scenario may take. A scenario takes about a second; what grows on a
/// loaded machine is how many of them fit in a run, so the limit is per scenario.
const SCENARIO_LIMIT: Duration = Duration::from_secs(30);

fn pass(name: &str) {
    *PASSED.0.lock().unwrap() += 1;
    PASSED.1.notify_all();
    println!("test {name} ... ok");
}

/// Opens the first menu for real, applies each later menu as an update while it is still
/// tracked, then activates item 0 of every menu generation (the user can still click any
/// menu he sees) and expects each to fire its own action.
#[allow(dead_code)]
fn scenario(
    backend: &Backend,
    name: &str,
    fired: &Fired,
    late: bool,
    menus: Vec<Tree>,
    expected: Vec<TrayAction>,
) {
    fired.lock().unwrap().clear();
    backend
        .publish(TrayIcon::Enabled, &menus[0], &english())
        .unwrap_or_else(|error| fail(name, &format!("publish: {error:?}")));

    let ran = Rc::new(RefCell::new(false));
    let ran_in_loop = Rc::clone(&ran);
    let seen = Rc::new(RefCell::new(Vec::new()));
    let seen_in_loop = Rc::clone(&seen);
    let name_in_loop = name.to_owned();
    let backend_in_loop = Rc::clone(backend);
    when_tracking(Rc::clone(backend), move || {
        let name = name_in_loop.as_str();
        let backend = &backend_in_loop;
        *ran_in_loop.borrow_mut() = true;
        let mut generations = vec![
            backend
                .attached_menu()
                .unwrap_or_else(|| fail(name, "no menu attached")),
        ];
        for update in &menus[1..] {
            backend
                .publish(TrayIcon::Enabled, update, &english())
                .unwrap_or_else(|error| fail(name, &format!("update: {error:?}")));
            let menu = backend
                .attached_menu()
                .unwrap_or_else(|| fail(name, "no menu after update"));
            if generations.iter().any(|seen| std::ptr::eq(&**seen, &*menu)) {
                fail(name, "update did not replace the menu");
            }
            generations.push(menu);
        }
        if !late {
            for menu in &generations {
                menu.performActionForItemAtIndex(0);
            }
        }
        generations[0].cancelTracking();
        *seen_in_loop.borrow_mut() = generations;
    });

    // Another process taking focus (a native test running beside this one) can close the
    // menu after it began tracking and before the update ran: then open it again. A click
    // that never makes the menu track is a product failure, not focus noise.
    let first = backend
        .attached_menu()
        .unwrap_or_else(|| fail(name, "no menu attached"));
    let began = Rc::new(Cell::new(0_usize));
    let observer = {
        let began = Rc::clone(&began);
        let block = RcBlock::new(move |_: NonNull<NSNotification>| began.set(began.get() + 1));
        // SAFETY: AppKit's constant name; the block is 'static and only bumps a main-thread
        // counter; the observer is removed below, before `first` goes away.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(NSMenuDidBeginTrackingNotification),
                Some(AsRef::<AnyObject>::as_ref(&*first)),
                None,
                &block,
            )
        }
    };
    const CLICKS: usize = 10;
    let mut clicks = 0;
    while clicks < CLICKS && !*ran.borrow() {
        clicks += 1;
        let before = began.get();
        if !backend.click_button() {
            fail(name, "status item has no button");
        }
        if *ran.borrow() {
            break;
        }
        if began.get() == before {
            fail(
                name,
                &format!("click {clicks} returned without the menu ever tracking"),
            );
        }
        NSRunLoop::currentRunLoop().runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(0.2));
    }
    // SAFETY: `observer` came from `addObserverForName:...` on the default center.
    unsafe {
        NSNotificationCenter::defaultCenter()
            .removeObserver(AsRef::<AnyObject>::as_ref(&*observer));
    }
    if !*ran.borrow() {
        fail(
            name,
            &format!("the menu never stayed open until the update ran ({CLICKS} clicks)"),
        );
    }
    if clicks > 1 {
        eprintln!("{name}: update ran on click {clicks} of {CLICKS}");
    }
    if late {
        for menu in seen.borrow().iter() {
            menu.performActionForItemAtIndex(0);
        }
    }
    let got = fired.lock().unwrap().clone();
    if got != expected {
        fail(
            name,
            &format!("actions fired {got:?}, expected {expected:?}"),
        );
    }
    backend
        .remove()
        .unwrap_or_else(|error| fail(name, &format!("remove: {error:?}")));
    pass(name);
}

/// One AppKit row as the user meets it, next to the same row of the core's tree.
#[derive(Debug, PartialEq)]
#[allow(dead_code)]
enum Row {
    Separator,
    Item {
        title: String,
        enabled: bool,
        checked: bool,
        submenu: Option<Vec<Row>>,
    },
}

#[allow(dead_code)]
fn appkit_rows(menu: &NSMenu) -> Vec<Row> {
    menu.itemArray()
        .iter()
        .map(|item| {
            if item.isSeparatorItem() {
                return Row::Separator;
            }
            Row::Item {
                title: item.title().to_string(),
                enabled: item.isEnabled(),
                checked: item.state() == NSControlStateValueOn,
                submenu: item.submenu().map(|sub| appkit_rows(&sub)),
            }
        })
        .collect()
}

#[allow(dead_code)]
fn core_rows(items: &[tessera_ui::tray::TrayMenuItem]) -> Vec<Row> {
    items
        .iter()
        .map(|item| {
            if item.is_separator() {
                return Row::Separator;
            }
            Row::Item {
                title: item.label.clone(),
                enabled: item.enabled,
                checked: item.checked,
                submenu: (!item.children().is_empty()).then(|| core_rows(item.children())),
            }
        })
        .collect()
}

#[allow(dead_code)]
fn fire_all(menu: &NSMenu) {
    for (index, item) in menu.itemArray().iter().enumerate() {
        if let Some(sub) = item.submenu() {
            fire_all(&sub);
        } else if item.isEnabled() && item.action().is_some() {
            menu.performActionForItemAtIndex(index as isize);
        }
    }
}

#[allow(dead_code)]
fn core_actions(items: &[tessera_ui::tray::TrayMenuItem]) -> Vec<TrayAction> {
    items
        .iter()
        .flat_map(|item| {
            if item.children().is_empty() {
                item.action
                    .clone()
                    .filter(|_| item.enabled)
                    .into_iter()
                    .collect()
            } else {
                core_actions(item.children())
            }
        })
        .collect()
}
