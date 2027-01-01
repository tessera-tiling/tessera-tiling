// SPDX-License-Identifier: GPL-3.0-or-later
//! The page frame, requested focus, and active shortcut recorder.

use super::*;

impl PreferencesWindow {
    pub(crate) fn page(
        &self,
        context: &mut ViewContext<Self>,
        tree: Option<&TreeNode>,
        localizer: &Localizer,
        pane: Option<u32>,
    ) -> View {
        let compact = pane.is_none();
        let Some(tree) = tree else {
            return StackPanel::new().into();
        };
        let drawn = DrawnValues::for_design(Design::Windows);
        let foot = f64::from(page_foot(tree));
        let room = crate::preferences::paint::page_room(self.width, pane, &drawn);
        let host = self.app.host();
        let focus_button = if let Some(target) = host.focused().and_then(|id| tree.focus_target(id))
        {
            let seq = host.focus_seq();
            if self.pending.page_armed.get() != seq {
                self.pending.page_armed.set(seq);
                let _ = context.sender().send(Message::FocusPage(seq));
            }
            Some((target, &self.page_item))
        } else {
            None
        };
        drop(host);
        // The page tree heads itself with its title; the window adds none.
        let children = vec![KeyedView::new(
            "controls",
            render_with_focus(
                tree,
                localizer,
                context,
                (compact, room),
                None,
                focus_button,
                self.typed.as_ref(),
            ),
        )];
        let side = f64::from(if compact {
            drawn.page_padding_compact
        } else {
            drawn.page_padding
        });
        let block = f64::from(drawn.page_padding_block);
        let scroll = ScrollViewer::new().content(
            Border::new()
                .padding(Thickness::new(
                    side,
                    if compact {
                        f64::from(drawn.page_compact_top)
                    } else {
                        block
                    },
                    side,
                    foot,
                ))
                .content(
                    StackPanel::new()
                        .spacing(f64::from(drawn.page_gap))
                        .keyed_children(children),
                ),
        );
        let view: View = Grid::new()
            .keyed_children([KeyedView::new(self.app.shown().id(), scroll)])
            .into();
        let page = Border::new().content(view);
        let Some(id) = recording_recorder(tree) else {
            super::shell_chord::uninstall();
            return page.into();
        };
        super::shell_chord::install(
            self.completion.clone(),
            std::sync::Arc::clone(&self.shell_key),
        );
        let shell_key = std::sync::Arc::clone(&self.shell_key);
        let step = |pressed: bool| {
            let id = id.clone();
            let capture = Rc::clone(&self.recording);
            let sender = context.sender();
            let pending = Rc::clone(&self.pending);
            let shell_key = std::sync::Arc::clone(&shell_key);
            move |info: KeyEventInfo| {
                if shell_key.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    return true;
                }
                let event = key_event(&info, pressed);
                let transition = capture.borrow_mut().step(&id, &event);
                let leave = matches!(
                    transition,
                    tessera_ui::toolkit::recorder::CaptureTransition::Left
                );
                let keep = transition.keeps_press();
                if sender.send(Message::RecorderStep(
                    id.clone(),
                    report_of(transition, &event),
                )) && leave
                {
                    pending.focus_search.set(true);
                }
                keep
            }
        };
        page.on_preview_key_down(RoutedCallback::new(step(true)))
            .on_key_up(RoutedCallback::new(step(false)))
            .into()
    }
}
