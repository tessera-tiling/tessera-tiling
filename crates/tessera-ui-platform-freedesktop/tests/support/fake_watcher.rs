// SPDX-License-Identifier: GPL-3.0-or-later
//! Fake `org.kde.StatusNotifierWatcher` shared by the tray tests.

use std::sync::{Arc, Mutex};

use tessera_core::layout::LayoutId;
use tessera_ui::tray::TrayMenuModel;

/// Records registered items and reports a registered host, the two answers
/// `ksni` needs before it exports its item.
pub struct FakeWatcher {
    pub items: Arc<Mutex<Vec<String>>>,
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl FakeWatcher {
    fn register_status_notifier_item(&self, service: &str) {
        let mut items = self.items.lock().expect("items lock");
        if !items.iter().any(|item| item == service) {
            items.push(service.to_owned());
        }
    }

    fn register_status_notifier_host(&self, _service: &str) {}

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }
}

pub fn model() -> TrayMenuModel {
    TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall, LayoutId::Wide])
}
