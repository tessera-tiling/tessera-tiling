// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI provider opens no Win32 Preferences window: the registry holds no
//! legacy provider, so a missing runtime refuses the start instead of opening.

use tessera_ui::provider::availability::WinUiUnavailable as Unavailable;
use tessera_ui::provider::{Platform, UiSessionFacts};
use tessera_ui::{UiError, UiRegistry};
use tessera_ui_windows::WINUI_PROVIDER_ID;
use tessera_ui_windows::provider::WinUiProviderFactory;

static NO_FILES: WinUiProviderFactory =
    WinUiProviderFactory::with_runtime(|| Err(Unavailable::RuntimeFilesMissing));

#[test]
fn winui_is_the_only_provider_so_no_win32_preferences_window_exists() {
    let registry = UiRegistry::new().register(&NO_FILES);
    assert_eq!(registry.ids(), vec![WINUI_PROVIDER_ID]);
}

#[test]
fn a_missing_runtime_refuses_the_start_and_opens_nothing() {
    let registry = UiRegistry::new().register(&NO_FILES);
    let facts = UiSessionFacts::new(Platform::Windows);
    let Err(UiError::NoAvailableProvider { reasons }) = registry.select(&facts) else {
        panic!("a missing runtime must refuse the start");
    };
    assert_eq!(reasons.len(), 1);
}
