// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared test support for application-level behavior tests.

pub mod context_profiles;
pub mod control_walk;
pub mod count_live;
pub mod custom_layouts;
pub mod extension;
pub mod harness;
pub mod launcher;
pub mod live_client;
#[cfg(target_os = "macos")]
pub mod macos_monitor_rule_live;
#[cfg(target_os = "macos")]
pub mod macos_smoke_controller;
pub mod mcp_listener;
#[cfg(any(target_os = "linux", windows))]
pub mod monitor_rule_live;
pub mod native_drag;
pub mod network_source;
pub mod recording_adapter;
pub mod sync_folder;
pub mod test_env;
#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod undo_input;
pub mod undo_live;
pub mod wall_clock;

pub use context_profiles::FakeContextProfiles;
pub use custom_layouts::{FakeCustomLayouts, LayoutAnswers};
pub use mcp_listener::FakeMcpListener;
pub use network_source::FakeNetworkSource;
pub use pretty_assertions::{assert_eq, assert_ne};
pub use recording_adapter::RecordingAdapter;
pub use sync_folder::FakeSyncFolder;
pub use tessera_backend_test_support::fake_backend::{
    ISOLATED_FACTORY, IsolatedFactory, KWIN_WAYLAND_SLUG, MACOS_LIKE_FACTORY, MACOS_SLUG,
    MacOsLikeFactory, NO_WINDOW_MOVE_FACTORY, NO_WORKSPACE_MOVE_FACTORY, NamedFactory,
    NoWindowMoveFactory, NoWorkspaceMoveFactory, Script, XFWM4_SLUG, identity_field_for_slug,
};
pub use wall_clock::FakeWallClock;

/// HUD surface spy that records the last requested timeout without touching a toolkit.
pub struct SpyHudSurface(pub std::rc::Rc<std::cell::Cell<std::time::Duration>>);

impl tessera_ui::hud::HudSurface for SpyHudSurface {
    fn place_within(&self, _area: tessera_core::geometry::Rect) {}
    fn show(&self, _tree: &tessera_ui::toolkit::component::Tree) {}
    fn destroy(&self) {}
    fn set_timeout(&self, timeout: std::time::Duration) {
        self.0.set(timeout);
    }
    fn placement(&self) -> tessera_ui::hud::HudPlacement {
        tessera_ui::hud::HudPlacement::Surface
    }
}

/// Installs a global sink tracing subscriber so concurrent log-capturing tests never see
/// callsites cached as disabled.
pub fn settle_tracing() {
    let _ = tracing::subscriber::set_global_default(
        tracing_subscriber::fmt()
            .with_writer(std::io::sink)
            .finish(),
    );
}

/// Directory-flush callback double that simulates an fsync failure after an atomic rename.
pub fn failing_directory_flush(_: &std::path::Path) -> std::io::Result<()> {
    Err(std::io::Error::other("fsync failed"))
}

/// Makes `link` a symbolic link to a file, as the system of the test does it. A Windows session without the
/// privilege for it ends the test as UNRUN; any other error is the caller's.
pub fn link_file(target: &std::path::Path, link: &std::path::Path) -> std::io::Result<()> {
    #[cfg(unix)]
    return std::os::unix::fs::symlink(target, link);
    #[cfg(windows)]
    {
        const ERROR_PRIVILEGE_NOT_HELD: i32 = 1314;
        let linked = std::os::windows::fs::symlink_file(target, link);
        if linked
            .as_ref()
            .is_err_and(|error| error.raw_os_error() == Some(ERROR_PRIVILEGE_NOT_HELD))
        {
            tessera_backend_test_support::live_session::exit_unrun(
                "link_file",
                "the privilege to create symbolic links",
                "this Windows session cannot create a file symlink, error 1314",
            );
        }
        linked
    }
}
