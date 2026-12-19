// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

use tessera_ui::UiRegistry;

/// AppKit has no version API Tessera reads, so the Interface row names it alone.
#[test]
fn the_appkit_provider_names_its_toolkit_without_a_version() {
    assert_eq!(
        AppKitProviderFactory::SYSTEM.toolkit().as_deref(),
        Some("AppKit")
    );
}

#[test]
fn appkit_provider_factory_registers_and_selects_on_macos_session() {
    let registry = UiRegistry::new().register(&AppKitProviderFactory::SYSTEM);
    let macos_facts = UiSessionFacts::new(Platform::MacOs);
    let selection = registry
        .select(&macos_facts)
        .expect("AppKit provider selects on macOS");
    assert_eq!(selection.id, APPKIT_PROVIDER_ID);
}
