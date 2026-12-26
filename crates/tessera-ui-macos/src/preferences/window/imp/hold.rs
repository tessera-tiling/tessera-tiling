// SPDX-License-Identifier: GPL-3.0-or-later
//! Both pointer and keyboard action changes arrive through the shell window.
use super::*;
use objc2_app_kit::{NSView, NSWindow};
thread_local! {
    static HELD: RefCell<Option<NodeId>> = const { RefCell::new(None) };
}

/// Does nothing while the window changes its content, which can move the focus too.
pub(crate) fn follow_undo(window: &NSWindow) {
    let Some(app) = APP.with_borrow(|app| app.clone()) else {
        return;
    };
    let Ok(controller) = app.controller.try_borrow() else {
        return;
    };
    let notice = controller.notices().toast();
    let node = notice
        .as_ref()
        .and_then(|t| t.children.first())
        .or_else(|| {
            controller
                .page()?
                .tree()
                .nodes()
                .find(|n| n.kind == tessera_ui::toolkit::component::NodeKind::Toast)?
                .children
                .first()
        });
    let Some(node) = node else {
        HELD.with_borrow_mut(|id| *id = None);
        return;
    };
    let Some(view) = PREFS.with(|prefs| {
        let prefs = prefs.try_borrow().ok()?;
        let prefs = prefs.as_ref()?;
        prefs.toast.action(&node.id).or_else(|| {
            let mounted = prefs.mounted.try_borrow().ok()?;
            mounted.as_ref()?.view.view(&node.id)
        })
    }) else {
        return;
    };
    let point = view.convertPoint_fromView(window.mouseLocationOutsideOfEventStream(), None);
    let over = view.mouse_inRect(point, view.bounds());
    let focused = window.firstResponder().is_some_and(|r| {
        r.downcast_ref::<NSView>()
            .is_some_and(|v| v.isDescendantOf(&view))
    });
    let held = over || focused;
    let next = held.then(|| node.id.clone());
    if HELD.with_borrow_mut(|id| std::mem::replace(id, next.clone())) != next {
        let input = controller.hold_action(&node.id, held);
        drop(controller);
        if let Some(input) = input {
            app.post(input);
        }
    }
}
