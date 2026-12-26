// SPDX-License-Identifier: GPL-3.0-or-later
//! A separate surface keeps ordinary feedback from replacing Cancel.
use crate::{platform::LoopWaker, wiring::App};
use std::{
    sync::{Arc, mpsc},
    time::Duration,
};
use tessera_ui::{ApplicationHandle, HudSurface, tray::TrayAction, working_set::Card};

struct Visible {
    card: Card,
    surface: Box<dyn HudSurface>,
    events: mpsc::Receiver<TrayAction>,
}

impl Drop for Visible {
    fn drop(&mut self) {
        if let Some(input) = self.surface.input() {
            input.current().cancel();
        }
        self.surface.destroy();
    }
}

pub(super) struct WorkingSetSurface {
    waker: Option<LoopWaker>,
    visible: Option<Visible>,
}

impl WorkingSetSurface {
    pub(super) fn new(waker: Option<LoopWaker>) -> Self {
        Self {
            waker,
            visible: None,
        }
    }

    pub(super) fn dispatch(&mut self, app: &mut App) {
        if let Some(shown) = &self.visible
            && let Ok(TrayAction::SessionCard(event)) = shown.events.try_recv()
        {
            self.visible = None;
            app.card_input(event);
        }
    }

    pub(super) fn follow(&mut self, application: &ApplicationHandle, app: &App, exiting: bool) {
        let Some(card) = app.opening_card().filter(|_| !exiting) else {
            self.visible = None;
            return;
        };
        if self.visible.as_ref().is_some_and(|old| old.card == card) {
            return;
        }
        let Some(area) = app.hud_area() else { return };
        let presentation = card.presentation(self.visible.as_ref().map(|old| &old.card));
        let shown = self.visible.get_or_insert_with(|| {
            let surface = application.hud().create_hud(
                Duration::MAX,
                Arc::new(tessera_i18n::Localizer::with_locale(
                    app.localizer().locale(),
                )),
                app.drawn(),
            );
            let (tx, events) = mpsc::channel();
            let wake = self.waker.clone();
            if let Some(input) = surface.input() {
                input.bind(Arc::new(move |action| {
                    if tx.send(action).is_ok()
                        && let Some(waker) = &wake
                    {
                        waker.wake();
                    }
                }));
            }
            Visible {
                card: card.clone(),
                surface,
                events,
            }
        });
        shown.surface.place_within(area);
        shown.surface.show(&presentation);
        if let Some(window) = shown.surface.placement().window() {
            app.place_hud(window);
        }
        shown.card = card;
    }
}

#[cfg(test)]
pub(crate) fn assert_card_cancel(app: &mut App) {
    let adapter = tessera_app_test_support::RecordingAdapter::offering(&Default::default(), vec![]);
    let application = ApplicationHandle::from_runtime_with_clipboard(adapter);
    let mut panel = WorkingSetSurface::new(None);
    panel.follow(&application, app, false);
    let current = || {
        panel
            .visible
            .as_ref()
            .unwrap()
            .surface
            .input()
            .unwrap()
            .current()
    };
    let cancel = current();
    assert!(cancel.activate_button(0));
    panel.dispatch(app);
    assert!(!app.restore_in_progress());
    assert!(!cancel.activate_button(0));
    panel.follow(&application, app, false);
    let partial = panel.visible.as_ref().unwrap();
    assert!(
        partial
            .surface
            .input()
            .unwrap()
            .current()
            .activate_button(1)
    );
    panel.dispatch(app);
    assert!(app.opening_card().is_none());
}
