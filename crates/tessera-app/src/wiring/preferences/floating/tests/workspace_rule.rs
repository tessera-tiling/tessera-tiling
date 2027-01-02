// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::*;
use crate::wiring::session_helpers::{NamedFactory, Script, XFWM4_SLUG, scripted_session};
use tessera_backend::{BackendError, BackendSlug, FrameExtents, WindowInfo};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::{WorkspaceId, WorkspaceId as CoreWorkspaceId};
use tessera_ui::preferences::{RuleCondition, RuleEffect, RuleSource};

struct MovingFactory;
struct MovingDriver {
    inner: Box<dyn tessera_backend::SessionDriver>,
}
static MOVING_SCRIPT: Script = Script::new();
static MOVING_INNER: NamedFactory = NamedFactory(XFWM4_SLUG, &MOVING_SCRIPT);
static MOVING_FACTORY: MovingFactory = MovingFactory;

impl tessera_backend::BackendFactory for MovingFactory {
    fn id(&self) -> BackendSlug {
        tessera_backend::BackendFactory::id(&MOVING_INNER)
    }

    fn probe(&self) -> tessera_backend::registry::Probe {
        tessera_backend::BackendFactory::probe(&MOVING_INNER)
    }

    fn open(
        &self,
        probe: &tessera_backend::registry::Probe,
    ) -> Result<Box<dyn tessera_backend::SessionDriver>, BackendError> {
        Ok(Box::new(MovingDriver {
            inner: tessera_backend::BackendFactory::open(&MOVING_INNER, probe)?,
        }))
    }
}

impl tessera_backend::SessionDriver for MovingDriver {
    fn wrapped(&self) -> Option<&dyn tessera_backend::SessionDriver> {
        Some(self.inner.as_ref())
    }

    fn snapshot(&self) -> Result<tessera_backend::Snapshot, BackendError> {
        self.inner.snapshot()
    }

    fn events(&self) -> Result<Vec<tessera_backend::BackendEvent>, BackendError> {
        self.inner.events()
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn window_metadata(
        &self,
        window: WindowId,
        _own_pid: Option<u32>,
    ) -> Result<Option<tessera_backend::WindowMetadata>, BackendError> {
        let class = if window.raw() == 2 { "other" } else { "editor" };
        Ok(Some(tessera_backend::WindowMetadata {
            instance: class.into(),
            class: class.into(),
            ..Default::default()
        }))
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        self.inner.screen_space()
    }

    fn window_workspace_move(&self) -> Option<&dyn tessera_backend::WindowWorkspaceMove> {
        Some(self)
    }
}

impl tessera_backend::WindowWorkspaceMove for MovingDriver {
    fn move_window_to(
        &self,
        window: WindowId,
        workspace: WorkspaceId,
    ) -> Result<
        tessera_backend::OperationResult<tessera_backend::WindowWorkspaceMoveOutcome>,
        BackendError,
    > {
        let mut windows = MOVING_SCRIPT.windows.lock().unwrap();
        let info = windows
            .iter_mut()
            .find(|info| info.window == window)
            .ok_or(BackendError::WindowGone { window })?;
        info.membership = workspace.into();
        Ok(tessera_backend::OperationResult::Applied {
            observed: tessera_backend::WindowWorkspaceMoveOutcome::Executed { window, workspace },
            at: std::time::Instant::now(),
        })
    }
}

#[test]
fn applying_workspace_rule_releases_only_matching_deferred_floating_windows() {
    let frame = Rect::new(0, 0, 600, 600).unwrap();
    *MOVING_SCRIPT.windows.lock().unwrap() = (1..=3)
        .map(|id| WindowInfo {
            window: WindowId::new(id),
            frame,
            client: frame,
            extents: Some(FrameExtents::default()),
            state: tessera_backend_test_support::ordinary(),
            membership: WorkspaceId::new(1).into(),
            output: None,
        })
        .collect();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(
        &path,
        "layouts: [tall]\nfloat-small-windows: false\nfloating: [editor, other]\n",
    )
    .unwrap();
    let mut session = scripted_session(path, &MOVING_FACTORY);
    session
        .state
        .window_mut(WindowId::new(3))
        .unwrap()
        .model
        .set_user_float(true);
    replace_rule(
        &mut session,
        RuleSource::Floating { index: 0 },
        0,
        "editor".into(),
        RuleCondition::App,
        RuleEffect::Workspace(tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(0),
        )),
        Default::default(),
    )
    .unwrap();
    // This unrelated edit stays deferred even when the editor rule is applied.
    replace_rule(
        &mut session,
        RuleSource::Floating { index: 0 },
        0,
        "different".into(),
        RuleCondition::App,
        RuleEffect::Float,
        Default::default(),
    )
    .unwrap();
    assert!(
        session
            .state
            .window(WindowId::new(1))
            .unwrap()
            .is_floating()
    );
    apply_rule_to_open_windows(
        &mut session,
        "editor".into(),
        RuleCondition::App,
        RuleEffect::Workspace(tessera_core::rules::RuleDestination::named(
            tessera_core::model::WorkspaceId::new(0),
        )),
    )
    .unwrap();
    session.observe_backend().unwrap();
    let moved = session.state.window(WindowId::new(1)).unwrap();
    assert_eq!(
        moved.observed.membership,
        tessera_core::observed::WindowMembership::One(CoreWorkspaceId::new(0))
    );
    assert!(
        !moved.is_floating(),
        "removed floating rule must no longer apply"
    );
    assert!(
        session
            .state
            .tiled_window_ids(moved.output())
            .contains(&moved.id()),
        "matching window must participate in tiling"
    );
    assert!(
        session
            .state
            .window(WindowId::new(2))
            .unwrap()
            .is_floating()
    );
    assert_eq!(
        session
            .state
            .window(WindowId::new(2))
            .unwrap()
            .observed
            .membership,
        tessera_core::observed::WindowMembership::One(CoreWorkspaceId::new(1))
    );
    assert!(
        session
            .state
            .window(WindowId::new(3))
            .unwrap()
            .is_floating()
    );
    MOVING_SCRIPT
        .windows
        .lock()
        .unwrap()
        .retain(|window| window.window != WindowId::new(2));
    session.observe_backend().unwrap();
    assert!(
        session
            .state
            .window(WindowId::new(2))
            .is_none_or(|w| w.model.deferred_rules.is_none())
    );
}
