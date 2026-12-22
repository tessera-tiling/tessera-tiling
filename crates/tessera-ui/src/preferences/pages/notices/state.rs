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

use super::{Failure, failure_band, layout_suggestion_band, toast};
use crate::preferences::edit::Edit;
use crate::preferences::{ChangeFailure, PreferencesChange, SessionTerms, preference_control_id};
use crate::toolkit::component::{Level, Live, NodeKind, TextArg, TextRef, TreeNode};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::LayoutSpec;

/// What the notices ask the window for, beyond showing themselves.
#[derive(Clone, Debug, PartialEq)]
pub enum NoticesRequest {
    /// Open the permissions page: the refused change waits on a permission.
    OpenPermissions,
    /// Send the change through the window's own `OnChange`: a refused change again, or the
    /// answer to the layout suggestion; its result reaches [`NoticesState::record`] like any other.
    Resend(PreferencesChange),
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
    window: NodeId,
    content: NodeId,
    saved_toast: bool,
    permissions_page: bool,
    /// The toast on the window, with the number that keys it: each toast is a new node.
    floating: Option<(u64, Level, TextRef)>,
    toasts: u64,
    /// Why the edit of each refused control is not applied, by the control id.
    pending: BTreeMap<tessera_i18n::Message, ChangeFailure>,
    /// The last refused change, sent again by the band's button.
    retry: Option<Kept>,
    /// The last change the configuration could not write, with the session's message; it stays,
    /// with its retry, until that same control is saved.
    write_failure: Option<(Kept, String)>,
    /// Whether the refused change in `retry` waits on a permission the user has not granted.
    waits_on_permission: bool,
    /// The change the band's button asked to send again, until its result is recorded.
    resending: Option<PreferencesChange>,
    announcement: Option<TextRef>,
    /// The number that keys the voice: each thing said is a new node, so a repeat is told.
    said: u64,
    /// Whether a look was saved, so the window says it applies from the next start.
    restart_pending: bool,
    /// The pending layout suggestion shown in the band: the output's storage key, its display
    /// name and the layout it suits.
    layout_suggestion: Option<(String, String, tessera_core::layout::LayoutId)>,
}

impl NoticesState {
    pub fn follow_configuration(&mut self, model: &crate::preferences::PreferencesModel) {
        self.fault = model.configuration_fault.clone();
        self.stopped = model.stopped;
    }

    /// The notices of the window `window` whose pages sit under `content`. `saved_toast` says
    /// whether a saved preference floats the "Saved" toast; `permissions_page` whether the
    /// window has a permissions page to open.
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
            pending: BTreeMap::new(),
            retry: None,
            write_failure: None,
            waits_on_permission: false,
            resending: None,
            announcement: None,
            said: 0,
            restart_pending: false,
            fault: None,
            stopped: false,
            layout_suggestion: None,
        }
    }

    /// The answer of the session to `change`, which a page sent.
    pub fn record(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
        terms: SessionTerms,
    ) {
        // A button that holds no value has nothing to keep: its refusal is one sentence. The page
        // that asked to save again says the answer itself.
        if change.holds_no_value() {
            if let Err(reason) = outcome
                && *change != PreferencesChange::SaveNow
            {
                self.say(Level::Failure, TextRef::verbatim(reason.message()));
            }
            return;
        }
        // The licence field shows the answer to its own activation and removal: neither is a
        // refusal or a save for the band or the toast.
        if matches!(
            change,
            PreferencesChange::ActivateLicense(_)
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
        self.restart_pending |=
            outcome.is_ok() && matches!(change, PreferencesChange::SetUiStyle(_));
        let control = preference_control_id(change, terms);
        let resent = self.resending.take_if(|sent| sent == change).is_some();
        self.announcement = resent.then(|| {
            TextRef::new(if outcome.is_ok() {
                tessera_i18n::ids::UI_FEEDBACK_RETRY_SAVED
            } else {
                tessera_i18n::ids::UI_FEEDBACK_RETRY_FAILED
            })
        });
        self.said += u64::from(self.announcement.is_some());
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

    /// Clears what the saved change's control had pending, and floats the notice when the
    /// change wrote a preference. Only the save of the change that failed shows it can be
    /// written: a change of another control may write nothing at all.
    fn saved(&mut self, saved: &Kept) {
        self.pending.remove(&saved.control);
        self.write_failure
            .take_if(|(kept, _)| kept.control == saved.control);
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
        let news = self
            .write_failure
            .as_ref()
            .is_none_or(|(old, old_message)| {
                old_message != message || old.change.not_saved_toast_id() != toast_id
            });
        if news {
            self.float(Level::Failure, toast_id);
        }
        self.write_failure = Some((kept, message.to_owned()));
    }

    /// Keeps the refused change, with its reason, as the one the retry sends again.
    fn refused(&mut self, kept: Kept, failure: &ChangeFailure) {
        self.waits_on_permission = matches!(failure, ChangeFailure::NeedsPermission(_));
        // The new answer for this control replaces an older write failure.
        self.write_failure
            .take_if(|(old, _)| old.control == kept.control);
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
        self.floating = Some((self.toasts, level, text));
    }

    /// The toast on the window, a child of `window`; `None` when there is none.
    pub fn toast(&self) -> Option<TreeNode> {
        let (key, level, text) = self.floating.as_ref()?;
        Some(toast(
            &self.window,
            &key.to_string(),
            *level,
            text.clone(),
            None,
        ))
    }

    /// The first failure band, a child of `content`, for a reader of its words; `None` while
    /// there is none. See [`bands_under`](Self::bands_under).
    pub fn band(&self) -> Option<TreeNode> {
        self.bands_under(&self.content).into_iter().next()
    }

    /// The failure bands, children of `parent` (the head of the page shown, through
    /// [`with_band`](super::with_band)), the widest failure first: the stop, the broken file, the
    /// change that was not saved. None hides another: each one has a way out of its own.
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
        // Nothing can be written into a broken file; the permissions page still opens.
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
            .write_failure
            .as_ref()
            .map(|(_, message)| TextRef::verbatim(message.clone()));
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
            .find_map(|row| Some((row.output.clone(), row.name.clone(), row.layout?)));
    }

    /// The layout suggestion band, a child of `parent`; `None` while no suggestion is pending.
    pub fn layout_suggestion_band_under(&self, parent: &NodeId) -> Option<TreeNode> {
        let (_, name, layout) = self.layout_suggestion.as_ref()?;
        Some(layout_suggestion_band(parent, name, *layout))
    }

    /// The toast goes: the library calls this when [`lifetime`](super::lifetime) ends.
    pub fn expire(&mut self) {
        self.floating = None;
    }

    /// The press of the band's button, wherever the band stands, or nothing for any other node
    /// or input.
    pub fn on_event(&mut self, node: &NodeId, input: Edit) -> Option<NoticesRequest> {
        if input == Edit::Press && node.key("banner") == Some("stopped") {
            return Some(NoticesRequest::Resend(PreferencesChange::Relaunch));
        }
        if input == Edit::Press && node.key("banner") == Some("configuration") {
            return Some(NoticesRequest::Resend(match node.name()? {
                "action" => PreferencesChange::OpenConfigFile,
                "retry" => PreferencesChange::RetryConfiguration,
                _ => return None,
            }));
        }
        if input != Edit::Press {
            return None;
        }
        if node.key("banner") == Some("layout-suggestion") {
            let output = match node.name() {
                Some("action" | "dismiss") => self.layout_suggestion.take()?.0,
                _ => return None,
            };
            return Some(NoticesRequest::Resend(if node.name() == Some("action") {
                PreferencesChange::ApplyLayoutSuggestion { output }
            } else {
                PreferencesChange::DismissLayoutSuggestion { output }
            }));
        }
        // The action is the band's only control.
        if node.key("banner") != Some("save-failed") {
            return None;
        }
        if self.permission_remedy() {
            return Some(NoticesRequest::OpenPermissions);
        }
        // The change the write failed for, else the last refused one.
        let kept = self
            .write_failure
            .as_ref()
            .map(|(kept, _)| kept)
            .or(self.retry.as_ref())?;
        let change = kept.change.clone();
        self.resending = Some(change.clone());
        Some(NoticesRequest::Resend(change))
    }

    /// A page tells the reader `text` without drawing it: what an input of the page came to
    /// (a layout that moved, a rule that was removed). It stands as the [`voice`](Self::voice)
    /// until the next answer of the session or the next thing said.
    pub fn announce(&mut self, text: TextRef) {
        self.announcement = Some(text);
        self.said += 1;
    }

    /// The node that tells the reader what was last [announced](Self::announce) or what a
    /// retry answered: a status that draws nothing, a child of `window` keyed by how many
    /// things were said, so each one is told once, a repeat of the same words included.
    pub fn voice(&self) -> Option<TreeNode> {
        let text = self.announcement.clone()?;
        Some(
            TreeNode::new(
                self.window.keyed("voice", self.said.to_string()),
                NodeKind::Note,
            )
            .with_accessible_name(text)
            .with_layout(LayoutSpec {
                text: None,
                ..LayoutSpec::of(NodeKind::Note)
            })
            .with_live(Live::Polite),
        )
    }

    /// What the reader hears after a retry: the library speaks it through the platform's
    /// announce, it is not a toast.
    /// Whether a look was saved under this window, so it applies from the next start.
    #[must_use]
    pub const fn restart_pending(&self) -> bool {
        self.restart_pending
    }

    pub const fn announcement(&self) -> Option<&TextRef> {
        self.announcement.as_ref()
    }

    /// Whether the band's button opens the permissions page: the refused change waits on a
    /// permission, no write failed and the window has that page.
    const fn permission_remedy(&self) -> bool {
        self.permissions_page
            && self.write_failure.is_none()
            && self.retry.is_some()
            && self.waits_on_permission
    }
}
