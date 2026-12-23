// SPDX-License-Identifier: GPL-3.0-or-later
//! The platform adapter that serves a pane window's tree to the OS accessibility API: AT-SPI
//! (Linux), UI Automation (Windows), NSAccessibility (macOS). One adapter per pane window,
//! held on the event-loop thread.
//! The shell reports activation to AT-SPI. The other adapters observe it directly.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use iced::window;

use crate::shell::Shared;

/// The newest tree of a window, served when an assistive technology first asks for it.
#[derive(Clone)]
struct Latest(Arc<Mutex<TreeUpdate>>);

impl ActivationHandler for Latest {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        Some(self.0.lock().expect("tree").clone())
    }
}

/// Queues an action for the daemon loop, which maps it against the scene it painted; the
/// handler may run on another thread and holds no painted item.
struct Actions {
    shared: Arc<Shared>,
    window: window::Id,
}

impl ActionHandler for Actions {
    fn do_action(&mut self, request: ActionRequest) {
        self.shared.send_action(self.window, request);
    }
}

#[cfg(target_os = "linux")]
struct Deactivated;

#[cfg(target_os = "linux")]
impl accesskit::DeactivationHandler for Deactivated {
    fn deactivate_accessibility(&mut self) {}
}

#[cfg(target_os = "linux")]
type Platform = accesskit_unix::Adapter;
#[cfg(target_os = "windows")]
type Platform = accesskit_windows::SubclassingAdapter;
#[cfg(target_os = "macos")]
type Platform = accesskit_macos::SubclassingAdapter;

struct Attached {
    /// `None` until the system has made the window.
    adapter: Option<Platform>,
    latest: Latest,
}

thread_local! {
    static ADAPTERS: RefCell<HashMap<window::Id, Attached>> = RefCell::new(HashMap::new());
}

#[cfg(target_os = "linux")]
fn platform(_: &dyn window::Window, latest: Latest, actions: Actions) -> Option<Platform> {
    Some(accesskit_unix::Adapter::new(latest, actions, Deactivated))
}

#[cfg(target_os = "windows")]
fn platform(handle: &dyn window::Window, latest: Latest, actions: Actions) -> Option<Platform> {
    use window::raw_window_handle::RawWindowHandle;
    let RawWindowHandle::Win32(win32) = handle.window_handle().ok()?.as_raw() else {
        return None;
    };
    let hwnd = accesskit_windows::HWND(win32.hwnd.get() as *mut std::ffi::c_void);
    Some(accesskit_windows::SubclassingAdapter::new(
        hwnd, latest, actions,
    ))
}

#[cfg(target_os = "macos")]
fn platform(handle: &dyn window::Window, latest: Latest, actions: Actions) -> Option<Platform> {
    use window::raw_window_handle::RawWindowHandle;
    let RawWindowHandle::AppKit(appkit) = handle.window_handle().ok()?.as_raw() else {
        return None;
    };
    // SAFETY: `ns_view` is the content view of the live window `handle` stands for; this runs
    // inside `window::run` on the event-loop (main) thread, which owns the view.
    Some(unsafe {
        accesskit_macos::SubclassingAdapter::new(appkit.ns_view.as_ptr(), latest, actions)
    })
}

/// Keeps `tree` for window `id`, which the system is about to make: a repaint before
/// [`attach`] replaces it.
pub(crate) fn expect(id: window::Id, tree: TreeUpdate) {
    let latest = Latest(Arc::new(Mutex::new(tree)));
    ADAPTERS.with_borrow_mut(|adapters| {
        adapters.insert(
            id,
            Attached {
                adapter: None,
                latest,
            },
        )
    });
}

/// Attaches the adapter of the window `id` that [`expect`] named, before it is first shown, with
/// its newest tree; runs inside `window::run`, on the event-loop thread.
pub(crate) fn attach(handle: &dyn window::Window, id: window::Id, shared: Arc<Shared>) {
    let latest =
        ADAPTERS.with_borrow(|adapters| adapters.get(&id).map(|attached| attached.latest.clone()));
    let Some(latest) = latest else {
        return;
    };
    let adapter = platform(handle, latest, Actions { shared, window: id });
    ADAPTERS.with_borrow_mut(|adapters| {
        if let Some(attached) = adapters.get_mut(&id) {
            attached.adapter = adapter;
        }
    });
}

/// [`attach`] for a layer-shell surface, which has no window handle; AT-SPI needs none.
#[cfg(target_os = "linux")]
pub(crate) fn attach_surface(id: window::Id, tree: TreeUpdate, shared: Arc<Shared>) {
    let latest = Latest(Arc::new(Mutex::new(tree)));
    let actions = Actions { shared, window: id };
    let adapter = accesskit_unix::Adapter::new(latest.clone(), actions, Deactivated);
    ADAPTERS.with_borrow_mut(|adapters| {
        adapters.insert(
            id,
            Attached {
                adapter: Some(adapter),
                latest,
            },
        )
    });
}

// HUD trees put the window first, followed by primary and secondary buttons.
// Keep a complete snapshot for a reader activating between progress steps.
fn card_update(latest: &mut TreeUpdate, mut tree: TreeUpdate) -> TreeUpdate {
    if tree.nodes.len() > 1 && latest.nodes.get(1..) == tree.nodes.get(1..) {
        tree.nodes.truncate(1);
        latest.nodes[0].clone_from(&tree.nodes[0]);
    } else {
        tree.clone_into(latest);
    }
    tree
}

pub(crate) fn update_card(id: window::Id, tree: TreeUpdate) {
    publish(id, tree, card_update);
}

/// Serves the repainted tree of window `id`, if an assistive technology listens.
pub(crate) fn update(id: window::Id, tree: TreeUpdate) {
    publish(id, tree, |latest, tree| {
        tree.clone_into(latest);
        tree
    });
}

fn publish(
    id: window::Id,
    tree: TreeUpdate,
    snapshot: fn(&mut TreeUpdate, TreeUpdate) -> TreeUpdate,
) {
    #[cfg(not(target_os = "linux"))]
    let mut raised = None;
    ADAPTERS.with_borrow_mut(|adapters| {
        let Some(attached) = adapters.get_mut(&id) else {
            return;
        };
        let tree = snapshot(&mut attached.latest.0.lock().expect("tree"), tree);
        let Some(adapter) = &mut attached.adapter else {
            return;
        };
        #[cfg(target_os = "linux")]
        adapter.update_if_active(|| tree);
        #[cfg(not(target_os = "linux"))]
        {
            raised = adapter.update_if_active(|| tree);
        }
    });
    // Raised outside the borrow: an assistive technology may call back in while it reads them.
    #[cfg(not(target_os = "linux"))]
    if let Some(events) = raised {
        events.raise();
    }
}

/// Serves `tree` of the panel `id`, which has the keyboard: AT-SPI tells the focus of a window
/// only when it knows that; the other adapters learn it from the window.
pub(crate) fn update_focused(id: window::Id, tree: TreeUpdate) {
    window_focus(id, true);
    update(id, tree);
}

pub(crate) fn window_focus(id: window::Id, focused: bool) {
    #[cfg(not(target_os = "linux"))]
    let _ = (id, focused);
    #[cfg(target_os = "linux")]
    ADAPTERS.with_borrow_mut(|adapters| {
        if let Some(adapter) = adapters.get_mut(&id).and_then(|a| a.adapter.as_mut()) {
            adapter.update_window_focus_state(focused);
        }
    });
}

/// Drops the adapter of window `id`, before the window closes.
pub(crate) fn detach(id: window::Id) {
    ADAPTERS.with_borrow_mut(|adapters| adapters.remove(&id));
}

#[cfg(test)]
pub(crate) fn initial_tree(id: window::Id) -> Option<TreeUpdate> {
    ADAPTERS.with_borrow(|adapters| adapters.get(&id)?.latest.clone().request_initial_tree())
}

#[cfg(test)]
mod tests {
    use accesskit::{Action, NodeId, TreeId};

    use super::*;
    use crate::shell::Queued;

    #[test]
    fn progress_only_publishes_the_changed_root_but_keeps_a_complete_initial_tree() {
        let mut latest = crate::a11y::tree(&[], "Starting", false, None);
        let button = NodeId(1);
        latest.nodes[0].1.set_children(vec![button]);
        latest
            .nodes
            .push((button, accesskit::Node::new(accesskit::Role::Button)));
        let mut next = latest.clone();
        next.nodes[0].1.set_label("One of two");
        let delta = card_update(&mut latest, next.clone());
        assert_eq!(delta.nodes, next.nodes[..1]);
        assert_eq!(latest, next);
        next.nodes[1].1.set_label("Try again");
        assert_eq!(card_update(&mut latest, next.clone()), next);
    }

    /// A window that is repainted while the system makes it is read as it is painted last.
    #[test]
    fn a_repaint_before_the_window_is_made_is_the_first_tree_read() {
        let window = window::Id::unique();
        let titled = |title| crate::a11y::tree(&[], title, false, None);
        expect(window, titled("Areas and windows"));
        update(window, titled("About and diagnostics"));
        let mut latest = ADAPTERS.with_borrow(|adapters| adapters[&window].latest.clone());
        assert_eq!(
            latest.request_initial_tree(),
            Some(titled("About and diagnostics"))
        );
        detach(window);
    }

    /// An assistive technology's action leaves the adapter as a queued action of its window,
    /// for the daemon loop to map against the scene it painted.
    #[test]
    fn an_action_is_queued_with_its_window() {
        let shared = Shared::new();
        let window = window::Id::unique();
        let request = ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: NodeId(7),
            data: None,
        };
        Actions {
            shared: Arc::clone(&shared),
            window,
        }
        .do_action(request.clone());
        let queued: Vec<_> = shared.take_queue().into_iter().collect();
        assert!(
            matches!(queued.as_slice(), [Queued::Action(at, sent)] if *at == window && *sent == request),
            "{queued:?}"
        );
    }
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "needs a running AT-SPI bus and screen reader support"]
fn native_failure_announcements() {
    use tessera_ui::preferences::pages::notices::{Failure, failure_band};
    use tessera_ui::toolkit::{
        component::TextRef,
        id::{NodeId, Surface},
    };
    let mut client = tessera_ui_test_support::conformance::NoticeEvents::listen();
    let window = window::Id::unique();
    let empty = super::tree(&[], "Preferences", false, None);
    let latest = Latest(Arc::new(Mutex::new(empty.clone())));
    let mut adapter = Platform::new(
        latest,
        Actions {
            shared: Shared::new(),
            window,
        },
        Deactivated,
    );
    // The adapter invokes the factory only once AT-SPI has activated the tree.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut initial = Some(empty);
    while initial.is_some() {
        assert!(
            std::time::Instant::now() < deadline,
            "AT-SPI did not activate"
        );
        adapter.update_if_active(|| initial.take().unwrap());
        std::thread::yield_now();
    }
    for (reason, changed) in [
        ("Disk full", true),
        ("Disk full", false),
        ("Volume read only", true),
    ] {
        let band = failure_band(
            &NodeId::root(Surface::Preferences),
            &Failure {
                title: None,
                lines: vec![TextRef::verbatim(reason)],
                retry: TextRef::verbatim("Retry"),
            },
        );
        let update = super::tree(&super::tests::items(&[band]), "Preferences", false, None);
        adapter.update_if_active(|| update);
        client.wait_for_announcement(changed.then_some(reason));
    }
}
