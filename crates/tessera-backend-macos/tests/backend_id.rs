// SPDX-License-Identifier: GPL-3.0-or-later
//! The macOS adapter is identified by its own slug (plan §3.1), never by
//! another adapter's slug.

use std::sync::{Arc, LazyLock};

use tessera_backend::registry::{BackendError, BackendFactory, BackendRegistry, BackendSlug};
use tessera_backend_macos::MacOsAxFactory;
use tessera_backend_macos::mock::MockAxClient;

static FACTORY: LazyLock<MacOsAxFactory<MockAxClient>> =
    LazyLock::new(|| MacOsAxFactory::new(Arc::new(MockAxClient::new())));

#[test]
fn the_adapter_is_registered_under_its_own_unique_id() {
    let factory: &'static MacOsAxFactory<MockAxClient> = &FACTORY;
    assert_eq!(factory.id().as_str(), "macos");
    let other = BackendSlug::new("other");

    let registry = BackendRegistry::new().register(factory);
    assert_eq!(registry.ids(), [factory.id()]);
    assert!(matches!(
        registry.select(Some(other)),
        Err(BackendError::UnsupportedBackend { id }) if id == other
    ));
}
