// SPDX-License-Identifier: GPL-3.0-or-later
//! Consent, release selection and the two clocks of the daily check.
use crate::platform::releases::{PREVIEW, STABLE};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{Arc, mpsc},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tessera_ui::{Platform, preferences::Updates};

const HOUR: Duration = Duration::from_secs(3600);
const DAY: Duration = Duration::from_secs(86400);
type Reply = Option<(u16, Vec<u8>)>;
pub type ReleaseReader = Arc<dyn Fn(&str) -> Reply + Send + Sync>;

#[derive(Default, Serialize, Deserialize)]
struct Memory {
    checked_at: Option<u64>,
    available: Option<String>,
    announced: Option<String>,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
}

fn parse(text: &str) -> Option<Version> {
    (text.len() <= 128)
        .then(|| Version::parse(text).ok())
        .flatten()
}

pub(super) fn open_notes(
    version: &str,
    opener: &dyn tessera_ui::Opener,
) -> Result<(), super::AppError> {
    let error = || super::AppError::with_detail(super::message_ids::COMMAND, version.to_owned());
    let url = parse(version)
        .and_then(|_| Updates::release_url(version))
        .ok_or_else(error)?;
    opener
        .open(tessera_ui::OpenRequest {
            target: tessera_ui::OpenTarget::Url(url),
        })
        .map_err(|_| error())
}

fn eligible(current: &Version, candidate: &Version) -> bool {
    (!current.pre.is_empty() || candidate.pre.is_empty())
        && candidate.cmp_precedence(current).is_gt()
}

// An empty, valid list withdraws a card. A malformed response preserves it.
fn select(current: &Version, platform: Option<Platform>, body: &[u8]) -> Option<Option<String>> {
    let list: Vec<Release> = if current.pre.is_empty() {
        vec![serde_json::from_slice(body).ok()?]
    } else {
        serde_json::from_slice(body).ok()?
    };
    if list.len() > 10 {
        return None;
    }
    let mut valid = list.is_empty();
    let mut best: Option<Version> = None;
    for release in list {
        let Some(v) = parse(&release.tag_name) else {
            continue;
        };
        valid = true;
        let files: Vec<String> = release.assets.into_iter().map(|asset| asset.name).collect();
        if !release.draft
            && eligible(current, &v)
            && platform.is_none_or(|system| Updates::serves(system, &release.tag_name, &files))
            && best
                .as_ref()
                .is_none_or(|old| v.cmp_precedence(old).is_gt())
        {
            best = Some(v);
        }
    }
    valid.then(|| best.map(|v| v.to_string()))
}

pub(super) struct Check {
    platform: Option<Platform>,
    memory: Memory,
    file: Option<PathBuf>,
    reader: Option<ReleaseReader>,
    pending: Option<mpsc::Receiver<Reply>>,
    manual: bool,
    day_end: Option<Instant>,
    retry: Option<Instant>,
    answer: Option<(bool, Instant)>,
}

impl Check {
    pub(super) fn new(
        platform: Option<Platform>,
        reader: Option<ReleaseReader>,
        file: Option<PathBuf>,
    ) -> Self {
        let mut memory: Memory = file
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if memory
            .available
            .as_deref()
            .is_some_and(|s| parse(s).is_none())
            || memory
                .announced
                .as_deref()
                .is_some_and(|s| parse(s).is_none())
        {
            memory = Memory::default();
        }
        memory.available = memory.available.filter(|v| {
            parse(crate::VERSION)
                .zip(parse(v))
                .is_some_and(|(c, v)| eligible(&c, &v))
        });
        Self {
            platform,
            memory,
            file,
            reader,
            pending: None,
            manual: false,
            day_end: None,
            retry: None,
            answer: None,
        }
    }
    fn persist(&self) {
        if let Some(file) = &self.file
            && let Ok(data) = serde_json::to_vec(&self.memory)
            && let Err(error) = super::sync::write_atomic(file, &data)
        {
            tracing::debug!(%error,"could not save release check");
        }
    }
    fn due(&self, wall: u64, now: Instant) -> bool {
        if self.retry.is_some_and(|retry| now < retry) {
            return false;
        }
        // Wall time includes sleep. The session deadline bounds a backward jump.
        self.day_end.is_some_and(|end| now >= end)
            || self.memory.checked_at.is_none_or(|last| {
                if last > wall {
                    self.day_end.is_none()
                } else {
                    wall - last >= DAY.as_secs()
                }
            })
    }
    fn start_read(&mut self, enabled: bool, manual: bool, now: Instant, wall: u64) -> bool {
        // Retry delays belong only to an enabled automatic check.
        if !enabled {
            self.retry = None;
        }
        if self.pending.is_some() {
            self.manual |= manual;
            return false;
        }
        if !manual && (!enabled || !self.due(wall, now)) {
            return false;
        }
        let Some(reader) = self.reader.clone() else {
            return false;
        };
        let Some(current) = parse(crate::VERSION) else {
            return false;
        };
        let url = if current.pre.is_empty() {
            STABLE
        } else {
            PREVIEW
        };
        let (tx, rx) = mpsc::channel();
        // Dropping the handle detaches the worker, including on shutdown.
        if std::thread::Builder::new()
            .spawn(move || {
                let _ = tx.send(reader(url));
            })
            .is_err()
        {
            self.complete(None, manual, now, wall);
            return true;
        }
        self.pending = Some(rx);
        self.manual = manual;
        true
    }
    fn complete(&mut self, reply: Reply, manual: bool, now: Instant, wall: u64) {
        let mut success = false;
        if let Some((status, body)) = reply {
            self.memory.checked_at = Some(wall);
            self.day_end = Some(now + DAY);
            self.retry = None;
            if status == 200
                && let Some(version) =
                    parse(crate::VERSION).and_then(|v| select(&v, self.platform, &body))
            {
                self.memory.available = version;
                if manual && self.memory.available.is_some() {
                    self.memory.announced.clone_from(&self.memory.available);
                }
                success = true;
            }
            self.persist();
        } else {
            self.retry = Some(now + HOUR);
        }
        if manual {
            self.answer = Some((success, now + HOUR));
        }
    }
    fn poll(&mut self, now: Instant, wall: u64) -> bool {
        let expired = self.answer.is_some_and(|(_, until)| now >= until);
        if expired {
            self.answer = None;
        }
        let Some(rx) = &self.pending else {
            return expired;
        };
        let reply = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return expired,
            Err(mpsc::TryRecvError::Disconnected) => None,
        };
        self.pending = None;
        self.complete(reply, self.manual, now, wall);
        true
    }
    fn notice(&self, enabled: bool, presenting: bool) -> Option<String> {
        self.memory
            .available
            .clone()
            .filter(|v| enabled && !presenting && self.memory.announced.as_ref() != Some(v))
    }
    fn announce(&mut self, v: String) {
        self.memory.announced = Some(v);
        self.persist();
    }
}

impl Check {
    pub(super) fn project(&self, ui: &mut Updates) {
        use tessera_ui::preferences::VersionAnswer;
        if self.reader.is_none() {
            return;
        }
        ui.checked = self.memory.checked_at.is_some();
        ui.available.clone_from(&self.memory.available);
        ui.answer = if self.pending.is_some() {
            VersionAnswer::Reading
        } else {
            match self.answer {
                Some((true, _)) => VersionAnswer::Newest,
                Some((false, _)) => VersionAnswer::Failed,
                None => VersionAnswer::None,
            }
        };
    }
}

fn ask(
    old: bool,
    on: bool,
    style: tessera_settings::NotificationStyle,
    access: tessera_ui::NotificationAccess,
) -> bool {
    !old && on
        && style == tessera_settings::NotificationStyle::System
        && access == tessera_ui::NotificationAccess::NotDetermined
}

impl super::App {
    pub(super) fn consent_changed(
        &mut self,
        old: bool,
        on: bool,
        style: tessera_settings::NotificationStyle,
    ) {
        if on
            && self.updates.reader.is_some()
            && ask(old, on, style, crate::platform::notification_access())
        {
            crate::platform::request_notification_access();
        }
        self.check_versions(false);
    }

    pub(super) fn check_versions(&mut self, manual: bool) {
        if self.updates.reader.is_none() {
            return;
        }
        let wall = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let now = Instant::now();
        let enabled = self
            .store
            .config
            .preferences()
            .is_ok_and(|p| p.notify_new_version);
        let changed = self.updates.poll(now, wall);
        if self.updates.start_read(enabled, manual, now, wall) || changed || manual {
            self.record_preferences_change(tessera_ui::SessionChange::Values);
        }
        if let Some(version) = self.updates.notice(enabled, self.state.presentation_mode) {
            self.push_feedback(tessera_ui::hud::HudNotice::new(
                tessera_ui::HudMessage::NewVersion {
                    version: &version,
                    running: crate::VERSION,
                },
                &self.localizer,
            ));
            self.updates.announce(version);
        }
    }
}

#[cfg(test)]
mod tests;
