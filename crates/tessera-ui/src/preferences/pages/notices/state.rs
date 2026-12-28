// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the window notices: the toast that says a change was saved or not
//! and the failure band that keeps what the session refused, with the retry.
//!
//! The window calls [`NoticesState::record`] after every change a page sent, shows
//! [`toast`](NoticesState::toast) and builds the page shown with the band
//! ([`with_band`](super::with_band)), runs the timer for [`lifetime`](super::lifetime) and calls
//! [`expire`](NoticesState::expire) when it ends. A library keeps no value of its own and
//! decides no rule here.

use std::collections::BTreeMap;

use super::{
    Failure, failure_band, layout_suggestion_band, swap_offer_band, swap_undo_band, toast,
};
use crate::preferences::edit::Edit;
use crate::preferences::pages::unsaved::TakenBack;
use crate::preferences::window_controller::values::{
    asked_over, in_force, same_setting, same_target, update_pending_sides,
};
use crate::preferences::{
    ChangeFailure, PreferencesChange, PreferencesModel, SessionTerms, preference_control_id,
};
use crate::toolkit::component::{Level, Live, TextArg, TextRef, TreeNode};
use crate::toolkit::id::NodeId;

/// What the notices ask the window for, beyond showing themselves.
#[derive(Clone, Debug, PartialEq)]
pub enum NoticesRequest {
    /// Ask the system for the permission the refused change waits on.
    AskPermission,
    /// Send the changes through the window's own `OnChange`: what was not taken again, or the
    /// answer to the layout suggestion; each result reaches [`NoticesState::record`] like any
    /// other.
    Resend(Vec<PreferencesChange>),
}

/// A change the session did not take, and the control it belongs to.
struct Kept {
    change: PreferencesChange,
    control: tessera_i18n::Message,
}

/// The state of the window notices.
pub struct NoticesState {
    pub(super) fault: Option<crate::preferences::ConfigurationFault>,
    pub(super) stopped: bool,
    pub(super) window: NodeId,
    content: NodeId,
    saved_toast: bool,
    permissions_page: bool,
    /// The toast on the window, with the number that keys it: each toast is a new node.
    floating: Option<(u64, Level, TextRef, bool)>,
    toasts: u64,
    /// The failure band already speaks this toast, including the reason.
    silent_toast: Option<u64>,
    /// Why the edit of each refused control is not applied, by the control id.
    pending: BTreeMap<tessera_i18n::Message, ChangeFailure>,
    /// The last refused change, sent again by the band's button.
    retry: Option<Kept>,
    /// The changes the configuration could not write, the last one last, with the session's
    /// message. Each stays, with its retry, until its setting is answered or changes elsewhere.
    write_failures: Vec<WriteFailure>,
    /// Whether the refused change in `retry` waits on a permission the user has not granted.
    waits_on_permission: bool,
    /// The changes the band's button asked to send again, until their results are recorded.
    resending: Vec<PreferencesChange>,
    pub(super) announcement: Option<(TextRef, Live)>,
    /// The number that keys the voice: each thing said is a new node, so a repeat is told.
    pub(super) said: u64,
    /// Whether a look was saved, so the window says it applies from the next start.
    restart_pending: bool,
    /// A retry can clear the band before the model confirms which look reached the file.
    unsaved_style: Option<tessera_settings::UiStyle>,
    /// The look before the first failed choice, even across further choices.
    original_style: Option<tessera_settings::UiStyle>,
    /// The pending layout suggestion shown in the band: the output's storage key, its display
    /// name and the layout it suits.
    layout_suggestion: Option<crate::preferences::LayoutSuggestionRow>,
    swap_offer: Option<crate::preferences::SwapOfferRow>,
    swap_undo: Option<crate::preferences::SwapUndoRow>,
}

struct WriteFailure {
    change: PreferencesChange,
    message: String,
    retry: WriteRetry,
    // Only sides the user edited can be superseded by a reload.
    padding: [bool; 4],
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WriteRetry {
    /// Only the snapshot after the answer can confirm that a save alone is enough.
    AwaitingModel,
    Save,
    Resend,
}

impl NoticesState {
    pub fn follow_configuration(&mut self, model: &crate::preferences::PreferencesModel) {
        self.fault = model.configuration_fault.clone();
        self.stopped = model.stopped;
    }

    /// The notices of the window `window` whose pages sit under `content`. `saved_toast` says
    /// whether a saved preference floats the "Saved" toast; `permissions_page` whether the
    /// window has a permissions page to open.
    pub const fn for_window(
        window: NodeId,
        content: NodeId,
        values: crate::toolkit::peers::NoticeWindow,
    ) -> Self {
        Self::new(window, content, values.saved_toast, values.permissions_page)
    }

    pub const fn new(
        window: NodeId,
        content: NodeId,
        saved_toast: bool,
        permissions_page: bool,
    ) -> Self {
        Self {
            window,
            content,
            saved_toast,
            permissions_page,
            floating: None,
            toasts: 0,
            silent_toast: None,
            pending: BTreeMap::new(),
            retry: None,
            write_failures: Vec::new(),
            waits_on_permission: false,
            resending: Vec::new(),
            announcement: None,
            said: 0,
            restart_pending: false,
            unsaved_style: None,
            original_style: None,
            fault: None,
            stopped: false,
            layout_suggestion: None,
            swap_offer: None,
            swap_undo: None,
        }
    }

    /// The answer of the session to `change`, which a page sent.
    pub fn record(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
        terms: SessionTerms,
    ) {
        // The About page speaks for its own SaveNow. Only a band retry has an announcement.
        if *change == PreferencesChange::SaveNow {
            self.answer_retry(change, outcome.is_ok());
            if outcome.is_ok() {
                self.write_failures
                    .retain(|failure| failure.retry != WriteRetry::Save);
            }
            return;
        }
        // A button that holds no value has nothing to keep: its refusal is one sentence. The page
        // that asked to save again says the answer itself.
        if change.holds_no_value() {
            if let Err(reason) = outcome {
                self.say(Level::Failure, TextRef::verbatim(reason.message()));
            }
            return;
        }
        // The licence field shows the answer to its own activation and removal: neither is a
        // refusal or a save for the band or the toast.
        if matches!(
            change,
            PreferencesChange::ActivateLicense(_)
                | PreferencesChange::ConfirmInstallation(_)
                | PreferencesChange::RemoveLicense
                | PreferencesChange::DeactivateSeat
                | PreferencesChange::Contributed {
                    own_answer: true,
                    ..
                }
        ) {
            return;
        }
        // A new look applies from the next start; the window says so until then.
        if let PreferencesChange::SetUiStyle(style) = change {
            match outcome {
                Ok(()) => {
                    self.restart_pending |= self.original_style.as_ref() != Some(style);
                    self.original_style = None;
                    self.unsaved_style = None;
                }
                Err(ChangeFailure::NotSaved { .. }) => self.unsaved_style = Some(style.clone()),
                Err(_) => {}
            }
        }
        let control = preference_control_id(change, terms);
        self.answer_retry(change, outcome.is_ok());
        let kept = Kept {
            change: change.clone(),
            control,
        };
        match outcome {
            Ok(()) => self.saved(&kept),
            Err(ChangeFailure::NotSaved { message, .. }) => self.not_saved(kept, message),
            Err(failure) => self.refused(kept, failure),
        }
    }

    fn answer_retry(&mut self, change: &PreferencesChange, saved: bool) {
        let resending = self.resending.len();
        self.resending.retain(|sent| sent != change);
        let resent = self.resending.len() < resending;
        self.announcement = None;
        if resent {
            self.announce(TextRef::new(if saved {
                tessera_i18n::ids::UI_FEEDBACK_RETRY_SAVED
            } else {
                tessera_i18n::ids::UI_FEEDBACK_RETRY_FAILED
            }));
        }
    }

    /// Clears what the saved change's control had pending, and floats the notice when the
    /// change wrote a preference. Only the save of the change that failed shows it can be
    /// written: a change of another control may write nothing at all.
    fn saved(&mut self, saved: &Kept) {
        self.pending.remove(&saved.control);
        self.forget(&saved.change);
        self.retry.take_if(|kept| kept.control == saved.control);
        // A command (the test notice, a folder, a relaunch) saves nothing to say so of, and a
        // change the page answers with its own toast has that one to say it.
        if self.saved_toast && saved.change.announces_saved() {
            let id = match saved.change {
                PreferencesChange::SetTilingEnabled(true) => tessera_i18n::ids::UI_TOAST_TILING_ON,
                PreferencesChange::SetTilingEnabled(false) => {
                    tessera_i18n::ids::UI_TOAST_TILING_OFF
                }
                _ => tessera_i18n::ids::UI_FEEDBACK_RETRY_SAVED,
            };
            self.float(Level::Info, id);
        }
    }

    /// Keeps the change the configuration could not write and floats the failure toast when
    /// the failure is new to the reader.
    fn not_saved(&mut self, kept: Kept, message: &str) {
        let toast_id = kept.change.not_saved_toast_id();
        let last = self.write_failures.last();
        let band_is_new = last.is_none_or(|old| old.message != message);
        if band_is_new || last.is_some_and(|old| old.change.not_saved_toast_id() != toast_id) {
            self.float(Level::Failure, toast_id);
            // A band that keeps its words is not told again, so the toast speaks for it.
            self.silent_toast = band_is_new.then_some(self.toasts);
        } else if self.announcement.is_none()
            && let Some(band) = self.refused_band(&self.content)
            && let Some(words) = band.accessible_name
        {
            // A new refusal with unchanged lines has no live-region diff or new toast.
            self.announcement = Some((words, Live::Assertive));
            self.said += 1;
        }
        let padding = self
            .write_failures
            .iter()
            .find(|old| same_target(&old.change, &kept.change))
            .map_or([false; 4], |old| old.padding);
        self.forget(&kept.change);
        self.write_failures.push(WriteFailure {
            change: kept.change,
            message: message.to_owned(),
            retry: WriteRetry::AwaitingModel,
            padding,
        });
    }

    /// Whether the band offers to send a change of the same setting as `change` again.
    pub(crate) fn holds_failure_of(&self, change: &PreferencesChange) -> bool {
        let failed = self.write_failures.iter().map(|failure| &failure.change);
        let refused = self.retry.iter().map(|kept| &kept.change);
        failed.chain(refused).any(|kept| same_target(kept, change))
    }

    /// The setting of `change` has a newer answer than the write that failed.
    fn forget(&mut self, change: &PreferencesChange) {
        self.write_failures
            .retain(|failure| !same_target(&failure.change, change));
    }

    /// The session went from `before` to `now`: the bands of the broken file and of the stop come
    /// and go with it, and a write that failed is offered again only while its setting is the one
    /// it was asked over.
    pub fn follow(&mut self, before: &PreferencesModel, now: &PreferencesModel) {
        self.follow_configuration(now);
        if let Some(style) = &self.unsaved_style {
            if now.debug.last_write_failure.is_some() {
                if before.general.ui_style != *style {
                    self.original_style
                        .get_or_insert_with(|| before.general.ui_style.clone());
                }
            } else {
                self.restart_pending |=
                    now.general.ui_style == *style && self.original_style.as_ref() != Some(style);
                self.original_style = None;
                self.unsaved_style = None;
            }
        }
        let recovered =
            before.debug.last_write_failure.is_some() && now.debug.last_write_failure.is_none();
        self.write_failures = std::mem::take(&mut self.write_failures)
            .into_iter()
            .filter_map(|mut failure| {
                let awaiting = failure.retry == WriteRetry::AwaitingModel;
                if matches!(failure.change, PreferencesChange::SetPaddingSides { .. }) {
                    update_pending_sides(&mut failure.padding, before, now, awaiting);
                }
                if awaiting {
                    failure.retry = if in_force(&failure.change, before, now) {
                        WriteRetry::Save
                    } else {
                        WriteRetry::Resend
                    };
                } else if failure.retry == WriteRetry::Save
                    && !failure.padding.contains(&true)
                    && !same_setting(&failure.change, before, now)
                {
                    // A reload replaced the edit that SaveNow was meant to write.
                    return None;
                }
                if failure.retry == WriteRetry::Save {
                    return (!recovered).then_some(failure);
                }
                failure.change = asked_over(failure.change, before, now)?;
                Some(failure)
            })
            .collect();
    }

    /// The user took back a value the session could not write: the band asks only for what is
    /// left of it.
    pub(crate) fn take_back(&mut self, taken: TakenBack) {
        let TakenBack { change, left } = taken;
        self.write_failures.retain_mut(|failure| {
            if !same_target(&failure.change, &change) {
                return true;
            }
            left.clone().is_some_and(|left| {
                failure.change = left;
                failure.retry = WriteRetry::Resend;
                true
            })
        });
    }

    /// What a `change` the band asked to send again is by now: `None` once its setting was answered
    /// or changed elsewhere. A change that did not fail (the layout suggestion) is as it was.
    pub(crate) fn still_failed(&mut self, change: &PreferencesChange) -> Option<PreferencesChange> {
        let asked = self.resending.iter().position(|sent| sent == change);
        let Some(asked) = asked else {
            return Some(change.clone());
        };
        if *change == PreferencesChange::SaveNow && self.needs_save() {
            return Some(PreferencesChange::SaveNow);
        }
        self.resending.remove(asked);
        let failed = self.write_failures.iter().map(|failure| &failure.change);
        let refused = self.retry.iter().map(|kept| &kept.change);
        let current = failed
            .chain(refused)
            .find(|kept| same_target(kept, change))
            .cloned();
        self.resending.extend(current.clone());
        current
    }

    /// The window closed: the pages open again without the values they kept.
    pub fn close(&mut self) {
        self.write_failures.clear();
        self.resending.clear();
    }

    /// Keeps the refused change, with its reason, as the one the retry sends again.
    fn refused(&mut self, kept: Kept, failure: &ChangeFailure) {
        self.waits_on_permission = matches!(failure, ChangeFailure::NeedsPermission(_));
        // The new answer for this control replaces an older write failure.
        self.forget(&kept.change);
        self.pending.insert(kept.control, failure.clone());
        self.retry = Some(kept);
    }

    fn float(&mut self, level: Level, id: tessera_i18n::Message) {
        self.say(level, TextRef::new(id));
    }

    /// Floats `text` over the window as a notice of `level`. The text arrives as a
    /// [`TextRef`]: a catalog message, or a string the library already holds in words
    /// ([`TextRef::verbatim`]); never a raw string of a library.
    pub fn say(&mut self, level: Level, text: TextRef) {
        self.toasts += 1;
        self.floating = Some((self.toasts, level, text, false));
    }
    pub(crate) fn offer_undo(&mut self, text: TextRef) {
        self.toasts += 1;
        self.floating = Some((self.toasts, Level::Info, text, true));
    }

    /// The toast on the window, a child of `window`; `None` when there is none.
    pub fn toast(&self) -> Option<TreeNode> {
        let (key, level, text, undo) = self.floating.as_ref()?;
        let mut notice = toast(
            &self.window,
            &key.to_string(),
            *level,
            text.clone(),
            undo.then(|| TextRef::new(tessera_i18n::ids::UI_TOAST_UNDO)),
        );
        if self.silent_toast == Some(*key) {
            notice.live = None;
        }
        Some(notice)
    }

    /// The first failure band, a child of `content`, for a reader of its words; `None` while
    /// there is none. See [`bands_under`](Self::bands_under).
    pub fn band(&self) -> Option<TreeNode> {
        self.bands_under(&self.content).into_iter().next()
    }

    /// The failure bands, children of `parent` (the head of the page shown, through
    /// [`with_band`](super::with_band)), in this order: the stop, the broken file, the change
    /// that was not saved. `with_band` shows the broken file first, above the description. None
    /// hides another: each one has a way out of its own.
    pub fn bands_under(&self, parent: &NodeId) -> Vec<TreeNode> {
        let stopped = self.stopped.then(|| {
            let mut band = super::banner_row(
                parent.keyed("banner", "stopped"),
                Level::Failure,
                [
                    TextRef::new(tessera_i18n::ids::ERROR_WINDOW_STOPPED),
                    TextRef::new(tessera_i18n::ids::UI_CONFIG_STILL),
                ],
                Some(TextRef::new(tessera_i18n::ids::UI_TRAY_RELAUNCH)),
            );
            super::band_shape(&mut band, true);
            band
        });
        let fault = self
            .fault
            .as_ref()
            .map(|fault| super::configuration_band(parent, fault));
        let mut refused = self.refused_band(parent);
        // Nothing can be written into a broken file; the permission can still be asked for.
        if fault.is_some() && !self.permission_remedy() {
            refused.iter_mut().for_each(super::lock_while_broken);
        }
        stopped.into_iter().chain(fault).chain(refused).collect()
    }

    /// The band of the changes the session did not take; `None` while it has no line. A change
    /// the configuration could not write gives it its title (the session's own message) and the
    /// hint under it, ahead of the controls whose edit waits.
    fn refused_band(&self, parent: &NodeId) -> Option<TreeNode> {
        let title = self
            .write_failures
            .last()
            .map(|failure| TextRef::verbatim(failure.message.clone()));
        let hint = title
            .is_some()
            .then(|| TextRef::new(tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED_DETAIL_HINT));
        let pending = self.pending.iter().map(|(control, failure)| {
            TextRef::new(tessera_i18n::ids::UI_PREFERENCE_PENDING)
                .arg("control", TextArg::Text(TextRef::new(*control)))
                .arg("reason", TextArg::Data(failure.message().to_owned()))
        });
        let lines: Vec<TextRef> = hint.into_iter().chain(pending).collect();
        if title.is_none() && lines.is_empty() {
            return None;
        }
        let retry = TextRef::new(if self.permission_remedy() {
            tessera_i18n::ids::UI_FEEDBACK_OPEN_PERMISSIONS
        } else {
            tessera_i18n::ids::UI_FEEDBACK_RETRY
        });
        Some(failure_band(
            parent,
            &Failure {
                title,
                lines,
                retry,
            },
        ))
    }

    /// The first pending layout suggestion of `rows` shows in the band; none clears it.
    pub fn offer_layout_suggestion(&mut self, rows: &[crate::preferences::LayoutSuggestionRow]) {
        self.layout_suggestion = rows
            .iter()
            .find(|row| {
                row.layout.is_some() && row.class != tessera_core::layout::OutputClass::Standard
            })
            .cloned();
    }

    /// Follow offer and inverse independently so a new refusal does not erase Undo.
    pub fn offer_swap(
        &mut self,
        offer: &Option<crate::preferences::SwapOfferRow>,
        undo: &Option<crate::preferences::SwapUndoRow>,
    ) {
        self.swap_offer.clone_from(offer);
        self.swap_undo.clone_from(undo);
    }

    pub fn swap_bands_under(&self, parent: &NodeId) -> Vec<TreeNode> {
        self.swap_offer
            .as_ref()
            .map(|row| swap_offer_band(parent, row))
            .into_iter()
            .chain(
                self.swap_undo
                    .as_ref()
                    .map(|row| swap_undo_band(parent, row)),
            )
            .collect()
    }
    /// The layout suggestion band, a child of `parent`; `None` while no suggestion is pending.
    pub fn layout_suggestion_band_under(&self, parent: &NodeId) -> Option<TreeNode> {
        if self.swap_offer.is_some() || self.swap_undo.is_some() {
            return None;
        }
        let row = self.layout_suggestion.as_ref()?;
        Some(layout_suggestion_band(parent, row, row.layout?))
    }

    /// The toast goes: the library calls this when [`lifetime`](super::lifetime) ends.
    pub fn expire(&mut self) {
        self.floating = None;
    }

    fn needs_save(&self) -> bool {
        self.write_failures
            .iter()
            .any(|failure| failure.retry == WriteRetry::Save)
    }

    /// The press of the band's button, wherever the band stands, or nothing for any other node
    /// or input.
    pub fn on_event(&mut self, node: &NodeId, input: Edit) -> Option<NoticesRequest> {
        if input == Edit::Press && node.key("banner") == Some("stopped") {
            return Some(NoticesRequest::Resend(vec![PreferencesChange::Relaunch]));
        }
        if input == Edit::Press && node.key("banner") == Some("configuration") {
            return Some(NoticesRequest::Resend(vec![match node.name()? {
                "action" => PreferencesChange::OpenConfigFile,
                "retry" => PreferencesChange::RetryConfiguration,
                _ => return None,
            }]));
        }
        if input != Edit::Press {
            return None;
        }
        if matches!(node.key("banner"), Some("swap-offer" | "swap-undo")) {
            use crate::preferences::SwapAnswer;
            let (row_id, answer) = match (node.key("banner"), node.name()) {
                (Some("swap-offer"), Some("action")) => {
                    (&self.swap_offer.as_ref()?.id, SwapAnswer::Apply)
                }
                (Some("swap-offer"), Some("dismiss")) => {
                    (&self.swap_offer.as_ref()?.id, SwapAnswer::Dismiss)
                }
                (Some("swap-undo"), Some("action")) => {
                    (&self.swap_undo.as_ref()?.id, SwapAnswer::Undo)
                }
                _ => return None,
            };
            if node.key("offer") != Some(row_id.as_str()) {
                return None;
            }
            return Some(NoticesRequest::Resend(vec![
                PreferencesChange::AnswerSwap {
                    id: row_id.clone(),
                    answer,
                },
            ]));
        }
        if node.key("banner") == Some("layout-suggestion") {
            let output = match node.name() {
                Some("action" | "dismiss") => self.layout_suggestion.take()?.output,
                _ => return None,
            };
            return Some(NoticesRequest::Resend(vec![
                if node.name() == Some("action") {
                    PreferencesChange::ApplyLayoutSuggestion { output }
                } else {
                    PreferencesChange::DismissLayoutSuggestion { output }
                },
            ]));
        }
        // The action is the band's only control.
        if node.key("banner") != Some("save-failed") {
            return None;
        }
        if self.permission_remedy() {
            return Some(NoticesRequest::AskPermission);
        }
        // The changes the write failed for, else the last refused one.
        let mut again = Vec::new();
        if self.needs_save() {
            again.push(PreferencesChange::SaveNow);
        }
        for failure in &self.write_failures {
            if failure.retry != WriteRetry::Save {
                again.push(failure.change.clone());
            }
        }
        if again.is_empty() {
            again.push(self.retry.as_ref()?.change.clone());
        }
        self.resending.clone_from(&again);
        Some(NoticesRequest::Resend(again))
    }

    /// Whether a look was saved under this window, so it applies from the next start.
    #[must_use]
    pub const fn restart_pending(&self) -> bool {
        self.restart_pending
    }

    /// Whether the band's button opens the permissions page: the refused change waits on a
    /// permission, no write failed and the window has that page.
    const fn permission_remedy(&self) -> bool {
        self.permissions_page
            && self.write_failures.is_empty()
            && self.retry.is_some()
            && self.waits_on_permission
    }
}
