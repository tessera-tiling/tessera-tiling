// SPDX-License-Identifier: GPL-3.0-or-later
//! How an [`IntegrationHandle`] travels in the model of a remote window: its state only; the
//! window binds the provider of its own connection after decoding.

use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::{
    Confirmed, IntegrationError, IntegrationFault, IntegrationHandle, IntegrationOutcome,
    IntegrationProvider, IntegrationStatus,
};

pub(crate) fn serialize<S: Serializer>(
    handle: &Option<IntegrationHandle>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    handle
        .as_ref()
        .map(IntegrationHandle::status)
        .serialize(serializer)
}

pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<IntegrationHandle>, D::Error> {
    let status = Option::<IntegrationStatus>::deserialize(deserializer)?;
    Ok(status.map(|status| {
        IntegrationHandle::with_status(
            Arc::new(Detached {
                status: status.clone(),
            }),
            status,
        )
    }))
}

/// The provider of a decoded handle nobody bound: it knows its state and changes nothing.
pub(crate) struct Detached {
    pub(crate) status: IntegrationStatus,
}

impl IntegrationProvider for Detached {
    fn status(&self) -> IntegrationStatus {
        self.status.clone()
    }

    fn apply(&self, _confirmed: Confirmed) -> Result<IntegrationOutcome, IntegrationError> {
        Err(IntegrationError {
            fault: IntegrationFault::Interrupted,
            detail: String::new(),
        })
    }
}
