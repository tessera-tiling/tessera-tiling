// SPDX-License-Identifier: GPL-3.0-or-later
//! Opening a dialog over its parent: its footer anchored at the foot and its buttons on one line.

use super::*;
use tessera_ui::toolkit::component::Look;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::{child_form, container_form};

/// The identifier the peer gives the column of a surface whose footer the core holds at its
/// foot: [`open_dialog`] takes that footer out of the column and stands it at the foot of
/// the sheet, below the area that scrolls.
pub const FOOTER_COLUMN: &str = "tessera.preferences.footer-column";

/// The footer the core holds at the foot of a surface, out of the column that scrolls: the
/// view of the footer and the room it takes below the column (its own height and the
/// padding the core declares under it).
pub(super) fn anchored_footer(
    content: &NSView,
    column: &NSStackView,
    layout: &LayoutSpec,
) -> Option<(Retained<NSView>, f64)> {
    if column.identifier().map(|id| id.to_string()).as_deref() != Some(FOOTER_COLUMN) {
        return None;
    }
    let footer = column.arrangedSubviews().lastObject()?;
    let height = footer.fittingSize().height;
    column.removeView(&footer);
    // The padding the core declares around the surface is the footer's below it.
    let pad = container_form(layout, Look::Plain, false, &DrawnValues::DEFAULT)
        .pad_name
        .map_or(0.0, |pad| f64::from(AppKitTable.spacing(pad)));
    content.addSubview(&footer);
    footer.setTranslatesAutoresizingMaskIntoConstraints(false);
    activate(&[
        footer
            .leadingAnchor()
            .constraintEqualToAnchor_constant(&content.leadingAnchor(), pad),
        footer
            .trailingAnchor()
            .constraintEqualToAnchor_constant(&content.trailingAnchor(), -pad),
        footer
            .bottomAnchor()
            .constraintEqualToAnchor_constant(&content.bottomAnchor(), -pad),
    ]);
    // The column keeps no padding of its own below its last part: the footer's is the
    // surface's now.
    let mut insets = column.edgeInsets();
    insets.bottom = 0.0;
    column.setEdgeInsets(insets);
    Some((footer, height + pad))
}

/// Puts the column `stack` of `content` in an area that scrolls, over the footer the core holds
/// at the foot of the surface, when it holds one: the footer stands `gap` under the area.
fn scroll_above_footer(
    content: &NSView,
    stack: &NSStackView,
    layout: &LayoutSpec,
    gap: f64,
) -> Option<(Retained<NSView>, f64)> {
    // The footer the core holds at the foot of the surface stands out of the column
    // that scrolls, with the padding the core declares under it.
    let anchored = anchored_footer(content, stack, layout);
    stack.removeFromSuperview();
    let document = crate::preferences::widgets::scroll::page_view(content.mtm());
    super::super::pin_all(stack, &document);
    let scroll = crate::preferences::widgets::scroll::scroll_view(&document, content.mtm());
    match &anchored {
        // The area that scrolls ends above the footer.
        Some((footer, _)) => {
            content.addSubview(&scroll);
            scroll.setTranslatesAutoresizingMaskIntoConstraints(false);
            activate(&[
                scroll
                    .topAnchor()
                    .constraintEqualToAnchor(&content.topAnchor()),
                scroll
                    .leadingAnchor()
                    .constraintEqualToAnchor(&content.leadingAnchor()),
                scroll
                    .trailingAnchor()
                    .constraintEqualToAnchor(&content.trailingAnchor()),
                scroll
                    .bottomAnchor()
                    .constraintEqualToAnchor_constant(&footer.topAnchor(), -gap),
            ]);
            // The area that scrolls takes the room that is left, and the footer keeps its height.
            let tall = scroll
                .heightAnchor()
                .constraintGreaterThanOrEqualToAnchor(&content.heightAnchor());
            tall.setPriority(objc2_app_kit::NSLayoutPriorityDefaultLow - 1.0);
            tall.setActive(true);
        }
        None => super::super::pin_all(&scroll, content),
    }
    anchored
}

/// Gives `window` the height of its content, at most `room` and as wide as it: what does not fit
/// scrolls over the footer the core holds at the foot.
pub fn fit_over_footer(window: &NSWindow, layout: &LayoutSpec, room: CGSize) {
    let Some(content) = window.contentView() else {
        return;
    };
    let Some(stack) = content
        .subviews()
        .iter()
        .find_map(|view| view.downcast::<NSStackView>().ok())
    else {
        return;
    };
    window.setContentSize(room);
    content.layoutSubtreeIfNeeded();
    let height = stack.fittingSize().height.ceil().min(room.height);
    // The footer stands as far from the content as the parts of the content from each other.
    let gap = layout
        .gap
        .map_or(0.0, |gap| f64::from(AppKitTable.spacing(gap)));
    scroll_above_footer(&content, &stack, layout, gap);
    window.setContentSize(CGSize::new(room.width, height));
}

/// Opens `dialog` as a sheet of `parent` (alone, key and in front, when it has none), at the
/// content size `layout` declares by name, kept inside the room of the output that holds
/// `parent`; a side the node leaves open follows the content.
pub fn open_dialog(dialog: &NSWindow, parent: Option<&NSWindow>, layout: &LayoutSpec) {
    if let Some(end) = container_form(layout, Look::Plain, false, &DrawnValues::DEFAULT).buttons {
        // The column is the content itself or the one view the content pads.
        let content = dialog.contentView();
        let column = content.iter().find_map(|content| {
            content
                .downcast_ref::<NSStackView>()
                .map(|s| s.retain())
                .or_else(|| {
                    content
                        .subviews()
                        .iter()
                        .find_map(|view| view.downcast::<NSStackView>().ok())
                })
        });
        if let Some(column) = column {
            buttons_on_one_line(&column, end);
            // The last arranged view now holds the two question actions.
            if child_form(layout, false).scrolls {
                column.setIdentifier(Some(&objc2_foundation::NSString::from_str(FOOTER_COLUMN)));
            }
        }
    }
    let area = crate::peers::owner_area(parent);
    let room = dialog::sheet_room(parent.filter(|parent| *parent != dialog), area);
    // A board of cards wraps at the width it is given: the dialog takes its declared width
    // first, so the height it fits to is that of the wrapped cards.
    let width = dialog_size_within(layout, &AppKitTable, area).width;
    if width > 0
        && let Some(content) = dialog.contentView()
    {
        content
            .widthAnchor()
            .constraintEqualToConstant(f64::from(width))
            .setActive(true);
        content.layoutSubtreeIfNeeded();
    }
    let fit = dialog
        .contentView()
        .map_or(CGSize::ZERO, |content| content.fittingSize());
    let size = dialog_content_size_within(
        layout,
        &AppKitTable,
        Size {
            width: fit.width.ceil() as u32,
            height: fit.height.ceil() as u32,
        },
        room,
    );
    if (child_form(layout, false).scrolls || fit.height > f64::from(size.height))
        && let Some(content) = dialog.contentView()
        && let Some(stack) = content
            .subviews()
            .iter()
            .find_map(|view| view.downcast::<NSStackView>().ok())
    {
        let anchored = scroll_above_footer(&content, &stack, layout, 0.0);
        if let Some(content) = content.downcast_ref::<DialogContent>() {
            content.follow(
                dialog,
                &stack,
                *layout,
                room,
                anchored.map_or(0.0, |(_, below)| below),
            );
        }
    }
    if width == 0
        && let Some(content) = dialog.contentView()
    {
        content
            .widthAnchor()
            .constraintEqualToConstant(f64::from(size.width))
            .setActive(true);
    }
    dialog.setContentSize(CGSize::new(f64::from(size.width), f64::from(size.height)));
    match parent.filter(|parent| *parent != dialog) {
        Some(parent) if dialog.sheetParent().is_none() => {
            parent.beginSheet_completionHandler(dialog, None);
        }
        Some(_) => {}
        None => {
            dialog.makeKeyAndOrderFront(None);
            sync_activation_policy(dialog.mtm(), None, None);
        }
    }
}

/// Puts the buttons of `column` on one line at its `end`, as a question's node declares
/// (`LayoutSpec::buttons`): in the tree's order, each as far from the one before as the column
/// placed it by the button's own `lead`. Buttons already on their line stay.
pub(super) fn buttons_on_one_line(column: &NSStackView, end: Align) {
    let views = column.arrangedSubviews();
    let buttons: Vec<_> = views
        .iter()
        .filter(|view| view.downcast_ref::<NSButton>().is_some())
        .collect();
    if buttons.len() < 2 {
        return;
    }
    let gravity = match end {
        Align::Start | Align::Stretch => NSStackViewGravity::Leading,
        Align::Center => NSStackViewGravity::Center,
        Align::End => NSStackViewGravity::Trailing,
    };
    let row = crate::preferences::widgets::stack::stack(
        column.mtm(),
        crate::preferences::widgets::stack::Axis::Horizontal,
        0.0,
    );
    // The gaps are read while every button is still in the column: AppKit throws on the
    // spacing of a view that left it.
    let spaces: Vec<f64> = buttons
        .iter()
        .map(|button| {
            let at = views.iter().position(|view| view == *button).unwrap_or(0);
            let Some(previous) = at.checked_sub(1).map(|i| views.objectAtIndex(i)) else {
                return 0.0;
            };
            let custom = column.customSpacingAfterView(&previous);
            if custom == NSStackViewSpacingUseDefault {
                column.spacing()
            } else {
                custom
            }
        })
        .collect();
    for (index, button) in buttons.iter().enumerate() {
        column.removeView(button);
        row.addView_inGravity(button, gravity);
        if index > 0 {
            row.setCustomSpacing_afterView(spaces[index], &buttons[index - 1]);
        }
    }
    column.addArrangedSubview(&row);
    // The row stands inside the insets of the column (the node's padding), as its text does.
    let insets = column.edgeInsets();
    row.widthAnchor()
        .constraintEqualToAnchor_constant(&column.widthAnchor(), -(insets.left + insets.right))
        .setActive(true);
}
