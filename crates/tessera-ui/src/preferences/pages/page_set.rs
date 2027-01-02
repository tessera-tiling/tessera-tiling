// SPDX-License-Identifier: GPL-3.0-or-later
//! The registry that opens the page state of every Preferences section from one
//! [`WindowSession`]. A provider asks for a section and realizes the page it gets; it builds no
//! page state of its own.

use std::marker::PhantomData;
use std::rc::Rc;

use super::about_state::AboutPageState;
use super::areas_state::AreasPageState;
use super::driver::PreferencesPage;
use super::layouts_state::LayoutsPageState;
use super::rows::RowsError;
use super::rules::RulesPageState;
use super::settings_state::{SettingsState, sections};
use super::shortcuts::ShortcutsPageState;
use super::state::Snapshot;
use crate::extension::SectionContribution;
use crate::preferences::RulesState;
use crate::preferences::WindowSession;
use crate::preferences::edit::ControlId;
use crate::preferences::navigation::SectionId;
use crate::preferences::window_controller::PageOpener;
use crate::toolkit::id::NodeId;
use crate::toolkit::profile::Profile;
use crate::view_model::{PreferencesDraft, UiModel};
use tessera_i18n::Localizer;

/// Whether the platform keeps a chord for itself (its own menu keys).
pub type SharedReserved = Rc<dyn Fn(&str) -> bool>;

/// Opens the page of each section of one window.
pub struct PageSet<P: Profile> {
    session: WindowSession,
    window: NodeId,
    content: NodeId,
    reserved: Option<SharedReserved>,
    profile: PhantomData<P>,
}

impl<P: Profile + 'static> PageSet<P> {
    /// The pages of the window `window`, whose pages sit under `content`, over `session`.
    #[must_use]
    pub const fn new(session: WindowSession, window: NodeId, content: NodeId) -> Self {
        Self {
            session,
            window,
            content,
            reserved: None,
            profile: PhantomData,
        }
    }

    /// The Shortcuts page refuses the chords `reserved` names (the platform's own menu keys).
    #[must_use]
    pub fn with_reserved(mut self, reserved: SharedReserved) -> Self {
        self.reserved = Some(reserved);
        self
    }

    fn contribution(&self, section: SectionId) -> Option<&dyn SectionContribution> {
        self.session
            .sections
            .iter()
            .map(AsRef::as_ref)
            .find(|contribution| contribution.section() == section)
    }

    fn draft(&self) -> Snapshot {
        let session = self.session.clone();
        Box::new(move || {
            let mut ui = UiModel::for_locale(session.spoken().locale());
            ui.preferences = (session.snapshot_provider)();
            PreferencesDraft::from_model(ui)
        })
    }

    /// The page of `section`.
    ///
    /// # Errors
    ///
    /// The rows of a settings or layouts page could not be declared, or no contribution of the
    /// session opens the contributed `section`.
    pub fn open(&self, section: SectionId) -> Result<Box<dyn PreferencesPage>, RowsError> {
        let session = &self.session;
        let localizer = session.spoken();
        let snapshot = Rc::clone(&session.snapshot_provider);
        if let Some(contribution) = self.contribution(section) {
            return contribution.open(self.content.clone(), snapshot);
        }
        Ok(match section {
            SectionId::Layouts => Box::new(LayoutsPageState::<P>::new(
                self.content.clone(),
                localizer,
                self.draft(),
            )?),
            SectionId::Rules => {
                let state = RulesState::new(
                    snapshot(),
                    localizer,
                    Rc::clone(&session.open_windows),
                    session.click_picker.clone(),
                );
                Box::new(RulesPageState::new(
                    self.window.clone(),
                    state,
                    Box::new(move || snapshot()),
                ))
            }
            SectionId::Session => {
                let windows = Rc::clone(&session.open_windows);
                Box::new(AreasPageState::new(
                    self.content.clone(),
                    Box::new(move || (snapshot(), windows())),
                ))
            }
            SectionId::Shortcuts => {
                let page = ShortcutsPageState::new(
                    self.content.clone(),
                    localizer,
                    Box::new(move || snapshot()),
                );
                Box::new(match &self.reserved {
                    Some(reserved) => {
                        let reserved = Rc::clone(reserved);
                        page.with_reserved(Box::new(move |chord| reserved(chord)))
                    }
                    None => page,
                })
            }
            SectionId::About => Box::new(AboutPageState::new(
                self.content.clone(),
                snapshot,
                localizer,
            )),
            SectionId::Contributed(_) => {
                return Err(RowsError::Uncontributed {
                    section: section.id(),
                });
            }
            settings @ (SectionId::Application | SectionId::Spacing | SectionId::Mouse) => {
                debug_assert!(sections().contains(&settings));
                Box::new(SettingsState::<P>::new(
                    self.content.clone(),
                    settings,
                    localizer,
                    self.draft(),
                )?)
            }
        })
    }
}

impl<P: Profile + 'static> PageOpener for PageSet<P> {
    fn resolve(&self, wanted: SectionId) -> SectionId {
        crate::preferences::navigation::resolve(wanted, &(self.session.snapshot_provider)())
    }

    fn snapshot(&self) -> Option<crate::preferences::PreferencesModel> {
        Some((self.session.snapshot_provider)())
    }

    fn restorable_controls(&self, section: SectionId) -> &'static [ControlId] {
        self.contribution(section)
            .map_or(&[], SectionContribution::restorable_controls)
    }

    fn open(&self, section: SectionId) -> Result<Box<dyn PreferencesPage>, RowsError> {
        Self::open(self, section)
    }

    fn set_localizer(&self, localizer: Rc<Localizer>) {
        self.session.set_localizer(localizer);
    }
}

#[cfg(test)]
mod tests;
