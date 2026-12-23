// SPDX-License-Identifier: GPL-3.0-or-later
//! The page sweep: every section of [`SECTIONS`] at the two widths and in the two schemes the
//! Preferences window is checked in, each as the core declares it inside the production shell.
//! A provider realizes each swept tree and hands its inventory to the invariants; a section the
//! core adds is swept with no fixture.

use std::rc::Rc;

use tessera_core::layout::{LayoutId, OutputClass, WindowId};
use tessera_i18n::Localizer;
use tessera_settings::FloatingBundle;

use crate::Platform;
use crate::preferences::edit::Edit;
use crate::preferences::navigation::{SECTIONS, SectionId};
use crate::preferences::pages::about;
use crate::preferences::pages::areas_state::{AreasPageState, AreasSnapshot};
use crate::preferences::pages::layouts_state::LayoutsPageState;
use crate::preferences::pages::rules::RulesPageState;
use crate::preferences::pages::settings_state::SettingsState;
use crate::preferences::pages::shell::shell;
use crate::preferences::pages::shortcuts::{self, ShortcutsPageState};
use crate::preferences::pages::state::Snapshot;
use crate::preferences::{
    AboutState, ArrangementChoice, ChangeFailure, LayoutSuggestionRow, OpenWindowRow, OpenWindows,
    PreferencesChange, PreferencesModel, RulesState, SessionTerms, WindowPlacement,
    WorkspaceAssignmentRow, WorkspaceLayoutRow,
};
use crate::toolkit::component::{Tree, TreeNode};
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::layout::{Axis, Direction, Rect, Size, Viewport, WindowSpec};
use crate::toolkit::names::ColorScheme;
use crate::toolkit::profile::Profile;
use crate::view_model::{PreferencesDraft, UiModel};

use super::PeerInventory;
use super::disabled_reason::controls;

mod dump;
mod transitions;
mod welcome;
pub use dump::{dump_swept_page, node_dump};
pub use transitions::{Transition, assert_patched_equals_fresh, patched_violations, transitions};
pub use welcome::{welcome_sweep, welcome_window_tree};

/// The window widths every page is checked at: the narrowest the window opens at and a wide one.
pub const SWEPT_WIDTHS: [u32; 2] = [430, 1120];
/// The schemes every page is checked in.
pub const SWEPT_SCHEMES: [ColorScheme; 2] = [ColorScheme::Light, ColorScheme::Dark];
/// The window height every page is checked at.
const SWEPT_HEIGHT: u32 = 800;

/// The session a swept page is built for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionState {
    /// Paused on a malformed line.
    BrokenConfiguration,
    /// Stopped after the window system went away, with a change that could not be saved: two bands.
    StoppedUnsaved,
    /// A fresh session with no open window.
    Fresh,
    MissingIntegration,
    /// A busy session: a landscape monitor with a long name and a portrait one, three areas of
    /// which "Home" holds no window, nine windows of which three float, one with a long title,
    /// layouts per monitor and five rules. The first area is selected.
    Populated,
    /// The busy session with "Home", the area with no window, selected.
    PopulatedEmptyArea,
    /// The busy session on a system that cannot move windows between areas: the board shows
    /// the monitors, the portrait one in its tall picture.
    PopulatedMonitors,
    /// A fresh session with the Shortcuts "Base combinations" fold opened by its own toggle.
    ShortcutsBasesOpen,
    /// A suggestion the session has not dismissed.
    LayoutSuggestion,
    /// The sheet for adding a rule.
    RuleEditor,
    /// A shortcut held by another application.
    ShortcutCollision,
    /// A session whose controls are off for a reason: no gaps, small windows not floated and
    /// two area rules.
    ControlsOff,
}

impl SessionState {
    /// The states `section` is swept in: every section fresh; the sections whose tree depends
    /// on the session's content populated as well, the Areas page in each of its boards, the
    /// Shortcuts page with its base combinations open, and the Spacing and Rules pages with
    /// their controls off.
    pub fn of(section: SectionId) -> &'static [SessionState] {
        match section {
            SectionId::Application => {
                &[Self::Fresh, Self::BrokenConfiguration, Self::StoppedUnsaved]
            }
            SectionId::Session => &[
                Self::Fresh,
                Self::MissingIntegration,
                Self::Populated,
                Self::PopulatedEmptyArea,
                Self::PopulatedMonitors,
            ],
            SectionId::Rules => &[
                Self::Fresh,
                Self::Populated,
                Self::RuleEditor,
                Self::ControlsOff,
            ],
            SectionId::Spacing => &[Self::Fresh, Self::ControlsOff],
            SectionId::Layouts => &[Self::Fresh, Self::Populated, Self::LayoutSuggestion],
            SectionId::Shortcuts => &[
                Self::Fresh,
                Self::ShortcutsBasesOpen,
                Self::ShortcutCollision,
            ],
            _ => &[Self::Fresh],
        }
    }
}

/// One page of the sweep: the section, the session, the room and the whole window tree that
/// shows it.
#[derive(Clone, Debug)]
pub struct SweptPage {
    pub section: SectionId,
    pub state: SessionState,
    pub scheme: ColorScheme,
    pub viewport: Viewport,
    pub tree: Tree,
}

/// Every section of [`SECTIONS`] × its [`SessionState::of`] × [`SWEPT_WIDTHS`] ×
/// [`SWEPT_SCHEMES`], in that order, each built by the core for an English session on `platform`
/// that offers every look: the platform's wording and the controls its window system leaves out.
pub fn sweep<P: Profile>(platform: Platform) -> impl Iterator<Item = SweptPage> {
    SECTIONS.iter().flat_map(move |section| {
        SessionState::of(section.id)
            .iter()
            .copied()
            .flat_map(move |state| {
                SWEPT_WIDTHS.into_iter().flat_map(move |width| {
                    SWEPT_SCHEMES.into_iter().map(move |scheme| SweptPage {
                        section: section.id,
                        state,
                        scheme,
                        viewport: viewport(width),
                        tree: window_tree::<P>(section.id, state, session_in(state, platform)),
                    })
                })
            })
    })
}

fn viewport(width: u32) -> Viewport {
    let size = Size {
        width,
        height: SWEPT_HEIGHT,
    };
    Viewport {
        size,
        compact: WindowSpec::PREFERENCES.viewport(size).compact,
    }
}

pub(super) fn session(platform: Platform) -> PreferencesModel {
    let mut model = UiModel::for_locale("en").preferences;
    crate::test_support::platform_session::apply_platform_session(
        &mut model,
        &Localizer::with_locale("en"),
        platform,
    );
    // The channel `capture::reference` and the prototype show, so the overlay rows are swept.
    model.general.notification_style = tessera_settings::NotificationStyle::Hud;
    model.custom_layouts = tessera_ui::extension::FeatureGate::Available;
    let providers: Vec<_> = crate::provider::UI_LOOKS
        .iter()
        .map(|look| look.provider)
        .collect();
    model.general.ui_styles = crate::view_model::ui_style_choices_for(&providers);
    model.layout_suggestions = vec![
        LayoutSuggestionRow {
            output: "DP-1".to_owned(),
            name: "DP-1".to_owned(),
            class: OutputClass::Standard,
            width_mm: 600,
            measured: true,
            layout: None,
        },
        LayoutSuggestionRow {
            output: "DP-2".to_owned(),
            name: "DP-2".to_owned(),
            class: OutputClass::Portrait,
            width_mm: 340,
            measured: false,
            layout: Some(LayoutId::Row),
        },
    ];
    model
}

/// One open window of `app` on monitor `output`, in `area`; every third one floats.
fn open_window(app: &str, title: &str, window: u64, area: u32, output: u32) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: String::new(),
        title: Some(title.to_owned()),
        placement: Some(WindowPlacement {
            output: Some(output),
            state: if window.is_multiple_of(3) {
                tessera_ui::preferences::PlacementState::Floating
            } else {
                tessera_ui::preferences::PlacementState::Tiled
            },
            ..WindowPlacement::new(WindowId::new(window), area)
        }),
        workspace: Some(area),
    }
}

/// One floating rule for `id`, naming the titles it matches.
fn floating_rule(id: &str, titles: &[&str], enabled: bool) -> FloatingBundle {
    FloatingBundle {
        bundle_id: id.to_owned(),
        window_titles: titles.iter().map(|title| (*title).to_owned()).collect(),
        enabled,
        open_in_main: false,
        sticky: false,
        open_fullscreen: false,
        float_placement: None,
    }
}

/// The busy session of [`SessionState::Populated`] and its open windows: a landscape monitor
/// with a long name and a portrait one, three areas of which "Home" holds no window, nine
/// windows of which three float, layouts chosen per monitor, three floating rules and two
/// area assignments.
fn populated_session(
    state: SessionState,
    platform: Platform,
) -> (PreferencesModel, Vec<OpenWindowRow>) {
    let mut model = session(platform);
    model.workspace_layout_rows = [(0, "Work"), (1, "Dev"), (2, "Home")]
        .map(|(workspace, name)| WorkspaceLayoutRow {
            workspace,
            name: name.to_owned(),
            layout: model.selected_layout,
        })
        .to_vec();
    let monitors = vec![
        (7, "Dell UltraSharp U2723QE Left Of The Desk".to_owned()),
        (9, "Portrait".to_owned()),
    ];
    model.monitor_move_targets = monitors.clone();
    model.monitors = monitors;
    model.monitor_sizes.insert(7, (2560, 1440));
    model.monitor_sizes.insert(9, (1080, 1920));
    model.focused_output = Some(7);
    match state {
        SessionState::PopulatedEmptyArea => model.active_workspace = 2,
        SessionState::PopulatedMonitors => {
            model.general.unavailable.insert(
                "workspaces.assignments".to_owned(),
                "Areas cannot be moved between".to_owned(),
            );
        }
        SessionState::BrokenConfiguration
        | SessionState::StoppedUnsaved
        | SessionState::MissingIntegration
        | SessionState::Fresh
        | SessionState::Populated
        | SessionState::ShortcutsBasesOpen
        | SessionState::LayoutSuggestion
        | SessionState::RuleEditor
        | SessionState::ShortcutCollision
        | SessionState::ControlsOff => {}
    }
    model.outputs = vec!["DP-1".to_owned(), "DP-2".to_owned()];
    model.arrangement = ArrangementChoice::IndependentPerOutput;
    model.floating.applications = vec![
        floating_rule("firefox", &["Picture-in-Picture"], true),
        floating_rule("gimp", &[], true),
        floating_rule("pavucontrol", &[], false),
    ];
    model.workspace_assignment_rows = vec![
        WorkspaceAssignmentRow {
            enabled: true,
            id: "slack".to_owned(),
            window_titles: Vec::new(),
            workspace: 0,
        },
        WorkspaceAssignmentRow {
            enabled: true,
            id: "code".to_owned(),
            window_titles: vec!["tessera-tiling-src".to_owned()],
            workspace: 1,
        },
    ];
    let windows = vec![
        open_window("Slack", "general - Tessera team", 10, 0, 7),
        open_window("Firefox", "Layout invariants - Mozilla Firefox", 11, 0, 7),
        open_window("Firefox", "Inbox", 12, 1, 9),
        open_window("gdb", "gdb ./target/debug/tessera", 13, 0, 7),
        open_window(
            "Code",
            "layout_invariants.rs - tessera-tiling-src - Visual Studio Code - a title too long for one row",
            14,
            0,
            7,
        ),
        open_window("Code", "areas.rs - tessera-tiling-src", 15, 1, 9),
        open_window("Code", "Welcome", 16, 1, 9),
        open_window("Terminal", "cargo nextest run --locked", 17, 0, 9),
        open_window("Safari", "Human Interface Guidelines", 18, 0, 7),
    ];
    (model, windows)
}

/// The session of `state` on `platform` and its open windows.
fn session_in(state: SessionState, platform: Platform) -> (PreferencesModel, Vec<OpenWindowRow>) {
    match state {
        SessionState::BrokenConfiguration => {
            let mut model = session(platform);
            model.tiling_enabled = false;
            model.configuration_fault = Some(tessera_ui::preferences::ConfigurationFault {
                title: "The configuration file has an error on line 14".into(),
                code: Some("14  window-margin-size: 8px".into()),
                reason: "Use a whole number.".into(),
            });
            (model, Vec::new())
        }
        SessionState::StoppedUnsaved => {
            let mut model = session(platform);
            model.stopped = true;
            (model, Vec::new())
        }
        SessionState::ShortcutCollision => {
            let mut model = session(platform);
            model
                .shortcuts
                .command_accelerators
                .insert("focus-main".into(), "<Super>j".into());
            model
                .shortcuts
                .collisions
                .push(crate::preferences::ShortcutCollisionRow {
                    command: "focus-main".into(),
                    accelerator: "<Super>j".into(),
                    owner: "Terminal".into(),
                });
            (model, Vec::new())
        }
        SessionState::Fresh
        | SessionState::LayoutSuggestion
        | SessionState::RuleEditor
        | SessionState::ShortcutsBasesOpen => (session(platform), Vec::new()),
        SessionState::ControlsOff => (controls(platform, true), Vec::new()),
        SessionState::MissingIntegration => {
            let mut model = session(platform);
            crate::preferences::capture::missing_integration(&mut model);
            (model, Vec::new())
        }
        populated => populated_session(populated, platform),
    }
}

/// The page of `section` in `session` as the core builds it, under the content column, in the
/// page state `state` names.
fn page_tree<P: Profile>(
    section: SectionId,
    state: SessionState,
    (model, windows): (PreferencesModel, Vec<OpenWindowRow>),
    localizer: &Rc<Localizer>,
) -> Tree {
    let window = NodeId::root(Surface::Preferences).child("window");
    let content = window.child("content");
    let draft = || -> Snapshot {
        let model = model.clone();
        Box::new(move || {
            let mut ui = UiModel::for_locale(model.locale);
            ui.preferences = model.clone();
            PreferencesDraft::from_model(ui)
        })
    };
    let snapshot = || {
        let model = model.clone();
        Box::new(move || model.clone()) as Box<dyn Fn() -> PreferencesModel>
    };
    let settings = |section| {
        SettingsState::<P>::new(content.clone(), section, Rc::clone(localizer), draft())
            .expect("the settings page builds")
            .tree()
            .clone()
    };
    match section {
        SectionId::Application | SectionId::Spacing | SectionId::Mouse => settings(section),
        SectionId::Session => {
            let model = model.clone();
            let snapshot = Box::new(move || (model.clone(), OpenWindows::Listed(windows.clone())))
                as AreasSnapshot;
            AreasPageState::new(content, snapshot).tree().clone()
        }
        SectionId::Rules => {
            let rules = RulesState::new(
                model.clone(),
                Rc::clone(localizer),
                Rc::new(move || OpenWindows::Listed(windows.clone())),
                None,
            );
            let mut page = RulesPageState::new(window, rules, snapshot());
            if state == SessionState::RuleEditor {
                page.open_new_rule(None, None);
                return page.dialog().expect("the editor opens").clone();
            }
            page.tree().clone()
        }
        SectionId::Shortcuts => {
            let bases = shortcuts::page_id(&content).child("bases");
            let mut page = ShortcutsPageState::new(content, Rc::clone(localizer), snapshot());
            if state == SessionState::ShortcutsBasesOpen {
                page.on_event(&bases, Edit::Press);
            } else if state == SessionState::ShortcutCollision {
                page.show_conflicts();
            }
            page.tree().clone()
        }
        SectionId::Layouts => {
            let page = LayoutsPageState::<P>::new(content.clone(), Rc::clone(localizer), draft())
                .expect("the layouts page builds");
            if state == SessionState::LayoutSuggestion {
                use crate::preferences::pages::notices::{state::NoticesState, with_band};
                let mut notices = NoticesState::new(window, content, true, false);
                notices.offer_layout_suggestion(&model.layout_suggestions);
                with_band(page.tree(), &notices)
            } else {
                page.tree().clone()
            }
        }
        SectionId::About => {
            let state = AboutState::new(model.clone(), Rc::clone(localizer));
            Tree::new(about::page(&content, &state, &model)).expect("the about page is a tree")
        }
        SectionId::Contributed(_) => panic!("the sweep builds only the core pages"),
    }
}

/// The production shell showing `section` in `state`, its page grafted into the content column.
pub(super) fn window_tree<P: Profile>(
    section: SectionId,
    state: SessionState,
    session: (PreferencesModel, Vec<OpenWindowRow>),
) -> Tree {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut notices = tessera_ui::preferences::pages::notices::state::NoticesState::new(
        NodeId::root(Surface::Preferences),
        NodeId::root(Surface::Preferences).child("content"),
        false,
        false,
    );
    notices.follow_configuration(&session.0);
    if state == SessionState::StoppedUnsaved {
        let unsaved = ChangeFailure::NotSaved {
            message: localizer.text("ui-feedback-not-saved"),
            detail: "disk full".to_owned(),
        };
        notices.record(
            &PreferencesChange::SetFocusFollowsMouse(true),
            &Err(unsaved),
            SessionTerms::default(),
        );
    }
    let page = page_tree::<P>(section, state, session, &localizer);
    // The modal editor has its own root and viewport, outside the content column.
    if state == SessionState::RuleEditor {
        return page;
    }
    let page = tessera_ui::preferences::pages::notices::with_band(&page, &notices);
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    fn graft(node: &mut TreeNode, content: &NodeId, page: &TreeNode) -> bool {
        if node.id == *content {
            node.children = vec![page.clone()];
            return true;
        }
        node.children
            .iter_mut()
            .any(|child| graft(child, content, page))
    }
    let mut root = shell(|_| true, section, None).root().clone();
    assert!(
        graft(&mut root, &content, page.root()),
        "the production shell has a content column"
    );
    Tree::new(root).expect("the shell with the grafted page is a tree")
}

/// Every pair of placed siblings `inventory` shows out of the order `tree` declares: down a
/// vertical flow each starts at or below the one before it; along a horizontal flow each
/// follows the one before it in the reading direction, or starts a line below it. A part that
/// stands before the title of its row leads its siblings.
pub fn order_violations(tree: &Tree, inventory: &impl PeerInventory) -> Vec<String> {
    let tolerance = i64::from(inventory.tolerance());
    let rtl = inventory.direction() == Direction::Rtl;
    let mut violations = Vec::new();
    for node in tree.nodes() {
        // A part that stands before the title of its row comes first, wherever it is declared.
        let leading = node
            .children
            .iter()
            .filter(|child| child.layout.before_title);
        let rest = node
            .children
            .iter()
            .filter(|child| !child.layout.before_title);
        let placed: Vec<(&TreeNode, Rect)> = leading
            .chain(rest)
            .filter_map(|child| Some((child, inventory.peer(&child.id)?.rect)))
            .filter(|(_, rect)| rect.width > 0 && rect.height > 0)
            .collect();
        for pair in placed.windows(2) {
            let ((before_node, before), (after_node, after)) = (pair[0], pair[1]);
            let (before_id, after_id) = (&before_node.id, &after_node.id);
            // An inline phrase that runs on in the last line of the text before it follows that
            // text in reading order, inside its box.
            if super::invariants::runs_on(inventory, before_node, before, after_node, after) {
                continue;
            }
            let (top, bottom) = (i64::from(after.y), i64::from(before.y + before.height));
            let follows = match node.layout.axis {
                Axis::Vertical => i64::from(after.y) + tolerance >= i64::from(before.y),
                Axis::Horizontal => {
                    let along = if rtl {
                        i64::from(after.x + after.width) <= i64::from(before.x) + tolerance
                    } else {
                        i64::from(after.x) + tolerance >= i64::from(before.x + before.width)
                    };
                    along || top + tolerance >= bottom
                }
            };
            let composed =
                inventory.nests(before_id, after_id) || inventory.nests(after_id, before_id);
            if !follows && !composed {
                violations.push(format!(
                    "{after_id:?} at {after:?} does not follow {before_id:?} at {before:?}"
                ));
            }
        }
    }
    violations
}

/// The secondary surface has its own opening width and no section or sidebar.
pub fn welcome_sweep(platform: Platform) -> impl Iterator<Item = (Tree, Viewport, ColorScheme)> {
    tessera_i18n::shipped_locales()
        .into_iter()
        .flat_map(move |locale| {
            [
                (true, false, Some(true)),
                (false, true, Some(false)),
                (false, false, None),
            ]
            .into_iter()
            .flat_map(move |(can_arrange, needs_permission, start_at_login)| {
                let localizer = Localizer::with_locale(locale);
                let mut model = UiModel::for_locale(locale).preferences;
                crate::test_support::platform_session::apply_platform_session(
                    &mut model, &localizer, platform,
                );
                model.welcome = Some(tessera_ui::preferences::Welcome {
                    can_arrange,
                    needs_permission,
                    start_at_login,
                });
                let mut root = tessera_ui::preferences::welcome::tree(&model).unwrap();
                assert_welcome(&root, &model);
                fn localize(node: &mut TreeNode, l: &Localizer) {
                    if let Some(text) = node.text.as_mut() {
                        *text = crate::toolkit::component::TextRef::verbatim(text.resolve(l));
                    }
                    for child in &mut node.children {
                        localize(child, l);
                    }
                }
                localize(&mut root, &localizer);
                let tree = Tree::new(root).unwrap();
                [430, 640].into_iter().flat_map(move |width| {
                    let tree = tree.clone();
                    SWEPT_SCHEMES
                        .into_iter()
                        .map(move |scheme| (tree.clone(), viewport(width), scheme))
                })
            })
        })
}

/// An interactive secondary surface for the native provider value checks.
pub fn welcome_window_tree() -> Tree {
    let mut model = UiModel::for_locale("en").preferences;
    model.welcome = Some(tessera_ui::preferences::Welcome {
        can_arrange: true,
        needs_permission: false,
        start_at_login: Some(true),
    });
    let root = tessera_ui::preferences::welcome::tree(&model).unwrap();
    assert_welcome(&root, &model);
    Tree::new(root).unwrap()
}

fn assert_welcome(root: &TreeNode, model: &PreferencesModel) {
    use tessera_ui::preferences::{PreferencesChange as C, WelcomePress as P, welcome};
    let state = model.welcome.unwrap();
    let footer = root.children.last().unwrap();
    let later = footer.id.child("later");
    let main = welcome::main_button();
    assert_eq!(footer.children.len(), 2);
    assert_eq!(footer.children[0].id, later);
    assert_eq!(footer.children[1].id, main);
    let expected = if state.can_arrange || state.needs_permission {
        &main
    } else {
        &later
    };
    assert_eq!(welcome::initial_focus(footer), expected);
    assert_eq!(
        welcome::event(state, &later, Edit::Press),
        Some(welcome::Action::Change(C::PressWelcome(P::NotNow)))
    );
    let action = if state.needs_permission {
        Some(welcome::Action::Permissions)
    } else if state.can_arrange {
        Some(welcome::Action::Change(C::PressWelcome(P::Arrange)))
    } else {
        None
    };
    assert_eq!(welcome::event(state, &main, Edit::Press), action);
    let login = &root.children[root.children.len() - 2];
    assert_eq!(login.id, root.id.child("login"));
    assert_eq!(
        welcome::event(state, &login.id, Edit::Toggle(false)),
        state
            .start_at_login
            .map(|_| welcome::Action::Change(C::SetWelcomeStartAtLogin(false)))
    );
}
