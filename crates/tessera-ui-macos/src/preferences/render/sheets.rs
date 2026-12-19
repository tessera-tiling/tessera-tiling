// SPDX-License-Identifier: GPL-3.0-or-later
//! The dialogs and sheets of a page: hanging a sheet, the rule editor, opening, settling, cancelling and closing a dialog.

use super::*;
use tessera_ui::toolkit::layout::child_form;

impl PageView {
    /// Keeps the floating part of the Areas page where its node says it hangs: `gap` above the
    /// bottom of the scroll area, `sides` in from both its sides.
    pub(super) fn hang(&mut self) {
        let Some(over) = self.over.clone() else {
            return;
        };
        let (Some(float), Some(floating)) = (&self.float, &self.floating) else {
            return;
        };
        let Some(bar) = float.factory().view_of(&self.page) else {
            return;
        };
        let drawn = (self.ctx.snapshot_provider)().drawn;
        let toast = floating
            .nodes()
            .find(|node| node.kind == NodeKind::Toast)
            .and_then(|node| {
                child_form(&node.layout, false)
                    .anchor
                    .zip(float.factory().view_of(&node.id))
            });
        over.layoutSubtreeIfNeeded();
        let lift = toast.map_or(0, |(anchor, view)| {
            // The notice floats over the pane of the window: that is the view that lays it out.
            // SAFETY: reading the superview of a view of the page, on the main thread.
            if let Some(host) = unsafe { view.superview() } {
                host.layoutSubtreeIfNeeded();
            }
            floated_reserve(
                anchor,
                view.frame().size.height.max(0.0).round() as u32,
                &drawn,
            )
        });
        let hung = floating
            .nodes()
            .find_map(|node| child_form(&node.layout, false).hang);
        let Some(Hang::Bottom { gap, sides }) = hung else {
            // No bar: the page ends above the notice, or at its own foot.
            reserve(&over, f64::from(lift));
            return;
        };
        let side = f64::from(AppKitTable.spacing(sides));
        let column = f64::from(AppKitTable.metric(Measure::PageColumnMaxWidth));
        NSLayoutConstraint::deactivateConstraints(&NSArray::from_retained_slice(&self.hung));
        self.hung = vec![
            bar.bottomAnchor().constraintEqualToAnchor_constant(
                &over.bottomAnchor(),
                -(f64::from(AppKitTable.spacing(gap)) + f64::from(lift)),
            ),
            bar.leadingAnchor()
                .constraintGreaterThanOrEqualToAnchor_constant(&over.leadingAnchor(), side),
            bar.trailingAnchor()
                .constraintLessThanOrEqualToAnchor_constant(&over.trailingAnchor(), -side),
            bar.centerXAnchor()
                .constraintEqualToAnchor(&over.centerXAnchor()),
            bar.widthAnchor()
                .constraintLessThanOrEqualToConstant(column),
            // Fills the column, and gives way to the sides on a window narrower than it.
            {
                let fill = bar.widthAnchor().constraintEqualToConstant(column);
                fill.setPriority(NSLayoutPriorityDefaultHigh);
                fill
            },
        ];
        NSLayoutConstraint::activateConstraints(&NSArray::from_retained_slice(&self.hung));
        // The bar covers the foot of what scrolls under it: the page ends lower by the room the
        // core says it takes, so the last row scrolls clear of it.
        over.layoutSubtreeIfNeeded();
        let height = bar.frame().size.height.max(0.0).round() as u32;
        reserve(
            &over,
            f64::from(
                hung_reserve(Hang::Bottom { gap, sides }, height, &AppKitTable)
                    .saturating_add(lift),
            ),
        );
    }

    /// The Rules editor sheet follows the dialog the page holds: a sheet of the window, as wide
    /// and no shorter than the node of the core declares. Realizing the tree closes it again.
    pub(super) fn follow_editor(&mut self, dialog: Option<&Tree>) {
        let open = dialog.is_some();
        if open == self.editor_open {
            return;
        }
        let Some(dialog) = dialog else {
            self.editor_open = false;
            return;
        };
        let node = dialog.root();
        let id = node.id.clone();
        let Some(sheet) = self.body.factory().peers().iter().find_map(|record| {
            if record.id != id {
                return None;
            }
            record
                .object
                .as_ref()?
                .downcast_ref::<NSWindow>()
                .map(|window| window.retain())
        }) else {
            return;
        };
        // A page not mounted yet has no window: the sheet opens with the next render.
        let Some(parent) = self.window() else { return };
        self.editor_open = true;
        let attached = dialogs::behavior(node).is_some_and(|behavior| behavior.attached_to_owner);
        let layout = tessera_ui::toolkit::layout::sheet_layout(
            &node.layout,
            &(self.ctx.snapshot_provider)().drawn,
        );
        crate::preferences::widgets::open_dialog(&sheet, attached.then_some(&*parent), &layout);
        if let Some(view) = dialogs::initial_focus(&id).and_then(|focus| self.view(&focus)) {
            crate::preferences::widgets::focus_view(&view);
        }
    }

    /// The sheet follows the recording the core holds: one opens when it starts and ends when it
    /// stops.
    pub(super) fn settle_dialog(&mut self, tree: &Tree) {
        let Some((cmd, name)) = recording_of(tree.root()) else {
            self.close_dialog();
            self.recording.borrow_mut().take();
            return;
        };
        if self
            .sheet
            .as_ref()
            .is_some_and(|sheet| sheet.cmd == cmd && sheet.window.isVisible())
        {
            return;
        }
        self.close_dialog();
        self.open_dialog(cmd, name);
    }

    pub(super) fn open_dialog(&mut self, cmd: String, name: TextRef) {
        let Some(parent) = self.window() else {
            // Without a window the recording ends as if the reader had cancelled it.
            self.cancel(&cmd);
            return;
        };
        let question = dialogs::question_id(&dialogs::window_id(), "shortcuts-change");
        let recorder = question.child("recorder");
        let cancel = question.child(dialogs::CANCEL_KEY);
        let root = TreeNode::new(question, NodeKind::Question)
            .with_text(name.clone())
            .with_level(Level::Info)
            .with_layout(LayoutSpec {
                title_gap: LayoutSpec::of(NodeKind::Question).title_gap,
                pad: LayoutSpec::of(NodeKind::Question).pad,
                buttons: LayoutSpec::of(NodeKind::Question).buttons,
                // A question uses the plain sheet width.
                size: SizeRule::Metric(Measure::FormDialogWidth),
                ..LayoutSpec::of(NodeKind::Dialog)
            })
            .with_child(
                TreeNode::new(recorder.clone(), NodeKind::ShortcutRecorder)
                    .with_text(TextRef::new(
                        tessera_i18n::ids::UI_SHORTCUTS_RECORDING_PROMPT,
                    ))
                    .with_accessible_name(
                        TextRef::new(tessera_i18n::ids::UI_SHORTCUT_CHANGE_FOR)
                            .arg("action", TextArg::Text(name.clone())),
                    )
                    .with_subject(name.clone())
                    .with_recording(true),
            )
            .with_child(
                TreeNode::new(cancel, NodeKind::Button)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_SHORTCUT_CANCEL))
                    .with_accessible_name(
                        TextRef::new(tessera_i18n::ids::UI_SHORTCUT_CANCEL_FOR)
                            .arg("action", TextArg::Text(name)),
                    ),
            );
        let mut window = TreeNode::new(dialogs::window_id(), NodeKind::Group);
        window.children.push(root.clone());
        let tree = Tree::new(window).expect("the sheet is nested under the window");
        *self.recording.borrow_mut() = Some(cmd.clone());
        let factory = AppKitFactory::new(
            self.mtm,
            Arc::new(tessera_ui::UnsupportedOpener),
            Rc::clone(&self.events),
        )
        .with_localizer(self.ctx.spoken())
        .with_escape(Rc::clone(&self.escape));
        let mut body = Realizer::new(factory);
        self.realizing.set(true);
        let drawn = (self.ctx.snapshot_provider)().drawn;
        body.realize(&tree, &drawn, &self.ctx.spoken(), Placement::Containers)
            .expect("the containers of AppKit need no frame");
        self.realizing.set(false);
        let Some(window) = sheet_of(&body) else {
            self.cancel(&cmd);
            return;
        };
        let field = body.factory().view_of(&recorder);
        self.sheet = Some(Sheet {
            cmd,
            _body: body,
            window: window.clone(),
        });
        let attached = dialogs::behavior(&root).is_some_and(|behavior| behavior.attached_to_owner);
        let layout = tessera_ui::toolkit::layout::sheet_layout(&root.layout, &drawn);
        crate::preferences::widgets::open_dialog(&window, attached.then_some(&*parent), &layout);
        // The recording the core already holds takes its keys on the field of this sheet.
        if let Some(field) = field {
            begin_capture(&field);
            focus_in(&field);
        }
    }

    /// The row's own cancel, as a press of the reader would send it.
    pub(super) fn cancel(&self, cmd: &str) {
        (self.post)(WindowInput::Edit(
            row_id(&shortcuts_page(&content_id()), cmd)
                .child("controls")
                .child("cancel"),
            Edit::Press,
        ));
    }

    /// The sheet was closed or answered: its window ends, and a recording it still held is
    /// cancelled the way the row's own button would.
    pub(super) fn close_dialog(&mut self) {
        let Some(sheet) = &self.sheet else { return };
        if !sheet.window.isVisible() {
            return;
        }
        let cmd = sheet.cmd.clone();
        if let Some(parent) = sheet.window.sheetParent() {
            parent.endSheet(&sheet.window);
        }
        sheet.window.orderOut(None);
        if self.recording.borrow().as_deref() == Some(&cmd) {
            self.cancel(&cmd);
        }
    }

    /// Ends every sheet the page holds, for a page that goes.
    pub(crate) fn end_sheets(&mut self) {
        self.recording.borrow_mut().take();
        if let Some(sheet) = self.sheet.take()
            && sheet.window.isVisible()
        {
            if let Some(parent) = sheet.window.sheetParent() {
                parent.endSheet(&sheet.window);
            }
            sheet.window.orderOut(None);
        }
    }
}
