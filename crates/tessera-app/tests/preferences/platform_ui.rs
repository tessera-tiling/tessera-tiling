// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(unused_imports)]
use tessera_app::platform::ui_registry;
use tessera_app::*;

/// The binary compiles no Linux provider: the registry holds what the plugin libraries
/// offer, a stand-in naming the missing file for every plugin that did not load.
#[cfg(all(target_os = "linux", feature = "ui-plugins"))]
#[test]
fn the_ui_registry_holds_only_what_the_plugins_provide() {
    let ids: Vec<&str> = ui_registry()
        .ids()
        .into_iter()
        .map(tessera_ui::UiProviderId::as_str)
        .collect();
    for &plugin in tessera_app::platform::ui_plugin::PLUGINS {
        assert!(
            ids.contains(&plugin.as_str()),
            "{} is registered, loaded or as a stand-in: {ids:?}",
            plugin.as_str()
        );
    }
    assert!(
        ids.iter().all(|id| *id == "adwaita"
            || tessera_app::platform::ui_plugin::PLUGINS
                .iter()
                .any(|plugin| plugin.as_str() == *id)),
        "no provider is compiled into the binary: {ids:?}"
    );
}

/// Without the `ui-plugins` feature Linux has no provider at all and says so.
#[cfg(all(target_os = "linux", not(feature = "ui-plugins")))]
#[test]
fn a_linux_build_without_plugins_has_no_ui_provider() {
    assert!(ui_registry().ids().is_empty());
}

#[cfg(windows)]
#[test]
fn the_ui_registry_holds_the_winui_provider() {
    let ids: Vec<&str> = ui_registry()
        .ids()
        .into_iter()
        .map(tessera_ui::UiProviderId::as_str)
        .collect();
    assert_eq!(ids, ["winui", "iced"]);
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
#[test]
fn native_target_reports_localized_missing_ui_provider() {
    let registry = ui_registry();
    assert!(
        registry.ids().is_empty(),
        "native target must not compile Linux UI providers"
    );
    let facts = UiSessionFacts::new(super::super::running_platform().expect("supported native OS"));
    let error = match registry.select(&facts) {
        Ok(_) => panic!("no native UI provider is compiled"),
        Err(error) => error,
    };
    assert_eq!(error, UiError::NoProviderCompiled);
    assert_eq!(
        ui_error(error).message_id(),
        crate::message_ids::PLATFORM_UNSUPPORTED_UI
    );
}
