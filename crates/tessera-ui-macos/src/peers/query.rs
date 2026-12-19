// SPDX-License-Identifier: GPL-3.0-or-later
//! Reads of the live window and view tree: visible area, owner area, focus.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{NSScreen, NSTextField, NSView, NSWindow};

/// The room a window can take on the screen: what a dialog is kept inside of. A host with no
/// screen leaves the dialog the size it declares.
pub(crate) fn visible_area(mtm: MainThreadMarker) -> tessera_ui::toolkit::layout::Size {
    use tessera_ui::toolkit::layout::Size;
    NSScreen::mainScreen(mtm).map_or(
        Size {
            width: u32::MAX,
            height: u32::MAX,
        },
        |screen| {
            let frame = screen.visibleFrame();
            Size {
                width: frame.size.width as u32,
                height: frame.size.height as u32,
            }
        },
    )
}

/// The work area of the output holding the owner, with the host's width when it reports one.
/// `None` when the owner is not on an output leaves the dialog at its declared size.
pub(crate) fn owner_area(owner: Option<&NSWindow>) -> Option<tessera_ui::toolkit::layout::Size> {
    use tessera_ui::toolkit::layout::Size;
    let owner = owner?;
    let frame = owner.screen()?.visibleFrame();
    let width = crate::preferences::window::work_area_width().map_or(frame.size.width, f64::from);
    Some(Size {
        width: width as u32,
        height: frame.size.height as u32,
    })
}

/// The editable text box of `view`, or the first one inside it.
pub(crate) fn editable_field(view: &NSView) -> Option<Retained<NSTextField>> {
    if let Some(field) = view.downcast_ref::<NSTextField>()
        && field.isEditable()
    {
        return Some(field.retain());
    }
    view.subviews()
        .iter()
        .find_map(|inner| editable_field(&inner))
}

/// Gives the keyboard focus to `view`, or to the first control inside it that takes it: the
/// node the state names may be a row, which holds its controls.
pub(crate) fn focus_in(view: &NSView) -> bool {
    if view.acceptsFirstResponder() {
        return view
            .window()
            .is_some_and(|window| window.makeFirstResponder(Some(view)));
    }
    view.subviews().iter().any(|inner| focus_in(&inner))
}

/// The focus primitive on the answer path, for tests: [`focus_in`] is the refresh-after-answer
/// return, and only tests name it.
pub fn focus_in_for_test(view: &NSView) -> bool {
    focus_in(view)
}
