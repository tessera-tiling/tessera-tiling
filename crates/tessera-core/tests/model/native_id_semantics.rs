// SPDX-License-Identifier: GPL-3.0-or-later
//! Identifier semantics that go through tessera-core code: `Session::window`
//! lookup.
//!
//! Derive-only checks (Eq, Hash, Ord, Clone, Debug on ids and snapshots) are
//! deliberately absent: they exercise `std`, not Tessera.

mod native_window_ids {
    use tessera_core::geometry::Rect;
    use tessera_core::layout::WindowId;
    use tessera_core::model::{OutputId, Session, WorkspaceId};
    use tessera_core::observed::{Window, WindowMembership};

    fn snapshot(id: WindowId, workspace: u32) -> Window {
        let mut w = Window::new(id, OutputId::new(0), WorkspaceId::new(workspace));
        w.observed.frame = Some(Rect::new(0, 0, 640, 480).expect("valid frame"));
        w.observed.client = Rect::new(0, 0, 640, 480);
        w
    }

    #[test]
    fn window_lookup_matches_exact_id_and_leaves_state_untouched() {
        let ids = [WindowId::new(10), WindowId::new(20), WindowId::new(30)];
        let state = {
            let mut fixture = Session::default();
            fixture.windows = [
                snapshot(ids[0], 0),
                snapshot(ids[1], 1),
                snapshot(ids[2], 0),
            ]
            .into_iter()
            .map(|w| (w.id(), w))
            .collect();
            fixture
        };
        let before = state.clone();

        assert_eq!(state.window(ids[0]).map(Window::id), Some(ids[0]));
        assert_eq!(
            state
                .window(ids[1])
                .map(|window| window.observed.membership.clone()),
            Some(WindowMembership::One(WorkspaceId::new(1)))
        );
        assert_eq!(state.window(ids[2]).map(Window::id), Some(ids[2]));
        assert_eq!(state.window(WindowId::new(99)), None);
        assert_eq!(state, before);
    }
}
