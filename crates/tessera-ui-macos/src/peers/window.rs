// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows and the surfaces that own one (dialog, question, sheet, secondary surface).

use objc2_app_kit::{
    NSBox, NSLayoutAttribute, NSLayoutPriorityRequired, NSStackViewGravity,
    NSUserInterfaceItemIdentification, NSView, NSViewController, NSWindowOrderingMode,
    NSWindowStyleMask,
};
use tessera_ui::preferences::pages::dialogs::{DialogBackground, DialogHeight};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::layout::{TranslationTable, WindowSpec, sidebar_width};
use tessera_ui::toolkit::names::Text;

use super::factory::AppKitFactory;
use super::native::{Built, Native, Slot};
use super::peer::AppKitPeer;
use super::query::visible_area;
use crate::peers::helpers::{child, container};
use crate::preferences::widgets::stack;
use crate::preferences::widgets::{self, Window};

/// The role a dialog's node names for one of its buttons.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum DialogButton {
    /// Enter presses it.
    Default,
    /// It deletes or turns something off.
    Destructive,
}

impl AppKitFactory {
    /// A window of its own around a stack, for a dialog or a secondary surface.
    pub(super) fn window_of(&mut self, node: &ResolvedNode, kind: NodeKind) -> AppKitPeer {
        let stack = stack::stack(self.mtm, stack::Axis::Vertical, 0.0);
        // The node's padding is the stack's own insets (`configure_stack`): the content view
        // adds none, or the dialog would be padded twice.
        let margin = container(node)
            .pad_name
            .map_or(0.0, |pad| f64::from(self.table.spacing(pad)));
        // The title of a question, a dialog or a sheet leads its stack. When the node puts its
        // buttons beside the title (`buttons_beside`), the title stands in a line of its own that
        // takes them at its end.
        let line = (kind != NodeKind::Question && child(node).buttons_beside)
            .then(|| stack::stack(self.mtm, stack::Axis::Horizontal, 0.0));
        let title = matches!(
            kind,
            NodeKind::Question | NodeKind::Dialog | NodeKind::Sheet
        )
        .then(|| {
            let label = widgets::label(self.mtm, "", false);
            // The title in the role and the weight the core declares for it.
            label.setFont(Some(&widgets::weighted_font(
                tessera_ui_tables::macos::font_size(child(node).text.unwrap_or(Text::Body)),
                u32::from(child(node).weight.css()),
            )));
            let first: &NSView = match &line {
                Some(line) => {
                    line.addView_inGravity(&label, NSStackViewGravity::Leading);
                    // The line stands inside the insets of the stack, as the groups under it.
                    line.setTranslatesAutoresizingMaskIntoConstraints(false);
                    stack.addArrangedSubview(line);
                    widgets::activate(&[
                        line.leadingAnchor()
                            .constraintEqualToAnchor_constant(&stack.leadingAnchor(), margin),
                        line.trailingAnchor()
                            .constraintEqualToAnchor_constant(&stack.trailingAnchor(), -margin),
                    ]);
                    line
                }
                None => {
                    stack.addArrangedSubview(&label);
                    &label
                }
            };
            if let Some(gap) = container(node).title_gap {
                stack.setCustomSpacing_afterView(f64::from(self.table.spacing(gap)), first);
            }
            label
        });
        let anchored_footer =
            tessera_ui::preferences::pages::dialogs::anchored_footer(&node.id).is_some();
        if anchored_footer {
            let spacer = widgets::view(self.mtm);
            stack.addArrangedSubview(&spacer);
            spacer.setContentHuggingPriority_forOrientation(
                1.0,
                objc2_app_kit::NSLayoutConstraintOrientation::Vertical,
            );
            // The core holds this footer at the foot of the surface, out of the column that
            // scrolls: `open_dialog` takes it there, with the padding the core declares.
            stack.setIdentifier(Some(&objc2_foundation::NSString::from_str(
                crate::preferences::widgets::FOOTER_COLUMN,
            )));
        }
        let content = widgets::DialogContent::new(self.mtm);
        if node
            .dialog
            .as_ref()
            .is_some_and(|behavior| behavior.background() == DialogBackground::Page)
        {
            let background = NSBox::new(self.mtm);
            widgets::style_surface(
                &background,
                Some(&widgets::page_color(&node.drawn)),
                None,
                None,
            );
            content.addSubview_positioned_relativeTo(
                &background,
                NSWindowOrderingMode::Below,
                None,
            );
            widgets::pin_all(&background, &content);
        }
        // A declared footer stays at the foot, with a flexible spacer above it. Otherwise
        // the stack hugs its content and leaves extra room at the foot.
        content.addSubview(&stack);
        stack.setTranslatesAutoresizingMaskIntoConstraints(false);
        let foot = stack
            .bottomAnchor()
            .constraintEqualToAnchor(&content.bottomAnchor());
        foot.setPriority(if anchored_footer {
            NSLayoutPriorityRequired - 1.0
        } else {
            1.0
        });
        widgets::activate(&[
            stack
                .topAnchor()
                .constraintEqualToAnchor(&content.topAnchor()),
            stack
                .leadingAnchor()
                .constraintEqualToAnchor(&content.leadingAnchor()),
            stack
                .trailingAnchor()
                .constraintEqualToAnchor(&content.trailingAnchor()),
            stack
                .bottomAnchor()
                .constraintLessThanOrEqualToAnchor(&content.bottomAnchor()),
            foot,
        ]);
        let fit = content.fittingSize();
        // The node declares how wide and how short the dialog opens, as names the table turns
        // into points when it opens over its owner, and how it acts as a window: the library
        // realizes it, decides none of it.
        let behavior = node.dialog.as_ref();
        // The least height is the one the behavior of the dialog carries.
        let mut declared = node.layout;
        if let Some(behavior) = behavior {
            declared.min_height = match behavior.height {
                DialogHeight::Least(least) => Some(least),
                DialogHeight::Content => None,
            };
        }
        let close = if kind == NodeKind::SecondarySurface {
            self.escape.clone()
        } else {
            None
        };
        let window = Window::new(
            self.mtm,
            "",
            (fit.width, fit.height),
            None,
            &content,
            move || {
                if let Some(handler) = &close {
                    handler();
                }
            },
        );
        if behavior.is_some_and(|behavior| behavior.background() == DialogBackground::Page) {
            window
                .native()
                .setBackgroundColor(Some(&widgets::page_color(&node.drawn)));
        }
        if behavior.is_some_and(|behavior| !behavior.resizable) {
            let native = window.native();
            native.setStyleMask(native.styleMask() - NSWindowStyleMask::Resizable);
        }
        let mut scene = self.scene.borrow_mut();
        if kind == NodeKind::Question
            && let Some(end) = container(node).buttons
        {
            scene.button_ends.insert(node.id.clone(), end);
            scene.button_lines.remove(&node.id);
        }
        if anchored_footer {
            scene.footer_spacers.insert(node.id.clone());
        }
        if line.is_some() {
            scene.title_lines.insert(node.id.clone());
        }
        if let Some(escape) = behavior.and_then(|behavior| behavior.escape.clone()) {
            scene.escapes.insert(escape, content.clone());
        }
        if let Some(enter) = node.default_button.clone() {
            scene.enters.insert(enter, content.clone());
        }
        // The roles the node names for its buttons, read when each button is realized.
        let roles = [
            (node.default_button.clone(), DialogButton::Default),
            (node.destructive_button.clone(), DialogButton::Destructive),
        ];
        for (button, role) in roles {
            if let Some(button) = button {
                scene.dialog_buttons.insert(button, role);
            }
        }
        drop(scene);
        // The title leads the stack: its children stand after it, in order.
        let slot = if title.is_some() {
            Slot::Titled(stack)
        } else {
            Slot::Stack(stack)
        };
        let built = Built {
            native: Native::Window {
                window,
                // The surface attaches to the window it sits over when the core declares it.
                sheet: behavior.is_some_and(|behavior| behavior.attached_to_owner),
                declared: Some(declared),
                title,
            },
            slot: Some(slot),
            owner: None,
        };
        self.peer(node, kind, built)
    }

    /// The window of the shell on the system split chrome: sized by [`WindowSpec::PREFERENCES`]
    /// (the width capped to the work area), with the sidebar column at its start and the
    /// detail column beside it, the sidebar as wide as the table says.
    pub(super) fn shell_window(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let spec = WindowSpec::PREFERENCES;
        let column = |mtm| {
            let stack = stack::stack(mtm, stack::Axis::Vertical, 0.0);
            let content = widgets::view(mtm);
            content.addSubview(&stack);
            stack.setTranslatesAutoresizingMaskIntoConstraints(false);
            widgets::activate(&[
                stack
                    .bottomAnchor()
                    .constraintEqualToAnchor(&content.bottomAnchor()),
                stack
                    .leadingAnchor()
                    .constraintEqualToAnchor(&content.leadingAnchor()),
                stack
                    .trailingAnchor()
                    .constraintEqualToAnchor(&content.trailingAnchor()),
            ]);
            let controller = NSViewController::new(mtm);
            controller.setView(&content);
            (stack, controller)
        };
        let (sidebar, sidebar_controller) = column(self.mtm);
        sidebar.setAlignment(NSLayoutAttribute::Width);
        let (detail, detail_controller) = column(self.mtm);
        let window = Window::split(
            self.mtm,
            false,
            "",
            (
                crate::preferences::window::fixed_width(self.mtm),
                f64::from(spec.height()),
            ),
            f64::from(spec.fit_min_height(visible_area(self.mtm))),
            (
                &sidebar_controller,
                f64::from(sidebar_width(&node.layout, &self.table, 0, 0)),
            ),
            &detail_controller,
            || {},
            *node.drawn,
        );
        // The header is a strip across both columns at the top of the layout area; the columns
        // start below it, a header gap lower.
        let header = stack::stack(self.mtm, stack::Axis::Vertical, 0.0);
        header.setAlignment(NSLayoutAttribute::Width);
        if let Some(root) = window.native().contentView() {
            root.addSubview(&header);
            let top = root.safeAreaLayoutGuide().topAnchor();
            widgets::activate(&[
                header.topAnchor().constraintEqualToAnchor(&top),
                header
                    .leadingAnchor()
                    .constraintEqualToAnchor(&root.leadingAnchor()),
                header
                    .trailingAnchor()
                    .constraintEqualToAnchor(&root.trailingAnchor()),
            ]);
            // As tall as the header nodes it holds, none when it holds none: the columns take
            // the rest of the window (past what the parts of a column hug at, under 250).
            let short = header.heightAnchor().constraintEqualToConstant(0.0);
            short.setPriority(objc2_app_kit::NSLayoutPriorityDefaultLow + 1.0);
            short.setActive(true);
            let gap = node
                .layout
                .header_gap
                .map_or(0.0, |name| f64::from(self.table.metric(name)));
            for column in [&sidebar, &detail] {
                column
                    .topAnchor()
                    .constraintEqualToAnchor_constant(&header.bottomAnchor(), gap)
                    .setActive(true);
            }
        }
        let built = Built {
            native: Native::Window {
                window,
                sheet: false,
                declared: None,
                title: None,
            },
            slot: Some(Slot::Split {
                sidebar,
                detail,
                header,
            }),
            owner: Some(Box::new((sidebar_controller, detail_controller))),
        };
        self.peer(node, NodeKind::Window, built)
    }
}
