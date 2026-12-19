// SPDX-License-Identifier: GPL-3.0-or-later
//! Pop-up buttons: adding and filling items, the pop-up itself, its fitted width and the selected index.

use super::*;
use tessera_ui::toolkit::layout::ChildHint;

/// Appends an item titled `title` to `popup`. Unlike `addItemWithTitle:`, which removes an
/// earlier item of the same title, every call adds one item, so an item's index stays the
/// index of the option it was made from.
pub(crate) fn add_item(popup: &NSPopUpButton, title: &str) {
    let item = NSMenuItem::new(MainThreadMarker::from(popup));
    item.setTitle(&NSString::from_str(title));
    popup.menu().expect("a pop-up has its menu").addItem(&item);
}

/// Replaces the items of `popup` by `options` and shows `selected`.
pub(crate) fn fill_popup(popup: &NSPopUpButton, options: &[String], selected: usize) {
    popup.removeAllItems();
    for option in options {
        add_item(popup, option);
    }
    popup.selectItemAtIndex(NSInteger::try_from(selected).unwrap_or(0));
}

/// A pop-up over `options` with `selected` chosen (none when `None`); `run` fires when
/// the user picks an item.
pub fn popup(
    mtm: MainThreadMarker,
    options: &[String],
    selected: Option<usize>,
    run: impl Fn() + 'static,
) -> Popup {
    let handler = action(mtm, run);
    let control = NSPopUpButton::initWithFrame_pullsDown(
        NSPopUpButton::alloc(mtm),
        CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(0.0, 0.0)),
        false,
    );
    for option in options {
        add_item(&control, option);
    }
    control.selectItemAtIndex(
        selected
            .and_then(|index| NSInteger::try_from(index).ok())
            .unwrap_or(-1),
    );
    // The pop-up gives way to its container before the window grows.
    control.setContentCompressionResistancePriority_forOrientation(
        1.0,
        NSLayoutConstraintOrientation::Horizontal,
    );
    release_hosted_width(&control);
    // SAFETY: as in [`push_button`]; `NSPopUpButton` is an `NSControl`.
    unsafe {
        control.setTarget(Some(AsRef::<AnyObject>::as_ref(&handler)));
        control.setAction(Some(sel!(perform:)));
    }
    Wired {
        control,
        _handler: handler,
    }
}

/// The name of the constraints [`fit_popup`] owns, so the next call replaces them.
pub(super) const POPUP_WIDTH: &str = "popup-width";

/// Sizes a choice pop-up as its node declares: never wider than its `size` (or
/// `max_width_name`) allows, held at the width of its widest option under that cap when it
/// `keeps_widest`, its title on its `lines` lines. A title cut at the tail is whole in
/// the tooltip.
// shortcut: the core declares no hint for the tooltip of a cut title, so the library keeps the
// rule; upgrade when the node names it.
pub(crate) fn fit_popup(popup: &NSPopUpButton, hint: ChildHint) {
    for old in popup.constraints().iter() {
        if old
            .identifier()
            .is_some_and(|name| name.to_string() == POPUP_WIDTH)
        {
            old.setActive(false);
        }
    }
    let cap = match hint.size {
        SizeRule::AtMost(cap) => Some(cap),
        _ => hint.max_width_name,
    }
    .map(|cap| f64::from(AppKitTable.metric(cap)));
    let scratch = NSPopUpButton::initWithFrame_pullsDown(
        NSPopUpButton::alloc(MainThreadMarker::from(popup)),
        CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(0.0, 0.0)),
        false,
    );
    let widest = popup.itemTitles().iter().fold(0.0_f64, |widest, title| {
        scratch.removeAllItems();
        add_item(&scratch, &title.to_string());
        widest.max(scratch.intrinsicContentSize().width)
    });
    let held = |width: f64,
                priority: f32,
                relation: fn(&NSPopUpButton, f64) -> Retained<NSLayoutConstraint>| {
        let constraint = relation(popup, width);
        constraint.setIdentifier(Some(&NSString::from_str(POPUP_WIDTH)));
        constraint.setPriority(priority);
        constraint.setActive(true);
    };
    // A cap above the widest title holds nothing back.
    if let Some(cap) = cap.filter(|cap| widest > *cap) {
        held(cap, NSLayoutPriorityRequired, |popup, width| {
            popup
                .widthAnchor()
                .constraintLessThanOrEqualToConstant(width)
        });
    }
    if hint.keeps_widest && widest > 0.0 {
        // Under the priority that resizes a window: a narrow card squeezes the pop-up before
        // the window grows, while a row with room keeps the full title.
        held(
            cap.map_or(widest, |cap| widest.min(cap)),
            NSLayoutPriorityWindowSizeStayPut - 1.0,
            |popup, width| {
                popup
                    .widthAnchor()
                    .constraintGreaterThanOrEqualToConstant(width)
            },
        );
    }
    popup.setToolTip(
        cap.filter(|cap| widest > *cap)
            .and_then(|_| popup.titleOfSelectedItem())
            .as_deref(),
    );
}

/// The index of the item the pop-up shows, or `None` when nothing is chosen.
pub fn selected_index(popup: &NSPopUpButton) -> Option<usize> {
    usize::try_from(popup.indexOfSelectedItem()).ok()
}
