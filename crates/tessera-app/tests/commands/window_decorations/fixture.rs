// SPDX-License-Identifier: GPL-3.0-or-later
//! The session the `window-decorations` tests drive, over the fake window
//! manager, and the helpers that read what the fake saw.

use crate::window_decorations::common::{ManualClock, Shared, rect};
use crate::window_decorations::fake::{Decor, DecoratingFactory, id, inventory};
use std::sync::Arc;
use std::time::Duration;
use tessera_app::wiring::{App, Input};
use tessera_backend::facets::WindowMetadata;
use tessera_backend::{BackendRegistry, FrameExtents, WindowId, WindowInfo};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;

/// The class a floating rule of [`HIDE_TILED`] names.
const FLOATING_CLASS: &str = "org.test.Float";

pub(crate) const HIDE_TILED: &str =
    "layouts:\n  - tall\nwindow-decorations: hide-tiled\nfloating:\n  - org.test.Float\n";
pub(crate) const KEEP: &str =
    "layouts:\n  - tall\nwindow-decorations: keep\nfloating:\n  - org.test.Float\n";

pub(crate) struct Fixture {
    pub(crate) session: App,
    pub(crate) shared: Arc<Shared>,
    pub(crate) decor: Arc<Decor>,
    pub(crate) clock: ManualClock,
    _dir: tempfile::TempDir,
}

/// A session over [`inventory`] (or `edit`ed from it), with the
/// configuration `config` and a manual clock.
pub(crate) fn fixture_with(config: &str, edit: impl FnOnce(&Arc<Shared>, &Arc<Decor>)) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, config).unwrap();
    let shared = Arc::new(Shared::default());
    let decor = Arc::new(Decor::default());
    *shared.inventory.lock().unwrap() = Some(inventory());
    shared.metadata.lock().unwrap().insert(
        id(3),
        WindowMetadata {
            instance: FLOATING_CLASS.into(),
            class: FLOATING_CLASS.into(),
            ..WindowMetadata::default()
        },
    );
    let clock = ManualClock::new();
    *decor.clock.lock().unwrap() = Some(clock.clone());
    edit(&shared, &decor);
    // Registries hold `'static` factories; leaking one tiny fake per test is
    // the documented shape of the compiled-in registry.
    let factory: &'static DecoratingFactory = Box::leak(Box::new(DecoratingFactory {
        shared: Arc::clone(&shared),
        decor: Arc::clone(&decor),
    }));
    let registry = BackendRegistry::new().register(factory);
    let (session, _) = App::load_with_registry_and_env(
        path,
        "en",
        &registry,
        Box::new(clock.clone()),
        tessera_app::StartupEnv::hermetic(),
    )
    .unwrap();
    shared.take();
    Fixture {
        session,
        shared,
        decor,
        clock,
        _dir: dir,
    }
}

pub(crate) fn fixture(config: &str) -> Fixture {
    fixture_with(config, |_, _| {})
}

impl Fixture {
    /// One session tick, a little later than the previous one.
    pub(crate) fn tick(&mut self) {
        self.clock.advance(Duration::from_millis(20));
        self.session.handle(Input::Tick).result.unwrap();
    }

    pub(crate) fn window(&self, window: WindowId) -> WindowInfo {
        self.shared
            .inventory
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|inventory| inventory.window(window).cloned())
            .expect("the window is in the fake inventory")
    }
}

/// Puts one window of the fake inventory into, or out of, fullscreen: xfwm4
/// publishes no frame extents for it, decorated or not.
pub(crate) fn set_fullscreen(shared: &Shared, window: WindowId, on: bool) {
    let mut inventory = shared.inventory.lock().unwrap();
    let info = inventory
        .as_mut()
        .unwrap()
        .windows
        .iter_mut()
        .find(|info| info.window == window)
        .unwrap();
    info.state.fullscreen = tessera_core::observed::Observed::Known(on);
    if on {
        info.extents = Some(FrameExtents::default());
        info.frame = info.client;
    }
}

/// Minimizes, or brings back, one window of the fake inventory.
pub(crate) fn set_minimized(shared: &Shared, window: WindowId, on: bool) {
    let mut inventory = shared.inventory.lock().unwrap();
    inventory
        .as_mut()
        .unwrap()
        .windows
        .iter_mut()
        .find(|info| info.window == window)
        .unwrap()
        .state
        .iconic = tessera_core::observed::Observed::Known(on);
}

/// Marks one window of the fake inventory as modal or non-modal.
pub(crate) fn set_modal(shared: &Shared, window: WindowId, on: bool) {
    let mut inventory = shared.inventory.lock().unwrap();
    inventory
        .as_mut()
        .unwrap()
        .windows
        .iter_mut()
        .find(|info| info.window == window)
        .unwrap()
        .state
        .modal = tessera_core::observed::Observed::Known(on);
}
/// The windows one facet call names, in order.
fn windows_of(call: &str) -> Vec<u64> {
    call.split_once(':')
        .map(|(_, ids)| ids.split(',').map(|id| id.parse().unwrap()).collect())
        .unwrap_or_default()
}

pub(crate) fn hides(calls: &[String]) -> Vec<u64> {
    calls
        .iter()
        .filter(|call| call.starts_with("hide:"))
        .flat_map(|call| windows_of(call))
        .collect()
}

pub(crate) fn restores(calls: &[String]) -> Vec<u64> {
    calls
        .iter()
        .filter(|call| call.starts_with("restore:"))
        .flat_map(|call| windows_of(call))
        .collect()
}

/// A session a crashed `hide-tiled` one left with window 1 bare, and the
/// window 1 of it: minimized on workspace 1 while workspace 0 is shown (the
/// Zed window of the real smoke), or mapped where it is.
pub(crate) fn left_bare_fixture(unmapped_elsewhere: bool) -> (Fixture, Rect) {
    left_bare_fixture_with(KEEP, unmapped_elsewhere, false)
}

/// [`left_bare_fixture`] with the configuration `config`; with
/// `fail_restore`, the restores of window 1 fail from the session's start.
pub(crate) fn left_bare_fixture_with(
    config: &str,
    unmapped_elsewhere: bool,
    fail_restore: bool,
) -> (Fixture, Rect) {
    let mut original_client = rect(0, 0, 1, 1);
    let fx = fixture_with(config, |shared, decor| {
        decor.hidden.lock().unwrap().insert(id(1));
        if fail_restore {
            decor.fail_restore.lock().unwrap().insert(id(1));
        }
        let mut inventory = shared.inventory.lock().unwrap();
        let inventory = inventory.as_mut().unwrap();
        inventory.workspaces.push(WorkspaceId::new(1));
        inventory.workspace_names.push("2".into());
        let info = &mut inventory.windows[0];
        info.extents = Some(FrameExtents::default());
        info.frame = info.client;
        original_client = info.client;
        if unmapped_elsewhere {
            info.state.iconic = tessera_core::observed::Observed::Known(true);
            info.membership = WorkspaceId::new(1).into();
        }
    });
    (fx, original_client)
}
