// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::shell::is_panel_plugin_window;

#[test]
fn only_xfce_panel_components_are_classified_as_panel_plugins() {
    assert!(is_panel_plugin_window(Some("Xfce4-panel")));
    assert!(!is_panel_plugin_window(None));
    assert!(!is_panel_plugin_window(Some("Xfce4-panel-plugin")));
    assert!(!is_panel_plugin_window(Some("Firefox")));
}
