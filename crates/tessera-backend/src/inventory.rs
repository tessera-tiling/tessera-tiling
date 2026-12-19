// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared window-inventory differ producing semantic [`BackendEvent`]s.

use std::collections::HashMap;

use tessera_core::layout::WindowId;

use crate::events::BackendEvent;
use crate::facets::WindowInfo;

/// Diffs two authoritative managed-window inventories into ordered [`BackendEvent`]s.
///
/// Disappearances are sorted by raw [`WindowId`] for deterministic emission. A sticky
/// window reports `All`, so a desktop switch does not emit a spurious
/// [`BackendEvent::WindowMetadataChanged`]; a change of membership does.
#[must_use]
pub fn inventory_events(
    previous: &HashMap<WindowId, WindowInfo>,
    current: &[WindowInfo],
) -> Vec<BackendEvent> {
    let mut events = Vec::new();
    let mut removed = previous
        .keys()
        .filter(|id| !current.iter().any(|info| info.window == **id))
        .copied()
        .collect::<Vec<_>>();
    removed.sort_by_key(|id| id.raw());
    events.extend(removed.into_iter().map(BackendEvent::WindowDisappeared));
    for info in current {
        match previous.get(&info.window) {
            None => events.push(BackendEvent::WindowAppeared(info.window)),
            Some(before) => {
                if before.frame != info.frame {
                    events.push(BackendEvent::WindowFrameChanged {
                        window: info.window,
                        frame: info.frame,
                    });
                }
                if before.state != info.state {
                    events.push(BackendEvent::WindowStateChanged {
                        window: info.window,
                        state: info.state,
                    });
                }
                if before.membership != info.membership || before.output != info.output {
                    events.push(BackendEvent::WindowMetadataChanged(info.window));
                }
            }
        }
    }
    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::facets::{OutputId, WindowState};
    use tessera_core::WorkspaceId;
    use tessera_core::geometry::Rect;
    use tessera_core::observed::WindowMembership;

    fn win(id: u64, x: i32, sticky: bool, ws: u32) -> WindowInfo {
        let frame = Rect::new(x, 0, 800, 600).expect("rect");
        WindowInfo {
            window: WindowId::new(id),
            frame,
            client: frame,
            extents: None,
            state: WindowState {
                iconic: tessera_core::observed::Observed::Known(false),
                fullscreen: tessera_core::observed::Observed::Known(false),
                maximized: tessera_core::observed::Observed::Known(false),
                modal: tessera_core::observed::Observed::Known(false),
                sticky: tessera_core::observed::Observed::Known(sticky),
                off_space: tessera_core::observed::Observed::Known(false),
                fixed_size: tessera_core::observed::Observed::Known(false),
            },
            membership: if sticky {
                WindowMembership::All
            } else {
                WindowMembership::One(WorkspaceId::new(ws))
            },
            output: Some(OutputId::new(1)),
        }
    }

    #[test]
    fn inventory_events_orders_disappearances_and_ignores_sticky_workspace_follows() {
        let w1 = win(1, 0, true, 0);
        let w2 = win(2, 0, false, 0);
        let w3 = win(3, 0, false, 0);
        let previous = HashMap::from([(w1.window, w1), (w2.window, w2), (w3.window, w3)]);

        // w2 and w3 disappear (emitted in id order 2 then 3); w1 stays sticky on workspace 1; w4 appears.
        let current = vec![win(1, 10, true, 1), win(4, 0, false, 1)];
        let events = inventory_events(&previous, &current);

        assert_eq!(
            events,
            vec![
                BackendEvent::WindowDisappeared(WindowId::new(2)),
                BackendEvent::WindowDisappeared(WindowId::new(3)),
                BackendEvent::WindowFrameChanged {
                    window: WindowId::new(1),
                    frame: Rect::new(10, 0, 800, 600).expect("rect"),
                },
                BackendEvent::WindowAppeared(WindowId::new(4)),
            ]
        );
    }
}
