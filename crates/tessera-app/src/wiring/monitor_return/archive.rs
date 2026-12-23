// SPDX-License-Identifier: GPL-3.0-or-later
//! The file that keeps the places of the windows across a restart.

use super::*;

impl MonitorReturn {
    pub(in crate::wiring) fn load(path: Option<PathBuf>) -> Self {
        let data = path
            .as_deref()
            .map(monitor_arrangements::load)
            .transpose()
            .unwrap_or_else(|_| {
                tracing::warn!("Cannot read monitor-arrangements.json");
                None
            })
            .unwrap_or_default();
        Self {
            path,
            waiting: data.entries.keys().copied().collect(),
            data,
            ..Self::default()
        }
    }
    pub(in crate::wiring) fn disable(&mut self) {
        if self.disabled {
            return;
        }
        if let Some(path) = &self.path
            && monitor_arrangements::clear(path).is_err()
        {
            tracing::warn!("Cannot clear monitor-arrangements.json");
        }
        *self = Self {
            path: self.path.take(),
            disabled: true,
            tick: self.tick,
            ..Self::default()
        };
    }
    pub(super) fn save(&mut self) {
        if self.dirty
            && let Some(path) = &self.path
            && monitor_arrangements::save(path, &self.data).is_err()
        {
            tracing::warn!("Cannot save monitor-arrangements.json");
        }
        self.dirty = false;
    }
}
