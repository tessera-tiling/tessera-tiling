// SPDX-License-Identifier: GPL-3.0-or-later
//! Navigation fixtures use the same feature declarations as any contributed group.
//! Tests can share the process-wide registry only with the same ordered descriptors.

use super::*;
use tessera_ui::extension::Feature;
use tessera_ui::preferences::WindowSession;
use tessera_ui::preferences::pages::{nav, notices::state::NoticesState, page_set::PageSet};
use tessera_ui::preferences::window_controller::{WindowCommand, WindowController, WindowInput};
use tessera_ui::toolkit::{id::Surface, profile::Profile};

macro_rules! page {
    ($name:ident, $slug:literal, $title:ident, $requires:expr) => {
        static $name: SectionDescriptor = SectionDescriptor {
            id: SectionId::Contributed(ContributedSection::of(&$name)),
            slug: $slug,
            title_id: tessera_i18n::ids::$title,
            heading_id: None,
            requires: $requires,
            offered: |model| model.pages.contains_key($slug),
            anchors: SectionAnchors::Controls(&[SearchAnchor::control(
                concat!($slug, ".item"),
                tessera_i18n::ids::UI_SECTION_ACTIONS,
                &[],
            )]),
            ..FAKE_DESCRIPTOR
        };
    };
}
page!(ACTIVATE, "pro", UI_HEADER_DESC_APPLICATION, None);
page!(SYNC, "sync", UI_HEADER_DESC_SESSION, Some(Feature("sync")));
page!(AGENTS, "agents", UI_HEADER_DESC_RULES, Some(Feature("mcp")));
page!(
    SESSIONS,
    "window-sessions",
    UI_HEADER_DESC_LAYOUTS,
    Some(Feature("window-sessions"))
);
page!(
    PROFILES,
    "profiles",
    UI_HEADER_DESC_SHORTCUTS,
    Some(Feature("profiles"))
);
static GROUP: [&SectionDescriptor; 5] = [&ACTIVATE, &SYNC, &AGENTS, &SESSIONS, &PROFILES];

struct Page(SectionId);
impl SectionContribution for Page {
    fn section(&self) -> SectionId {
        self.0
    }
    fn open(
        &self,
        content: NodeId,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
    ) -> Result<Box<dyn PreferencesPage>, RowsError> {
        Ok(Box::new(FakePage::new(content, snapshot)))
    }
}

/// Keep stored pages present even after the grant disappears.
pub fn update(model: &mut PreferencesModel, active: bool) -> Vec<(SectionId, bool)> {
    model.features = GROUP
        .iter()
        .filter(|_| active)
        .filter_map(|d| d.requires)
        .collect();
    GROUP
        .iter()
        .map(|d| {
            model.pages.insert(d.slug.into(), Default::default());
            (d.id, d.slug == "pro" || active)
        })
        .collect()
}

struct UnitProfile;
impl Profile for UnitProfile {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = ();
    fn role(_: NodeKind) {}
    fn sidebar_role() {}
}

/// Run the provider-independent command contract before checking the native projection.
pub fn register() -> Vec<std::sync::Arc<dyn SectionContribution>> {
    register_with_loss(|_| {})
}

/// Deliver just the withdrawal to a background host. A presentation would bring it forward.
pub fn background_loss(
    host: &mut impl tessera_ui::preferences::window_controller::WindowHost,
) -> NodeId {
    let _pages = register_with_loss(|commands| {
        for command in commands {
            host.apply(command);
        }
    });
    nav::item_id(ACTIVATE.id)
}

fn register_with_loss(
    observe: impl FnOnce(Vec<WindowCommand>),
) -> Vec<std::sync::Arc<dyn SectionContribution>> {
    if let Err(error) = tessera_ui::register_sections(&GROUP) {
        let registered = tessera_ui::registered_sections();
        assert!(
            matches!(error, tessera_ui::SectionRegistryError::AlreadyRegistered)
                && registered.len() == GROUP.len()
                && registered
                    .iter()
                    .zip(GROUP)
                    .all(|(&a, b)| std::ptr::eq(a, b)),
            "navigation registry: {error:?}"
        );
    }
    let _ = tessera_ui::extension::register_icons(FAKE_ICONS);
    let pages: Vec<std::sync::Arc<dyn SectionContribution>> = GROUP
        .iter()
        .map(|d| std::sync::Arc::new(Page(d.id)) as std::sync::Arc<dyn SectionContribution>)
        .collect();
    let words = Rc::new(tessera_i18n::Localizer::with_locale("en"));
    let model = Rc::new(std::cell::RefCell::new(PreferencesModel::new(&words)));
    let snapshot = model.clone();
    let window = NodeId::root(Surface::Preferences).child("window");
    let content = window.child("content");
    let notices = || NoticesState::new(window.clone(), content.clone(), true, false);
    let session = WindowSession::new(
        words.clone(),
        Rc::new(|_| Ok(())),
        Rc::new(move || snapshot.borrow().clone()),
        notices(),
    )
    .with_sections(pages.clone());
    let mut controller = WindowController::new(notices(), Default::default(), words).with_pages(
        Box::new(PageSet::<UnitProfile>::new(session, window, content)),
    );
    let mut commands = Vec::new();
    update(&mut model.borrow_mut(), true);
    controller.handle(
        WindowInput::Open {
            page: Some(SYNC.slug.into()),
        },
        &mut commands,
    );
    assert_eq!(controller.shown(), SYNC.id);
    controller.handle(WindowInput::SectionPicked(AGENTS.id), &mut commands);
    assert_eq!(controller.shown(), AGENTS.id);
    let shell = tessera_ui::preferences::pages::shell::shell_with(
        |section| section.offered(&model.borrow()),
        controller.shown(),
        None,
        &Default::default(),
    );
    crate::conformance::assert_only_selected(
        AGENTS.id,
        shell
            .nodes()
            .filter(|node| node.kind == NodeKind::NavItem)
            .filter_map(|node| {
                let section = nav::section_of(&node.id)?;
                Some((section, matches!(node.state, NodeState::Checked(true))))
            }),
    );
    controller.handle(WindowInput::SectionPicked(SYNC.id), &mut commands);
    // A missing folder can withdraw the page while its feature remains granted.
    commands.clear();
    model.borrow_mut().pages.remove(SYNC.slug);
    controller.handle(WindowInput::ModelChanged, &mut commands);
    assert_eq!(controller.shown(), ACTIVATE.id);
    let ended = WindowCommand::Announce(tessera_ui::toolkit::component::TextRef::new(
        tessera_i18n::ids::UI_PRO_ENDED,
    ));
    assert!(!commands.contains(&ended));
    update(&mut model.borrow_mut(), true);
    controller.handle(WindowInput::SectionPicked(SYNC.id), &mut commands);
    assert_eq!(controller.shown(), SYNC.id);
    commands.clear();
    update(&mut model.borrow_mut(), false);
    controller.handle(WindowInput::ModelChanged, &mut commands);
    assert_eq!(controller.shown(), ACTIVATE.id);
    assert!(commands.contains(&ended));
    assert!(commands.contains(&WindowCommand::Focus(nav::item_id(ACTIVATE.id))));
    assert!(!commands.contains(&WindowCommand::Present));
    observe(commands);
    pages
}
