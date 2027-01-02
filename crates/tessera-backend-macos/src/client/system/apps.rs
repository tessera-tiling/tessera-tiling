// SPDX-License-Identifier: GPL-3.0-or-later
//! Which running apps the client reads.

#[cfg(feature = "test-doubles")]
use std::collections::HashMap;
#[cfg(feature = "test-doubles")]
use std::sync::Mutex;

use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};
#[cfg(feature = "test-doubles")]
use tessera_backend::WindowId;

use super::snapshot::{app_names, stable_app_id};
#[cfg(feature = "test-doubles")]
use super::{AxAttribute, Element, Entry, ScreenWindow, lock};

/// Whether an app is read: a regular one, or one of the bundle `only` when that is set.
fn takes_app(
    only: Option<&str>,
    regular: bool,
    pid: u32,
    bundle_id: impl FnOnce() -> Option<String>,
) -> bool {
    match only {
        None => regular,
        Some(only) => pid != std::process::id() && bundle_id().as_deref() == Some(only),
    }
}

/// The running apps the scan and the observer take, each with its stable id.
pub(super) fn read_apps(only: Option<&str>) -> Vec<(i32, String)> {
    let bundle_id = |app: &NSRunningApplication| app.bundleIdentifier().map(|s| s.to_string());
    NSWorkspace::sharedWorkspace()
        .runningApplications()
        .to_vec()
        .iter()
        .filter(|app| {
            let regular = app.activationPolicy() == NSApplicationActivationPolicy::Regular;
            takes_app(
                only,
                regular,
                app.processIdentifier().unsigned_abs(),
                || bundle_id(app),
            )
        })
        .map(|app| (app.processIdentifier(), app))
        .map(|(pid, app)| {
            let (executable, _) = app_names(app);
            let app_id = stable_app_id(bundle_id(app), &executable, pid.unsigned_abs());
            (pid, app_id)
        })
        .collect()
}

/// The app instances a test launched itself, fixed when the client is built, and the element each
/// of their windows had when a scan first read it.
#[cfg(feature = "test-doubles")]
pub(super) struct OwnedApps {
    /// The bundle id each launched process must still have.
    launched: HashMap<u32, String>,
    /// Whether a window may also be moved, not only resized.
    moves: bool,
    windows: Mutex<HashMap<WindowId, Element>>,
}

#[cfg(feature = "test-doubles")]
impl OwnedApps {
    pub(super) fn new(launched: HashMap<u32, String>, moves: bool) -> Self {
        Self {
            launched,
            moves,
            windows: Mutex::default(),
        }
    }

    /// Whether `pid` is a launched instance that still has its bundle id. Another process of the
    /// same bundle is not, so a client that was started again is not taken over.
    fn admits(&self, pid: u32, bundle_id: &str) -> bool {
        self.launched.get(&pid).is_some_and(|own| own == bundle_id)
    }

    /// The launched instances that still run, asked for by pid: no other app is listed.
    pub(super) fn running(&self) -> Vec<(u32, String)> {
        self.launched
            .keys()
            .filter_map(|&pid| {
                let app = NSRunningApplication::runningApplicationWithProcessIdentifier(
                    i32::try_from(pid).ok()?,
                )?;
                let bundle_id = app.bundleIdentifier()?.to_string();
                self.admits(pid, &bundle_id).then_some((pid, bundle_id))
            })
            .collect()
    }

    /// Keeps the element of each scanned window the first time it is seen.
    pub(super) fn register(&self, scanned: &[Entry<Element>]) {
        let mut windows = lock(&self.windows);
        for entry in scanned {
            if self.admits(entry.pid, &entry.app_id) {
                windows
                    .entry(entry.id)
                    .or_insert_with(|| entry.element.clone());
            }
        }
    }

    /// Whether `attr` of the window the registry holds now as `entry` may be written.
    pub(super) fn may_write(&self, entry: &Entry<Element>, attr: AxAttribute) -> bool {
        let writable = match attr {
            AxAttribute::Size => true,
            AxAttribute::Position => self.moves,
            _ => false,
        };
        writable
            && self.admits(entry.pid, &entry.app_id)
            && lock(&self.windows).get(&entry.id) == Some(&entry.element)
    }

    /// How many of `windows` belong to a process the test did not launch.
    pub(super) fn foreign(&self, windows: &[ScreenWindow]) -> usize {
        windows
            .iter()
            .filter(|window| !self.launched.contains_key(&window.pid))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use crate::client::AxClient;
    use crate::client::system::SystemAxClient;

    #[test]
    fn same_bundle_foreign_pid_is_not_admitted_and_only_counted() {
        use super::{HashMap, OwnedApps, ScreenWindow};
        let owned = OwnedApps::new(HashMap::from([(4242, "app.client".to_owned())]), false);
        assert!(owned.admits(4242, "app.client"));
        assert!(!owned.admits(9999, "app.client"));
        assert!(!owned.admits(4242, "app.other"));
        let on_screen = [4242, 9999, 77].map(|pid| ScreenWindow {
            pid,
            frame: tessera_core::geometry::Rect::new(0, 0, 800, 600).expect("rect"),
        });
        assert_eq!(owned.foreign(&on_screen), 2);
        assert_eq!(owned.foreign(&on_screen[..1]), 0);
    }

    #[test]
    fn quiet_probe_is_opt_in_and_excludes_the_driver_and_other_apps() {
        use super::takes_app;
        let driver = std::process::id();
        let host = driver + 1;
        let normal = SystemAxClient::default().only_app;
        assert_eq!(normal, None);
        let bundle = || Some("app.probe".to_owned());
        assert!(takes_app(normal, true, host, bundle));
        assert!(!takes_app(normal, false, host, bundle));
        let probe = Some("app.probe");
        assert!(takes_app(probe, false, host, bundle));
        assert!(!takes_app(probe, false, driver, bundle));
        assert!(!takes_app(probe, true, host, || Some("app.other".into())));
        assert!(!takes_app(probe, false, host, || None));
    }

    #[test]
    fn quiet_probe_refuses_writes_before_checking_accessibility() {
        let client = SystemAxClient::default().with_only_app("app.probe");
        assert!(matches!(
            client.authorize_write(),
            Err(crate::AxError::ActionUnsupported)
        ));
    }

    #[test]
    fn quiet_probe_has_no_desktop_or_pointer_until_given_a_host_window() {
        let client = SystemAxClient::default().with_only_app("app.probe");
        assert_eq!(client.pointer_location(), None);
        assert!(client.screen_windows().unwrap().is_empty());
        assert!(!client.any_button_down());
        assert!(!client.left_button_down());
        client.point_at_host(42, (15, 16));
        assert_eq!(client.pointer_location(), Some((15, 16)));
    }
}
