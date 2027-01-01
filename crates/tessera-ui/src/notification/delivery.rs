// SPDX-License-Identifier: GPL-3.0-or-later

/// Whether the replacement notice makes a prior swap action obsolete.
pub fn replaces_swap_actions(
    replacement: &[(String, crate::tray::TrayAction)],
    previous: &[(String, crate::tray::TrayAction)],
) -> bool {
    let has_swap = |actions: &[(String, crate::tray::TrayAction)]| {
        actions
            .iter()
            .any(|(_, action)| matches!(action, crate::tray::TrayAction::AnswerSwap { .. }))
    };
    has_swap(replacement) && has_swap(previous)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PictureDelivery {
    Accepted,
    RejectedBeforeDelivery,
    Uncertain,
}

pub fn retry_without_picture(result: PictureDelivery) -> bool {
    result == PictureDelivery::RejectedBeforeDelivery
}

pub fn deliver_picture(mut post: impl FnMut(bool) -> PictureDelivery) -> PictureDelivery {
    let result = post(true);
    if retry_without_picture(result) {
        post(false)
    } else {
        result
    }
}

/// Retry a rejected pre-delivery picture preparation once without the picture.
pub fn prepare_picture<T, E>(
    picture: bool,
    mut prepare: impl FnMut(bool) -> Result<T, E>,
) -> Result<T, E> {
    let result = prepare(picture);
    if picture && result.is_err() {
        prepare(false)
    } else {
        result
    }
}

/// Private files retained until their notification expires, including after a restart.
pub struct PictureAssets {
    directory: std::path::PathBuf,
}

impl PictureAssets {
    pub fn new(directory: std::path::PathBuf) -> Self {
        Self { directory }
    }

    pub fn write(
        &self,
        png: &[u8],
        lifetime: u64,
        prepare: impl FnOnce(&std::path::Path) -> std::io::Result<()>,
        create: impl Fn(&std::path::Path) -> std::io::Result<std::fs::File>,
    ) -> std::io::Result<std::path::PathBuf> {
        use std::io::Write;
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        prepare(&self.directory)?;
        loop {
            let name = format!(
                "tessera-picture-r{lifetime}-{}-{}.png",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            );
            let path = self.directory.join(name);
            match create(&path) {
                Ok(mut file) => {
                    if let Err(error) = file.write_all(png) {
                        drop(file);
                        return match std::fs::remove_file(&path) {
                            Ok(()) => Err(error),
                            Err(cleanup) => Err(std::io::Error::new(
                                error.kind(),
                                format!("{error}; removing incomplete picture failed: {cleanup}"),
                            )),
                        };
                    }
                    return Ok(path);
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
    }

    /// Remove one asset after a definite cancellation or pre-delivery rejection.
    pub fn retire(&self, path: &std::path::Path) -> std::io::Result<()> {
        let owned = path.parent() == Some(self.directory.as_path())
            && path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("tessera-picture-") && name.ends_with(".png"));
        if !owned {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "not a picture asset",
            ));
        }
        match std::fs::remove_file(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    }
    /// Starts retention when the system accepts the notification. A picture that the system
    /// already moved into its own store has nothing left to retain.
    pub fn retain_for(
        &self,
        path: &std::path::Path,
        lifetime: std::time::Duration,
    ) -> std::io::Result<()> {
        let owned = path.parent() == Some(self.directory.as_path())
            && path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("tessera-picture-") && name.ends_with(".png"));
        if !owned {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "not a picture asset",
            ));
        }
        let file = match std::fs::OpenOptions::new().write(true).open(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            result => result?,
        };
        file.set_times(std::fs::FileTimes::new().set_modified(std::time::SystemTime::now()))?;
        let store = Self::new(self.directory.clone());
        let path = path.to_owned();
        std::thread::Builder::new()
            .name("notice-picture-retire".into())
            .spawn(move || {
                std::thread::sleep(lifetime);
                if let Err(error) = store.retire(&path) {
                    tracing::warn!(%error, "Could not retire notification picture");
                }
            })?;
        Ok(())
    }

    pub fn cleanup(
        &self,
        now: u64,
        is_regular: impl Fn(&std::fs::DirEntry) -> std::io::Result<bool>,
    ) -> std::io::Result<()> {
        let entries = match std::fs::read_dir(&self.directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        for entry in entries {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name
                .to_str()
                .and_then(|name| name.strip_prefix("tessera-picture-"))
                .and_then(|name| name.strip_suffix(".png"))
            else {
                continue;
            };
            if !is_regular(&entry)? {
                continue;
            }
            let mut fields = name.split('-');
            let Some(first) = fields.next() else {
                continue;
            };
            let expiry = if let Some(lifetime) =
                first.strip_prefix('r').and_then(|v| v.parse::<u64>().ok())
            {
                let modified = entry
                    .metadata()?
                    .modified()?
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs();
                modified.saturating_add(lifetime)
            } else if let Ok(expiry) = first.parse::<u64>() {
                expiry
            } else {
                continue;
            };
            if fields
                .next()
                .and_then(|value| value.parse::<u32>().ok())
                .is_none()
                || fields
                    .next()
                    .and_then(|value| value.parse::<u64>().ok())
                    .is_none()
                || fields.next().is_some()
                || expiry > now
            {
                continue;
            }
            match std::fs::remove_file(entry.path()) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "delivery/tests.rs"]
mod tests;
