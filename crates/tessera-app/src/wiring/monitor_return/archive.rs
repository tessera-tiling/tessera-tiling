// SPDX-License-Identifier: GPL-3.0-or-later
//! The file that keeps the places of the windows across a restart.

use super::*;

impl MonitorReturn {
    pub(in crate::wiring) fn load(path: Option<PathBuf>) -> Self {
        let read = path.as_deref().map(monitor_arrangements::load).transpose();
        // An intact archive may be readable again at the next start.
        let path = match &read {
            Err(tessera_config::SessionFileError::Io { .. }) => None,
            _ => path,
        };
        let data = read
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
    /// A pass claims only one-to-one matches. Complete the requested frames before
    /// looking at any last observation, regardless of window number.
    pub(super) fn bind_frames(
        &mut self,
        state: &Session,
        frame_for: impl Fn(&Archive, &WindowId, &Rect) -> Option<Rect>,
    ) {
        for (&id, w) in &state.windows {
            if self.slots.contains_key(&id) {
                continue;
            }
            let Some(frame) = w.observed.frame else {
                continue;
            };
            let class = w.observed.identity.class.as_ref();
            let mut matches = self.waiting.iter().copied().filter(|slot| {
                let (name, target) = &self.data.entries[slot];
                let Some(last) = frame_for(&self.data, slot, target) else {
                    return false;
                };
                matching_frame(class, frame, std::iter::once((name.as_str(), last))).is_some()
            });
            let Some(slot) = matches.next() else { continue };
            let unique = matches.next().is_none()
                && state
                    .windows
                    .values()
                    .filter(|other| {
                        other.observed.frame == Some(frame)
                            && other.observed.identity.class.as_ref() == class
                    })
                    .count()
                    == 1;
            if unique {
                self.waiting.remove(&slot);
                self.bind_slot(id, slot);
                self.dirty |= self.data.last_shown.remove(&slot).is_some();
            }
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
        if !self.dirty {
            return;
        }
        let path = self.path.as_deref();
        let failed = path.is_some_and(|path| monitor_arrangements::save(path, &self.data).is_err());
        if failed && !self.save_failed {
            tracing::warn!("Cannot save monitor-arrangements.json");
        }
        self.save_failed = failed;
        // Still dirty: the next record tries again, also when no window moved.
        self.dirty = failed;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unreadable_monitor_archive_survives_save_and_disable() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("monitor-arrangements.json");
        std::fs::create_dir(&path).unwrap();
        let mut places = MonitorReturn::load(Some(path.clone()));
        std::fs::remove_dir(&path).unwrap();
        let mut original = Archive::default();
        original.entries.insert(
            WindowId::new(1),
            ("editor".into(), Rect::new(10, 20, 300, 400).unwrap()),
        );
        monitor_arrangements::save(&path, &original).unwrap();
        let bytes = std::fs::read(&path).unwrap();

        places.dirty = true;
        places.save();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        places.disable();
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        assert_eq!(MonitorReturn::load(Some(path)).data, original);
    }
}
