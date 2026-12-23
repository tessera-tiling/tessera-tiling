// SPDX-License-Identifier: GPL-3.0-or-later
//! Which running apps the client reads.

use objc2_app_kit::{NSApplicationActivationPolicy, NSRunningApplication, NSWorkspace};

use super::snapshot::{app_names, stable_app_id};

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

#[cfg(test)]
mod tests {
    use crate::client::AxClient;
    use crate::client::system::SystemAxClient;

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
