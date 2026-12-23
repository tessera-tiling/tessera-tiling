// SPDX-License-Identifier: GPL-3.0-or-later
//! A fake extension: one Preferences section, one tray entry and one icon. Its page holds the
//! generic shapes a contributed page uses: a text field the session can refuse, a folder
//! chooser, a followed listener and a change whose failed save the window reports.

use std::rc::Rc;

use tessera_ui::extension::{ContributedIcon, IconBundle, SectionContribution, contributed_change};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::{
    ContributedSection, NavGroup, SearchAnchor, SectionAnchors, SectionDescriptor, SectionId,
};
use tessera_ui::preferences::pages::driver::{Follow, PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::rows::RowsError;
use tessera_ui::preferences::pages::shell::headed;
use tessera_ui::preferences::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::{Level, Live, NodeKind, NodeState, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::id::NodeId;

/// The row of the section the fake extension declares, in a group of its own.
pub static FAKE_DESCRIPTOR: SectionDescriptor = SectionDescriptor {
    id: SectionId::Contributed(ContributedSection::of(&FAKE_DESCRIPTOR)),
    slug: "fake-extension",
    title_id: tessera_i18n::ids::UI_TAB_APPLICATION,
    header_description_id: tessera_i18n::ids::UI_HEADER_DESC_APPLICATION,
    icon_name: FAKE_ICON,
    glyph: None,
    group: NavGroup::Contributed(tessera_i18n::ids::UI_SECTION_INTEGRATION),
    anchors: SectionAnchors::Controls(&[
        SearchAnchor::control(FAKE_ANCHOR, tessera_i18n::ids::UI_SECTION_ACTIONS, &[]),
        SearchAnchor::control(
            FAKE_FOLDER_ANCHOR,
            tessera_i18n::ids::UI_SECTION_ACTIONS,
            &[],
        ),
    ]),
    requires: Some(tessera_ui::extension::Feature("fake-extension")),
    offered: |model| model.pages.contains_key(FAKE_SECTION.id()),
};

/// The sections the fake extension registers.
pub static FAKE_SECTIONS: [&SectionDescriptor; 1] = [&FAKE_DESCRIPTOR];

/// A registration that names the fake section twice.
pub static TWICE_FAKE_SECTIONS: [&SectionDescriptor; 2] = [&FAKE_DESCRIPTOR, &FAKE_DESCRIPTOR];

/// A registration whose slug is a core slug.
pub static CLASHING_SECTIONS: [&SectionDescriptor; 1] = [&CLASHING_DESCRIPTOR];

/// The section the fake extension builds the page of.
pub const FAKE_SECTION: SectionId =
    SectionId::Contributed(ContributedSection::of(&FAKE_DESCRIPTOR));

/// The search key of the one control of the fake section.
pub const FAKE_ANCHOR: &str = "fake-extension.control";

/// A second row with a core slug, which registration refuses.
static CLASHING_DESCRIPTOR: SectionDescriptor = SectionDescriptor {
    id: SectionId::Contributed(ContributedSection::of(&CLASHING_DESCRIPTOR)),
    slug: "about",
    ..FAKE_DESCRIPTOR
};

/// The key of the fake page's root, under the window's content.
pub const FAKE_PAGE: &str = "fake-extension-page";

/// The name of the fake extension's one icon, which its section shows.
pub const FAKE_ICON: &str = "fake-extension-symbolic";

/// The fake extension's icons.
pub const FAKE_ICONS: IconBundle = IconBundle {
    icons: &[ContributedIcon {
        name: FAKE_ICON,
        svg: b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"16\" height=\"16\" viewBox=\"0 0 24 24\"><path d=\"M 0 0 L 24 0 A 24 24 0 0 1 0 24 Z\"/></svg>",
        sf_symbol: None,
        glyph: "\u{E8F1}",
    }],
};

/// Registers the fake extension's section and icons in this process, as an extension build
/// does at start, and returns the page of its section. A second call keeps the first
/// registration.
pub fn register_fake_extension() -> Vec<std::sync::Arc<dyn SectionContribution>> {
    let _ = tessera_ui::register_sections(&FAKE_SECTIONS);
    let _ = tessera_ui::extension::register_icons(FAKE_ICONS);
    vec![std::sync::Arc::new(FakeSection)]
}

/// The caption of the button that sends the typed text.
pub const FAKE_SUBMIT: &str = "Apply text";

/// The caption of the button that asks for a folder.
pub const FAKE_CHOOSE: &str = "Choose folder";

/// The search key of the button that asks for a folder.
pub const FAKE_FOLDER_ANCHOR: &str = "fake-extension.folder";

/// The id of the fake page under `content`.
#[must_use]
pub fn fake_page_id(content: &NodeId) -> NodeId {
    content.child(FAKE_PAGE)
}

/// The block that holds the controls of the fake page, as a contributed page holds its own.
#[must_use]
pub fn fake_panel_id(page: &NodeId) -> NodeId {
    page.child("panel")
}

/// The text field of the fake page.
#[must_use]
pub fn fake_entry_id(page: &NodeId) -> NodeId {
    fake_panel_id(page).child("entry")
}

/// The button that sends the typed text.
#[must_use]
pub fn fake_submit_id(page: &NodeId) -> NodeId {
    fake_panel_id(page).child("submit")
}

/// The line that says why the text was refused; absent until it is.
#[must_use]
pub fn fake_reason_id(page: &NodeId) -> NodeId {
    fake_panel_id(page).child("reason")
}

/// The button that asks for a folder.
#[must_use]
pub fn fake_folder_id(page: &NodeId) -> NodeId {
    fake_panel_id(page).child("folder")
}

/// The line that says what the session's listener does; absent while it is stopped.
#[must_use]
pub fn fake_listener_id(page: &NodeId) -> NodeId {
    fake_panel_id(page).child("listener")
}

/// The change the fake page sends for the typed text: the page shows the answer itself.
#[must_use]
pub fn fake_text_change(text: &str) -> PreferencesChange {
    contributed_change(FAKE_SECTION, &serde_json::json!({ "text": text }), true)
}

/// The change the fake page sends for a chosen folder: the window shows a failed save.
#[must_use]
pub fn fake_folder_change(folder: &str) -> PreferencesChange {
    contributed_change(
        FAKE_SECTION,
        &serde_json::json!({ "folder": folder }),
        false,
    )
}

/// The fake page as the core realizes it: a text field the session can refuse, a button that
/// asks for a folder, and the session's listener status, which it follows while shown.
#[must_use]
pub fn fake_page(
    content: &NodeId,
    model: &PreferencesModel,
    text: &str,
    refusal: Option<&str>,
) -> TreeNode {
    let id = fake_page_id(content);
    let panel = TreeNode::new(fake_panel_id(&id), NodeKind::Group)
        .with_child(
            TreeNode::new(id.child("levels"), NodeKind::Group)
                .with_look(tessera_ui::toolkit::component::Look::Levels)
                .with_child(
                    TreeNode::new(
                        id.child("levels").keyed("level", "selected"),
                        NodeKind::Chip,
                    )
                    .with_text(TextRef::verbatim("See"))
                    .with_state(NodeState::Checked(true))
                    .with_prominent(),
                )
                .with_child(
                    TreeNode::new(id.child("levels").keyed("level", "other"), NodeKind::Chip)
                        .with_text(TextRef::verbatim("Change"))
                        .with_state(NodeState::Checked(false)),
                ),
        )
        .with_child(
            TreeNode::new(id.child("connect"), NodeKind::Button)
                .with_text(TextRef::verbatim(CONNECT))
                .with_anchor("fake.connect"),
        )
        .with_child(
            TreeNode::new(fake_entry_id(&id), NodeKind::TextField)
                .with_accessible_name(TextRef::verbatim(FAKE_SUBMIT))
                .with_state(NodeState::Text(text.to_owned())),
        )
        .with_child(
            TreeNode::new(fake_submit_id(&id), NodeKind::Button)
                .with_text(TextRef::verbatim(FAKE_SUBMIT))
                .with_anchor(FAKE_ANCHOR),
        )
        .with_children(refusal.map(|reason| {
            TreeNode::new(fake_reason_id(&id), NodeKind::Note)
                .with_text(TextRef::verbatim(reason))
                .with_level(Level::Failure)
                .with_live(Live::Polite)
        }))
        .with_child(
            TreeNode::new(fake_folder_id(&id), NodeKind::Button)
                .with_text(TextRef::verbatim(FAKE_CHOOSE))
                .with_anchor(FAKE_FOLDER_ANCHOR),
        )
        .with_children(
            model
                .general
                .mcp_listener
                .status_message_id()
                .map(|message| {
                    TreeNode::new(fake_listener_id(&id), NodeKind::Note)
                        .with_text(TextRef::new(message))
                        .with_live(Live::Polite)
                }),
        );
    let panel = if model.general.agent_revision > 0 {
        panel.with_children((0..60).map(|i| {
            TreeNode::new(id.keyed("event", i.to_string()), NodeKind::Note)
                .with_text(TextRef::verbatim(format!("Event {i}")))
        }))
    } else {
        panel
    };
    headed(
        TreeNode::new(id, NodeKind::Group).with_child(panel),
        FAKE_SECTION,
        model,
        None,
    )
}

/// What a preferences preview adds to the core window: the pages of the sections the
/// extension registered, and the sample state those pages show. A public preview runs with
/// [`Self::fake`]; a build that composes a real extension passes its own.
pub struct PreviewExtension {
    pub sections: Vec<std::sync::Arc<dyn SectionContribution>>,
    /// Called once on the preview model, after the core reference state.
    pub reference: fn(&mut PreferencesModel),
}

impl PreviewExtension {
    /// The fake extension of [`register_fake_extension`], with no state of its own.
    pub fn fake() -> Self {
        Self {
            sections: register_fake_extension(),
            reference: |_| {},
        }
    }
}

/// The fake page of one window: the typed text and the last refusal.
pub struct FakePage {
    sheet: Option<Tree>,
    back: bool,
    content: NodeId,
    snapshot: Rc<dyn Fn() -> PreferencesModel>,
    text: String,
    refusal: Option<String>,
    tree: Tree,
}

impl FakePage {
    /// The page under `content`, reading the session through `snapshot`.
    #[must_use]
    pub fn new(content: NodeId, snapshot: Rc<dyn Fn() -> PreferencesModel>) -> Self {
        let tree = Tree::new(fake_page(&content, &snapshot(), "", None))
            .expect("the fake page ids are unique");
        Self {
            content,
            snapshot,
            text: String::new(),
            sheet: None,
            back: false,
            refusal: None,
            tree,
        }
    }

    fn rebuild(&mut self) -> Vec<PageEffect> {
        self.tree = Tree::new(fake_page(
            &self.content,
            &(self.snapshot)(),
            &self.text,
            self.refusal.as_deref(),
        ))
        .expect("the fake page ids are unique");
        vec![PageEffect::Realize]
    }
}

pub const CONNECT: &str = "Connect an agent…";
pub const DONE: &str = "Close guide";
pub const CARDS: [&str; 4] = ["First", "Second", "Third", "<b>x</b>"];

/// Shared native exercise for each contributed page host.
pub fn check_connection_sheet(mut press: impl FnMut(&str), mut visible: impl FnMut(&str) -> bool) {
    press(CONNECT);
    for card in CARDS {
        assert!(visible(card), "{card}");
    }
    press(DONE);
    assert!(!visible(DONE));
}

impl PreferencesPage for FakePage {
    fn dialog(&self) -> Option<&Tree> {
        self.sheet.as_ref()
    }
    fn section(&self) -> SectionId {
        FAKE_SECTION
    }
    fn tree(&self) -> &Tree {
        &self.tree
    }
    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        let page = fake_page_id(&self.content);
        self.back = false;
        Some(match input {
            Edit::Press if *node == page.child("connect") => {
                use tessera_ui::preferences::pages::dialogs::{sheet, sheet_id, window_id};
                let id = sheet_id(&window_id(), "guide");
                let mut cards = CARDS
                    .into_iter()
                    .enumerate()
                    .map(|(i, text)| {
                        TreeNode::new(id.keyed("card", i.to_string()), NodeKind::Radio)
                            .with_state(NodeState::Checked(i == 0))
                            .with_text(TextRef::verbatim(text))
                    })
                    .collect::<Vec<_>>();
                cards.push(
                    TreeNode::new(id.child("done"), NodeKind::Button)
                        .with_text(TextRef::verbatim(DONE)),
                );
                self.sheet = Some(
                    Tree::new(sheet(
                        &window_id(),
                        "guide",
                        TextRef::verbatim(CONNECT),
                        cards,
                    ))
                    .unwrap(),
                );
                vec![PageEffect::Realize]
            }
            // Like the guide of a real page: a press on a card leaves the sheet open.
            Edit::Press if node.key("card").is_some() => Vec::new(),
            Edit::Press if self.sheet.is_some() => self.handle_escape(),
            Edit::Text(text) if *node == fake_entry_id(&page) => {
                // The field keeps its own caret and text; the page keeps a copy to send.
                self.text = text;
                if self.refusal.take().is_some() {
                    return Some(self.rebuild());
                }
                Vec::new()
            }
            Edit::Press if *node == fake_submit_id(&page) => {
                vec![PageEffect::Submit(fake_text_change(&self.text))]
            }
            Edit::Press if *node == fake_folder_id(&page) => vec![PageEffect::ChooseFolder {
                action: node.clone(),
                initial: None,
            }],
            _ => return None,
        })
    }
    fn handle_escape(&mut self) -> Vec<PageEffect> {
        if self.sheet.take().is_some() {
            self.back = true;
            return vec![PageEffect::Realize];
        }
        vec![PageEffect::PassEscape]
    }
    fn session_changed(&mut self) -> Vec<PageEffect> {
        self.rebuild()
    }
    fn folder_chosen(&mut self, folder: String) -> Vec<PageEffect> {
        vec![PageEffect::Submit(fake_folder_change(&folder))]
    }
    fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        if *change != fake_text_change(&self.text) {
            return Vec::new();
        }
        self.refusal = outcome
            .as_ref()
            .err()
            .map(|failure| failure.message().to_owned());
        self.rebuild()
    }
    fn focus_return(&self) -> Option<NodeId> {
        if self.back {
            return Some(fake_page_id(&self.content).child("connect"));
        }
        self.refusal
            .is_some()
            .then(|| fake_entry_id(&fake_page_id(&self.content)))
    }
    fn follows(&self) -> Follow {
        Follow::Listener
    }
}

/// Contributes [`FAKE_SECTION`] with a [`FakePage`].
pub struct FakeSection;

impl SectionContribution for FakeSection {
    fn section(&self) -> SectionId {
        FAKE_SECTION
    }

    fn open(
        &self,
        content: NodeId,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
    ) -> Result<Box<dyn PreferencesPage>, RowsError> {
        Ok(Box::new(FakePage::new(content, snapshot)))
    }
}

/// Navigation fixtures use the same feature declarations as any contributed group.
/// Each test runs in its own process because the registry is process-wide.
pub mod navigation_fixture {
    use super::*;
    use tessera_ui::extension::Feature;
    use tessera_ui::preferences::WindowSession;
    use tessera_ui::preferences::pages::{nav, notices::state::NoticesState, page_set::PageSet};
    use tessera_ui::preferences::window_controller::{
        WindowCommand, WindowController, WindowInput,
    };
    use tessera_ui::toolkit::{id::Surface, profile::Profile};

    macro_rules! page {
        ($name:ident, $slug:literal, $title:ident, $requires:expr) => {
            static $name: SectionDescriptor = SectionDescriptor {
                id: SectionId::Contributed(ContributedSection::of(&$name)),
                slug: $slug,
                title_id: tessera_i18n::ids::$title,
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
            .filter(|d| active && !(cfg!(windows) && d.slug == "agents"))
            .filter_map(|d| d.requires)
            .collect();
        GROUP
            .iter()
            .map(|d| {
                model.pages.insert(d.slug.into(), Default::default());
                (
                    d.id,
                    d.slug == "pro" || (active && !(cfg!(windows) && d.slug == "agents")),
                )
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
        tessera_ui::register_sections(&GROUP).expect("isolated navigation registry");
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
        let mut controller = WindowController::new(notices(), Default::default(), words)
            .with_pages(Box::new(PageSet::<UnitProfile>::new(
                session, window, content,
            )));
        let mut commands = Vec::new();
        update(&mut model.borrow_mut(), true);
        controller.handle(
            WindowInput::Open {
                page: Some(SYNC.slug.into()),
            },
            &mut commands,
        );
        assert_eq!(controller.shown(), SYNC.id);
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
        pages
    }
}

/// Exercise a contributed page through a provider's dialog selection and event lookup.
/// The page owns the draft even when a session update replaces the tree behind it.
pub fn assert_page_sheet(mut presented: impl FnMut(&dyn PreferencesPage) -> Option<TreeNode>) {
    use tessera_ui::preferences::pages::dialogs;
    struct Page {
        tree: Tree,
        dialog: Option<Tree>,
        opener: Option<NodeId>,
        draft: String,
    }
    impl Page {
        fn show(&mut self, key: &str) {
            let page = &self.tree.root().id;
            let id = dialogs::sheet_id(page, key);
            self.dialog = Some(
                Tree::new(dialogs::sheet(
                    page,
                    key,
                    TextRef::verbatim(self.draft.clone()),
                    [
                        TreeNode::new(id.child("cancel"), NodeKind::Button),
                        TreeNode::new(id.child("delete"), NodeKind::Button),
                    ],
                ))
                .unwrap(),
            );
        }
    }
    impl PreferencesPage for Page {
        fn section(&self) -> SectionId {
            FAKE_SECTION
        }
        fn tree(&self) -> &Tree {
            &self.tree
        }
        fn dialog(&self) -> Option<&Tree> {
            self.dialog.as_ref()
        }
        fn focus_return(&self) -> Option<NodeId> {
            self.opener.clone()
        }
        fn handle_event(&mut self, node: &NodeId, _: Edit) -> Option<Vec<PageEffect>> {
            match node.name()? {
                "new" | "edit" => {
                    self.opener = Some(node.clone());
                    self.show("edit");
                }
                "cancel" => self.dialog = None,
                "delete" => self.show("delete"),
                _ => return None,
            }
            Some(vec![PageEffect::Realize])
        }
        fn handle_escape(&mut self) -> Vec<PageEffect> {
            if self.dialog().unwrap().root().id.key("sheet") == Some("delete") {
                self.show("edit");
            } else {
                self.dialog = None;
            }
            vec![PageEffect::Realize]
        }
        fn session_changed(&mut self) -> Vec<PageEffect> {
            self.tree = Tree::new(
                self.tree
                    .root()
                    .clone()
                    .with_text(TextRef::verbatim("updated".to_owned())),
            )
            .unwrap();
            self.show("edit");
            vec![PageEffect::Realize]
        }
    }
    let id = fake_page_id(&dialogs::window_id().child("content"));
    let new = id.child("new");
    let edit = id.child("edit");
    let mut page = Page {
        tree: Tree::new(
            TreeNode::new(id.clone(), NodeKind::Group)
                .with_child(TreeNode::new(new.clone(), NodeKind::Button))
                .with_child(TreeNode::new(edit.clone(), NodeKind::Button)),
        )
        .unwrap(),
        dialog: None,
        opener: None,
        draft: String::new(),
    };
    let mut check = |page: &Page, key: &str| {
        if key.is_empty() {
            assert!(presented(page).is_none());
            return id.clone();
        }
        let shown = presented(page).expect("page sheet visible");
        assert_eq!(shown.id, dialogs::sheet_id(&id, key));
        assert_eq!(shown.text, page.dialog().unwrap().root().text);
        assert_eq!(
            dialogs::behavior(&shown).unwrap().escape,
            Some(shown.id.child("close"))
        );
        shown.id
    };
    page.handle_event(&new, Edit::Press).unwrap();
    let sheet = check(&page, "edit");
    page.handle_event(&sheet.child("cancel"), Edit::Press)
        .unwrap();
    assert_eq!(page.focus_return(), Some(new));
    check(&page, "");
    page.handle_event(&edit, Edit::Press).unwrap();
    check(&page, "edit");
    page.draft = "pending changes".into();
    page.session_changed();
    let sheet = check(&page, "edit");
    page.handle_event(&sheet.child("delete"), Edit::Press)
        .unwrap();
    check(&page, "delete");
    page.handle_escape();
    check(&page, "edit");
    page.handle_escape();
    assert!(presented(&page).is_none());
    assert_eq!(page.focus_return(), Some(edit));
}
