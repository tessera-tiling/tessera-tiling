// SPDX-License-Identifier: GPL-3.0-or-later
//! What the preferences hide is decided from an injected platform and the backend's
//! capabilities, so every platform's answer is testable on any host.

#[test]
fn no_backend_needs_a_permission_off_macos() {
    use tessera_backend::BackendSlug;
    for slug in [
        BackendSlug::new("xfwm4"),
        BackendSlug::new("gnome_wayland"),
        BackendSlug::new("kwin_wayland"),
    ] {
        assert!(!tessera_app::platform::permission_missing(slug), "{slug}");
    }
}
