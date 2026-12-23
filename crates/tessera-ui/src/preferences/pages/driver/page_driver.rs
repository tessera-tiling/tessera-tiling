// SPDX-License-Identifier: GPL-3.0-or-later
//! PageDriver: realizes the page tree through a toolkit factory and applies its effects.

use super::*;

/// Generic driver pairing a [`Realizer<F>`] with any [`PreferencesPage`].
pub struct PageDriver<F: ToolkitFactory> {
    pub(super) realizer: Realizer<F>,
    pub(super) drawn: DrawnValues,
    pub(super) localizer: Rc<Localizer>,
}

impl<F: ToolkitFactory> PageDriver<F> {
    /// Creates a driver wrapping `factory`, `drawn`, and `localizer`.
    #[must_use]
    pub fn new(factory: F, drawn: DrawnValues, localizer: Rc<Localizer>) -> Self {
        Self {
            realizer: Realizer::new(factory),
            drawn,
            localizer,
        }
    }

    /// Sets compact vs wide layout mode on the underlying [`Realizer`].
    pub const fn set_compact(&mut self, compact: bool) {
        self.realizer.set_compact(compact);
    }

    /// Updates [`DrawnValues`] used for subsequent realizations.
    pub const fn set_drawn(&mut self, drawn: DrawnValues) {
        self.drawn = drawn;
    }

    /// Updates the active [`Localizer`] used for subsequent realizations.
    pub fn set_localizer(&mut self, localizer: Rc<Localizer>) {
        self.localizer = localizer;
    }

    /// Borrows the underlying [`Realizer`].
    #[must_use]
    pub const fn realizer(&self) -> &Realizer<F> {
        &self.realizer
    }

    /// Mutably borrows the underlying [`Realizer`].
    #[must_use]
    pub const fn realizer_mut(&mut self) -> &mut Realizer<F> {
        &mut self.realizer
    }

    /// Realizes `page`'s current tree using `placement`.
    pub fn sync(
        &mut self,
        page: &dyn PreferencesPage,
        placement: Placement<'_>,
    ) -> Result<(), RealizeError> {
        self.realizer
            .realize(page.tree(), &self.drawn, &self.localizer, placement)
    }

    /// Dispatches `(node, input)` to `page`, applies tree/control realization effects,
    /// and returns all emitted [`PageEffect`] values.
    pub fn dispatch(
        &mut self,
        page: &mut dyn PreferencesPage,
        node: &NodeId,
        input: Edit,
        placement: Placement<'_>,
    ) -> Result<Vec<PageEffect>, RealizeError> {
        let effects = page.handle_event(node, input).unwrap_or_default();
        self.apply_effects(page, &effects, placement)?;
        Ok(effects)
    }

    /// Dispatches Escape to `page`, applies tree/control realization effects,
    /// and returns all emitted [`PageEffect`] values.
    pub fn escape(
        &mut self,
        page: &mut dyn PreferencesPage,
        placement: Placement<'_>,
    ) -> Result<Vec<PageEffect>, RealizeError> {
        let effects = page.handle_escape();
        self.apply_effects(page, &effects, placement)?;
        Ok(effects)
    }

    /// Notifies `page` that the session changed, re-realizing its tree.
    pub fn session_changed(
        &mut self,
        page: &mut dyn PreferencesPage,
        placement: Placement<'_>,
    ) -> Result<Vec<PageEffect>, RealizeError> {
        let effects = page.session_changed();
        self.apply_effects(page, &effects, placement)?;
        Ok(effects)
    }

    pub(super) fn apply_effects(
        &mut self,
        page: &dyn PreferencesPage,
        effects: &[PageEffect],
        placement: Placement<'_>,
    ) -> Result<(), RealizeError> {
        let mut renderer = AtPlacement {
            realizer: &mut self.realizer,
            drawn: &self.drawn,
            localizer: &self.localizer,
            placement,
        };
        apply_effects(page, &mut renderer, effects)
    }
}

/// How a toolkit brings a page tree to the screen: retained peers in containers
/// ([`Realizer`] with [`Placement::Containers`]), peers at solver frames (iced), or an
/// immediate-mode view that stores the tree and repaints (WinUI). The renderer owns its
/// placement.
pub trait PageRenderer {
    /// Brings the whole `tree` to the screen.
    ///
    /// # Errors
    ///
    /// The toolkit could not place a node.
    fn render(&mut self, tree: &Tree) -> Result<(), RealizeError>;

    /// Brings the control `node` back to the value its tree holds.
    fn refresh(&mut self, node: &NodeId);
}

/// A [`Realizer`] at one placement, as a [`PageRenderer`].
pub(super) struct AtPlacement<'a, 'p, F: ToolkitFactory> {
    pub(super) realizer: &'a mut Realizer<F>,
    pub(super) drawn: &'a DrawnValues,
    pub(super) localizer: &'a Localizer,
    pub(super) placement: Placement<'p>,
}

impl<F: ToolkitFactory> PageRenderer for AtPlacement<'_, '_, F> {
    fn render(&mut self, tree: &Tree) -> Result<(), RealizeError> {
        self.realizer
            .realize(tree, self.drawn, self.localizer, self.placement)
    }

    fn refresh(&mut self, node: &NodeId) {
        self.realizer.refresh(node);
    }
}

/// Carries out the effects `page` asked for that touch the screen: a rebuilt tree is rendered
/// once, then each control asked back to its value is refreshed. Every other effect is the
/// window's to run.
///
/// # Errors
///
/// The renderer could not place the tree.
pub fn apply_effects(
    page: &dyn PreferencesPage,
    renderer: &mut dyn PageRenderer,
    effects: &[PageEffect],
) -> Result<(), RealizeError> {
    if effects
        .iter()
        .any(|effect| matches!(effect, PageEffect::Realize))
    {
        renderer.render(page.tree())?;
    }
    for effect in effects {
        if let PageEffect::RefreshControl(id) = effect {
            renderer.refresh(id);
        }
    }
    Ok(())
}
