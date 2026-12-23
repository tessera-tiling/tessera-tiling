// SPDX-License-Identifier: GPL-3.0-or-later
//! One step of a window on its way to its saved place.
use super::*;

impl App {
    /// The tiled window `window` swaps with to take position `order` of its area, the
    /// last one when the area has fewer; `None` when `window` already holds it.
    fn slot_holder(&self, window: WindowId, order: u16) -> Option<WindowId> {
        let observed = self.state.windows.get(&window)?;
        let workspace = observed
            .observed
            .membership
            .workspace_or(self.state.workspace);
        let tiled: Vec<WindowId> =
            self.state
                .area_members(workspace, observed.output())
                .into_iter()
                .filter(|id| {
                    self.state.windows.get(id).is_some_and(|window| {
                        !window.is_floating() && window.placement().is_tiled()
                    })
                })
                .collect();
        let holder = *tiled.get(usize::from(order)).or(tiled.last())?;
        (holder != window).then_some(holder)
    }

    /// Sends one placement step; the error is the message id of the reason it failed.
    pub(super) fn place(&mut self, window: WindowId, step: &PlacementStep) -> Result<(), String> {
        self.monitors.exclude(window);
        let unsupported = || {
            tessera_i18n::ids::ERROR_APP_COMMAND_UNSUPPORTED
                .as_str()
                .to_owned()
        };
        let command = match *step {
            PlacementStep::MoveToOutput(output) => Command::MoveWindowToOutput { window, output },
            PlacementStep::MoveToWorkspace(workspace) => {
                Command::MoveWindowToWorkspace { window, workspace }
            }
            PlacementStep::SetFloating(floating) => Command::SetWindowFloating { window, floating },
            PlacementStep::SlotOrder(order) => match self.slot_holder(window, order) {
                Some(right) => Command::SwapWindows {
                    left: window,
                    right,
                },
                None => return Ok(()),
            },
            PlacementStep::SetState(wanted) => {
                let observed = self.state.windows.get(&window).ok_or_else(unsupported)?;
                // No command maximizes or fullscreens a window.
                if wanted.platform_state_differs(observed) {
                    return Err(unsupported());
                }
                Command::SetWindowSticky {
                    window,
                    sticky: wanted.sticky,
                }
            }
            PlacementStep::Frame(target) => {
                self.record_move(window);
                let sent = match self
                    .backend
                    .geometry_submit()
                    .and_then(|facet| facet.submit(window, target))
                {
                    Ok(()) => true,
                    Err(BackendError::UnsupportedOperation { .. }) => self
                        .backend
                        .geometry_request()
                        .and_then(|facet| facet.request(window, target))
                        .is_ok(),
                    Err(_) => false,
                };
                return if sent { Ok(()) } else { Err(unsupported()) };
            }
        };
        self.execute(command)
            .map_err(|error| error.message_id().as_str().to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn put_windows_back_remembers_a_saved_session_move() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("tessera.yml");
        std::fs::write(&config, "tiling-enabled: false\n").unwrap();
        let factory = Box::leak(Box::new(tessera_app_test_support::harness::Factory(
            Default::default(),
        )));
        let mut app = crate::wiring::session_helpers::scripted_session(config, factory);
        let id = WindowId::new(1);
        let first = app.state.window(id).unwrap().observed.frame;
        assert!(app.state.window(id).unwrap().model.initial.is_none());
        app.place(
            id,
            &PlacementStep::Frame(tessera_app_test_support::harness::OFF_PLAN_FRAME),
        )
        .unwrap();
        assert_eq!(
            app.state.window(id).unwrap().model.initial.map(|v| v.frame),
            first
        );
    }
}

mod card;
#[cfg(test)]
mod working_set;
