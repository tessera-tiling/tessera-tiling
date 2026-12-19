// SPDX-License-Identifier: GPL-3.0-or-later
//! Contract tests for WinUI 3 dialogs, confirmations, and sheets:
//! every secondary surface declared by `tessera-ui` maps to `ContentDialog`,
//! resolves its size exclusively from `WinUiTranslation`, realizes cleanly
//! through `WinUiToolkitFactory` within the conformance ratchet, and routes
//! lifecycle and cancel/confirm edits through `DialogsState` and `RulesPageState`.

use std::collections::BTreeMap;
use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::integration::{
    IntegrationAction, IntegrationKind, IntegrationState, IntegrationStatus,
};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::dialogs::{
    CheatSheetEntry, DialogHeight, DialogRequest, DialogResult, DialogsState, add_to_cycle,
    behavior, consent, default_button, reset_layouts, shortcuts_cheat_sheet, window_id,
};
use tessera_ui::preferences::pages::driver::{PageEffect, settle};
use tessera_ui::preferences::pages::rule_editor;
use tessera_ui::preferences::pages::rules::{self, RulesPageState};
use tessera_ui::preferences::{
    OpenWindows, PreferencesChange, PreferencesModel, RuleSource, RulesState,
};
use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Direction, Rect, Size, Viewport, dialog_size, solve};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::peers::{DialogPeer, Peer};
use tessera_ui::toolkit::profile::{Profile, RoleSite};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_test_support::conformance::{
    PeerFacts, PeerInventory, assert_names_follow_tree, assert_peers_conform,
    assert_tolerance_ratchet,
};
use tessera_ui_windows::{
    WinUiDialogPeer, WinUiPeer, WinUiProfile, WinUiToolkitFactory, WinUiTranslation,
};

const VIEWPORT: Viewport = Viewport {
    size: Size {
        width: 900,
        height: 760,
    },
    compact: false,
};

struct RecordedPeer {
    role: &'static str,
    accessible_name: String,
    rect: Rect,
    state: NodeState,
    selected: Option<usize>,
    enabled: bool,
}

#[derive(Default)]
struct RecordingFactory {
    inner: WinUiToolkitFactory,
    records: BTreeMap<NodeId, RecordedPeer>,
    kinds: BTreeMap<NodeId, NodeKind>,
}

impl RecordingFactory {
    fn record(&mut self, node: &ResolvedNode) {
        let parent = node
            .parent
            .as_ref()
            .and_then(|parent_id| self.kinds.get(parent_id).copied());
        let role = WinUiProfile::role_at(&RoleSite::of_resolved(node, parent));
        let rect = match node.position {
            Position::Frame(rect) => rect,
            Position::Container(_) => Rect {
                x: 0,
                y: 0,
                width: 0,
                height: 0,
            },
        };
        let accessible_name = node
            .accessible_name
            .clone()
            .or_else(|| node.text.clone())
            .unwrap_or_default();
        self.kinds.insert(node.id.clone(), node.kind);
        self.records.insert(
            node.id.clone(),
            RecordedPeer {
                role,
                accessible_name,
                rect,
                state: node.state.clone(),
                selected: node.selected,
                enabled: node.enabled,
            },
        );
    }
}

macro_rules! record_methods {
    ($($method:ident => $peer:ident),* $(,)?) => {
        $(fn $method(&mut self, node: &ResolvedNode) -> Self::$peer {
            self.record(node);
            self.inner.$method(node)
        })*
    };
}

impl ToolkitFactory for RecordingFactory {
    type Control = WinUiPeer;
    type Window = WinUiPeer;
    type List = WinUiPeer;
    type Card = WinUiPeer;
    type Board = WinUiPeer;
    type Dialog = WinUiDialogPeer;
    type Toast = WinUiPeer;
    type ShortcutRecorder = WinUiPeer;
    type Search = WinUiPeer;
    type Diagram = WinUiPeer;
    type Hud = WinUiPeer;
    type Tray = WinUiPeer;
    type Notifier = WinUiPeer;
    record_methods! {
        window => Window,
        header => Control,
        footer => Control,
        sidebar => Control,
        nav_item => Control,
        search => Search,
        page => Control,
        group => Control,
        fold => Control,
        card => Card,
        list => List,
        list_row => Control,
        chip => Control,
        diagram => Diagram,
        preview => Diagram,
        switch => Control,
        choice => Control,
        radio => Control,
        entry => Control,
        number => Control,
        color => Control,
        button => Control,
        menu_button => Control,
        link => Control,
        note => Control,
        field_button => Control,
        feedback => Control,
        info => Control,
        banner => Control,
        table => Control,
        dialog => Dialog,
        question => Dialog,
        sheet => Dialog,
        toast => Toast,
        secondary_surface => Dialog,
        hud => Hud,
        tray_menu => Tray,
        menu_item => Control,
        notification => Notifier,
        shortcut_recorder => ShortcutRecorder,
        area_board => Board,
        search_popup => Search,
        text_field => Control,
        separator => Control,
    }
}

struct WinUiInventory<'a> {
    records: &'a BTreeMap<NodeId, RecordedPeer>,
}

impl PeerInventory for WinUiInventory<'_> {
    type Role = &'static str;

    fn peer(&self, id: &NodeId) -> Option<PeerFacts<&'static str>> {
        let record = self.records.get(id)?;
        Some(PeerFacts {
            role: record.role,
            accessible_name: record.accessible_name.clone(),
            rect: record.rect,
            state: record.state.clone(),
            selected: record.selected,
            enabled: record.enabled,
        })
    }

    fn viewport(&self) -> Viewport {
        VIEWPORT
    }

    fn drawn(&self) -> &DrawnValues {
        &DrawnValues::DEFAULT
    }

    fn measure(&self, _: &TreeNode, _: u32) -> Size {
        Size {
            width: 0,
            height: 0,
        }
    }

    fn tolerance(&self) -> u32 {
        0
    }

    fn localizer(&self) -> Localizer {
        Localizer::with_locale("en")
    }
}

fn integration_status(state: IntegrationState) -> IntegrationStatus {
    IntegrationStatus {
        kind: IntegrationKind::new(
            tessera_i18n::ids::UI_INTEGRATION_GNOME_TITLE,
            tessera_i18n::ids::UI_INTEGRATION_GNOME_DESCRIPTION,
            tessera_i18n::ids::UI_SECTION_INTEGRATION,
        ),
        state,
        location: "fixture-location".to_owned(),
    }
}

fn rule_editor_tree() -> Tree {
    let window = window_id();
    let localizer = Rc::new(Localizer::with_locale("en"));
    let model = PreferencesModel::new(&localizer);
    let rules = RulesState::new(
        model,
        localizer,
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let node = rule_editor::dialog(&window, &Default::default(), &rules, &Default::default());
    Tree::new(node).expect("rule editor is a tree")
}

fn secondary_surfaces() -> Vec<(&'static str, Tree)> {
    let window = window_id();
    let cheat_entries = vec![CheatSheetEntry {
        section: tessera_i18n::ids::UI_SHORTCUTS_GROUP_LAYOUTS,
        label: "Toggle tiling".to_owned(),
        keycaps: vec!["Ctrl".to_owned(), "Alt".to_owned(), "T".to_owned()],
    }];
    vec![
        (
            "reset-layouts",
            Tree::new(reset_layouts(&window)).expect("reset question"),
        ),
        (
            "consent-install",
            Tree::new(consent(
                &window,
                IntegrationAction::Install,
                &integration_status(IntegrationState::Absent),
            ))
            .expect("consent install"),
        ),
        (
            "consent-remove",
            Tree::new(consent(
                &window,
                IntegrationAction::Remove,
                &integration_status(IntegrationState::Installed),
            ))
            .expect("consent remove"),
        ),
        (
            "add-to-cycle",
            Tree::new(add_to_cycle(
                &window,
                &[LayoutId::Grid, LayoutId::Bsp],
                &DrawnValues::DEFAULT,
            ))
            .expect("add sheet"),
        ),
        (
            "shortcuts-cheat-sheet",
            Tree::new(shortcuts_cheat_sheet(&window, &cheat_entries)).expect("cheat sheet"),
        ),
        ("rule-editor", rule_editor_tree()),
    ]
}

#[test]
fn every_secondary_surface_declares_the_title_the_native_dialog_shows() {
    let localizer = Localizer::with_locale("en");
    for (name, tree) in secondary_surfaces() {
        let title = tree
            .root()
            .text
            .as_ref()
            .map(|text| text.resolve(&localizer))
            .unwrap_or_default();
        assert!(!title.is_empty(), "{name} declares a native dialog title");
    }
    let titles: std::collections::BTreeMap<&str, String> = secondary_surfaces()
        .into_iter()
        .map(|(name, tree)| {
            (
                name,
                tree.root()
                    .text
                    .as_ref()
                    .map(|text| text.resolve(&localizer))
                    .unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(
        titles["add-to-cycle"],
        localizer.text("ui-layouts-add-title"),
        "the Add-to-cycle sheet titles its native dialog"
    );
    assert_eq!(
        titles["reset-layouts"],
        localizer.text("ui-reset-layouts-confirm-title"),
        "the reset-layouts question titles its native dialog"
    );
}

#[test]
fn all_secondary_surfaces_map_to_content_dialog_and_conform() {
    let table = WinUiTranslation::default();
    let localizer = Localizer::with_locale("en");

    for (name, tree) in secondary_surfaces() {
        let root = tree.root();
        assert_eq!(
            <WinUiProfile as Profile>::role(root.kind),
            "Microsoft.UI.Xaml.Controls.ContentDialog",
            "{name} root must map to ContentDialog"
        );

        let frames = solve(
            &tree,
            &table,
            VIEWPORT,
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |_, _| Size {
                width: 0,
                height: 0,
            },
        );
        let mut realizer = Realizer::new(RecordingFactory::default());
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Frames(&frames),
            )
            .expect("secondary surface realizes cleanly");

        let inventory = WinUiInventory {
            records: &realizer.factory().records,
        };
        assert_tolerance_ratchet("tessera-ui-windows", &inventory);
        assert_peers_conform::<WinUiProfile>(&tree, &table, &inventory);

        let poisoned = tessera_ui_test_support::test_support::poisoned(&tree);
        let poisoned_frames = solve(
            &poisoned,
            &table,
            VIEWPORT,
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |_, _| Size {
                width: 0,
                height: 0,
            },
        );
        let mut named = Realizer::new(RecordingFactory::default());
        named
            .realize(
                &poisoned,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Frames(&poisoned_frames),
            )
            .expect("a poisoned secondary surface realizes cleanly");
        assert_names_follow_tree(
            "tessera-ui-windows",
            &poisoned,
            &WinUiInventory {
                records: &named.factory().records,
            },
        );

        let surface_behavior = behavior(root).expect("secondary surface declares dialog behavior");
        assert!(surface_behavior.modal, "{name} is modal");
        assert!(
            surface_behavior.attached_to_owner,
            "{name} is attached to owner"
        );
        assert!(!surface_behavior.resizable, "{name} is fixed-size");
        if let Some(escape_id) = &surface_behavior.escape {
            assert!(
                realizer.factory().records.contains_key(escape_id),
                "{name} escape target realized"
            );
        }
        if let Some(default_id) = default_button(root) {
            assert!(
                realizer.factory().records.contains_key(&default_id),
                "{name} default button realized"
            );
        }
    }
}

#[test]
fn secondary_surface_sizes_come_from_winui_translation() {
    let table = WinUiTranslation::default();
    let window = window_id();

    let reset = reset_layouts(&window);
    assert_eq!(
        dialog_size(&reset.layout, &table),
        Size {
            width: 520,
            height: 0,
        }
    );
    assert_eq!(
        behavior(&reset).expect("reset behavior").height,
        DialogHeight::Content
    );

    let gallery = add_to_cycle(&window, &[LayoutId::Grid], &DrawnValues::DEFAULT);
    assert_eq!(
        dialog_size(&gallery.layout, &table),
        Size {
            width: 640,
            height: 0,
        }
    );
    assert_eq!(
        behavior(&gallery).expect("gallery behavior").height,
        DialogHeight::Content
    );

    let editor = rule_editor_tree();
    assert_eq!(
        dialog_size(&editor.root().layout, &table),
        Size {
            width: 520,
            height: 648,
        }
    );
    assert_eq!(
        behavior(editor.root()).expect("editor behavior").height,
        DialogHeight::Least(Measure::FormDialogMinHeight)
    );
}

#[test]
fn dialog_peer_tracks_open_close_and_remove_lifecycle() {
    #[derive(Default)]
    struct CapturingFactory {
        inner: WinUiToolkitFactory,
        dialog_peer: Option<WinUiDialogPeer>,
    }

    macro_rules! forward_methods {
        ($($method:ident => $peer:ident),* $(,)?) => {
            $(fn $method(&mut self, node: &ResolvedNode) -> Self::$peer {
                self.inner.$method(node)
            })*
        };
    }

    impl ToolkitFactory for CapturingFactory {
        type Control = WinUiPeer;
        type Window = WinUiPeer;
        type List = WinUiPeer;
        type Card = WinUiPeer;
        type Board = WinUiPeer;
        type Dialog = WinUiDialogPeer;
        type Toast = WinUiPeer;
        type ShortcutRecorder = WinUiPeer;
        type Search = WinUiPeer;
        type Diagram = WinUiPeer;
        type Hud = WinUiPeer;
        type Tray = WinUiPeer;
        type Notifier = WinUiPeer;

        fn question(&mut self, node: &ResolvedNode) -> Self::Dialog {
            let peer = self.inner.question(node);
            self.dialog_peer = Some(peer.clone());
            peer
        }

        forward_methods! {
            window => Window,
            header => Control,
            footer => Control,
            sidebar => Control,
            nav_item => Control,
            search => Search,
            page => Control,
            group => Control,
            fold => Control,
            card => Card,
            list => List,
            list_row => Control,
            chip => Control,
            diagram => Diagram,
            preview => Diagram,
            switch => Control,
            choice => Control,
            radio => Control,
            entry => Control,
            number => Control,
            color => Control,
            button => Control,
            menu_button => Control,
            link => Control,
            note => Control,
            field_button => Control,
            feedback => Control,
            info => Control,
            banner => Control,
            table => Control,
            dialog => Dialog,
            sheet => Dialog,
            toast => Toast,
            secondary_surface => Dialog,
            hud => Hud,
            tray_menu => Tray,
            menu_item => Control,
            notification => Notifier,
            shortcut_recorder => ShortcutRecorder,
            area_board => Board,
            search_popup => Search,
            text_field => Control,
            separator => Control,
        }
    }

    let tree = Tree::new(reset_layouts(&window_id())).expect("reset question");
    let localizer = Localizer::with_locale("en");
    let mut realizer = Realizer::new(CapturingFactory::default());
    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &localizer,
            Placement::Containers,
        )
        .expect("realize reset question");

    let mut peer = realizer
        .factory()
        .dialog_peer
        .clone()
        .expect("question peer created");
    assert_eq!(peer.control(), "Microsoft.UI.Xaml.Controls.ContentDialog");
    assert!(!peer.is_open());
    DialogPeer::present(&mut peer);
    assert!(peer.is_open());
    DialogPeer::close(&mut peer);
    assert!(!peer.is_open());
    DialogPeer::present(&mut peer);
    peer.remove();
    assert!(!peer.is_open());
}

#[test]
fn dialogs_state_and_rule_editor_close_on_cancel_without_mutating() {
    let localizer = Localizer::with_locale("en");
    // Confirmation cancel leaves state untouched; confirm returns Submit(ResetLayouts).
    let mut dialogs = DialogsState::new();
    dialogs
        .open(DialogRequest::ResetLayouts)
        .expect("open reset confirmation");
    let cancel_id = {
        let tree = dialogs.tree().expect("reset tree open");
        behavior(tree.root())
            .and_then(|b| b.escape)
            .expect("cancel target")
    };
    assert!(matches!(
        dialogs.on_event(&cancel_id, Edit::Press),
        DialogResult::Closed
    ));
    assert!(dialogs.tree().is_none());

    dialogs
        .open(DialogRequest::ResetLayouts)
        .expect("reopen reset confirmation");
    let confirm_id = dialogs
        .tree()
        .expect("reset tree reopened")
        .root()
        .id
        .child("confirm");
    assert!(matches!(
        dialogs.on_event(&confirm_id, Edit::Press),
        DialogResult::Submit(PreferencesChange::ResetLayouts)
    ));
    assert!(dialogs.tree().is_none());

    // Rule-editor dialog opens via RulesPageState, realizes with WinUiToolkitFactory, and cancels cleanly.
    let model = PreferencesModel::new(&localizer);
    let model_copy = model.clone();
    let rules_state = RulesState::new(
        model,
        Rc::new(Localizer::with_locale("en")),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let mut page = RulesPageState::new(
        window_id(),
        rules_state,
        Box::new(move || model_copy.clone()),
    );
    let add_button = rules::new_id(&rules::page_id(&window_id().child("content")));
    let open_effects = page.on_event(&add_button, Edit::Press);
    assert!(
        open_effects
            .iter()
            .all(|effect| !matches!(effect, PageEffect::Submit(_))),
        "opening the editor submits no change"
    );

    let dialog_tree = page.dialog().expect("rule editor dialog opened");
    assert_eq!(dialog_tree.root().kind, NodeKind::Dialog);
    let mut realizer = Realizer::new(WinUiToolkitFactory);
    realizer
        .realize(
            dialog_tree,
            &DrawnValues::DEFAULT,
            &localizer,
            Placement::Containers,
        )
        .expect("rule editor realizes on WinUI factory");

    let cancel_editor = dialog_tree.root().id.child("footer").child("cancel");
    let cancel_effects = page.on_event(&cancel_editor, Edit::Press);
    assert!(
        cancel_effects
            .iter()
            .all(|effect| !matches!(effect, PageEffect::Submit(_))),
        "cancelling the editor submits no change"
    );
    assert!(page.dialog().is_none());
}

/// The default for the windows no rule names is realized under `others/card`: the card, the
/// radio group and its two options, each reaching WinUI with the state the model holds.
#[test]
fn the_rules_page_realizes_the_others_card_with_its_mode_options() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let model = PreferencesModel::new(&localizer);
    let is_blacklist = model.floating.is_blacklist;
    let model_copy = model.clone();
    let rules_state = RulesState::new(
        model,
        Rc::clone(&localizer),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let page = RulesPageState::new(
        window_id(),
        rules_state,
        Box::new(move || model_copy.clone()),
    );

    let mut realizer = Realizer::new(RecordingFactory::default());
    realizer
        .realize(
            page.tree(),
            &DrawnValues::DEFAULT,
            &localizer,
            Placement::Containers,
        )
        .expect("rules page realizes on the WinUI factory");

    let card = rules::page_id(&window_id().child("content"))
        .child("others")
        .child("card");
    let mode = card.child("mode");
    let records = &realizer.factory().records;
    for id in [&card, &mode] {
        assert!(records.contains_key(id), "{id:?} reaches WinUI");
    }
    let tile = records
        .get(&mode.keyed("option", "tile"))
        .expect("the tile option reaches WinUI");
    let float = records
        .get(&mode.keyed("option", "float"))
        .expect("the float option reaches WinUI");
    assert_eq!(tile.state, NodeState::Checked(is_blacklist));
    assert_eq!(float.state, NodeState::Checked(!is_blacklist));
}

#[test]
fn the_rules_page_realizes_every_part_of_a_rule_row() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    // An area rule that names a window title (the grip of its place and its moves) and a
    // floating rule written by hand (the tag of a pattern and the code it draws).
    model.workspace_assignment_rows = vec![tessera_ui::preferences::WorkspaceAssignmentRow {
        id: "org.mozilla.firefox".to_owned(),
        window_titles: vec!["Mozilla Firefox".to_owned()],
        workspace: 1,
        enabled: true,
    }];
    let mut bundle = tessera_settings::FloatingBundle::new("org.gnome.Terminal");
    bundle.window_titles = vec!["^Editor .*".to_owned()];
    model.floating.applications = vec![bundle];
    let model_copy = model.clone();
    let rules_state = RulesState::new(
        model,
        Rc::clone(&localizer),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let page = RulesPageState::new(
        window_id(),
        rules_state,
        Box::new(move || model_copy.clone()),
    );

    let mut realizer = Realizer::new(RecordingFactory::default());
    realizer
        .realize(
            page.tree(),
            &DrawnValues::DEFAULT,
            &localizer,
            Placement::Containers,
        )
        .expect("rules page realizes on the WinUI factory");

    let records = &realizer.factory().records;
    let list_of = |source: RuleSource| {
        rules::page_id(&window_id().child("content"))
            .child(match source {
                RuleSource::Assignment { .. } => "areas",
                RuleSource::Floating { .. } => "exceptions",
            })
            .child("list")
            .keyed("row", format!("{}#0", source.enabled_control_id()))
    };
    let area = list_of(RuleSource::Assignment { index: 0 });
    let exception = list_of(RuleSource::Floating { index: 0 });
    let words_of = |row: &NodeId| row.child("copy").child("words");
    let when_of = |row: &NodeId| words_of(row).child("when");

    // Every part of the area row: its place, its application, the words that say the rule and
    // the controls that act on it.
    for id in [
        area.child("copy").child("grip"),
        area.child("copy").child("grip").child("place"),
        area.child("copy").keyed("icon", "org.mozilla.firefox"),
        words_of(&area),
        when_of(&area),
        when_of(&area).child("app"),
        when_of(&area).child("condition"),
        words_of(&area).child("arrow"),
        words_of(&area).child("effect"),
        rules::control_id(&area, "move-earlier"),
        rules::control_id(&area, "move-later"),
        rules::control_id(&area, "enabled"),
        rules::control_id(&area, "edit"),
        rules::control_id(&area, "remove"),
    ] {
        assert!(records.contains_key(&id), "{id:?} reaches WinUI");
    }
    // The floating row of a pattern written by hand: the tag and the code beside its words.
    for id in [
        exception.child("copy").keyed("icon", "org.gnome.Terminal"),
        when_of(&exception).child("before"),
        when_of(&exception).child("pattern"),
        words_of(&exception).child("tag"),
        rules::control_id(&exception, "enabled"),
        rules::control_id(&exception, "edit"),
        rules::control_id(&exception, "remove"),
    ] {
        assert!(records.contains_key(&id), "{id:?} reaches WinUI");
    }
    // The parts one row kind alone carries: the place of an area rule, and the sentence of a
    // condition that is not written as a pattern.
    assert!(
        !records.contains_key(&exception.child("copy").child("grip")),
        "only an area row carries its place"
    );
    assert!(
        !records.contains_key(&when_of(&exception).child("condition")),
        "a pattern written by hand says its condition as code, not as one sentence"
    );
    assert!(
        !records.contains_key(&words_of(&area).child("tag")),
        "only a pattern written by hand gets the regex tag"
    );
}

#[test]
fn removing_a_rule_posts_an_undo_notice_and_undo_restores_it() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.workspace_assignment_rows = vec![tessera_ui::preferences::WorkspaceAssignmentRow {
        id: "org.mozilla.firefox".to_owned(),
        window_titles: vec!["Mozilla Firefox".to_owned()],
        workspace: 1,
        enabled: true,
    }];
    let model_copy = model.clone();
    let mut page = RulesPageState::new(
        window_id(),
        RulesState::new(
            model,
            Rc::clone(&localizer),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
        ),
        Box::new(move || model_copy.clone()),
    );

    let content = window_id().child("content");
    let area = rules::page_id(&content).child("areas").child("list").keyed(
        "row",
        format!(
            "{}#0",
            RuleSource::Assignment { index: 0 }.enabled_control_id()
        ),
    );
    let effects = page.on_event(&rules::control_id(&area, "remove"), Edit::Press);
    settle(&mut page, effects, &|_| Ok(()));

    // The removal posts its undo notice and names the row that took its place.
    let toast = rules::page_id(&content).keyed("toast", "removed");
    let tree = page.tree();
    let notice = tree.get(&toast).expect("removal posts its undo notice");
    assert!(
        notice
            .children
            .iter()
            .any(|child| child.id == toast.child("action")),
        "the notice carries its undo action"
    );
    assert!(page.focus_return().is_some(), "removal names a focus row");

    // Undo restores the rule in place, clears the notice, and names its pencil.
    let effects = page.on_event(&toast.child("action"), Edit::Press);
    settle(&mut page, effects, &|_| Ok(()));
    let tree = page.tree();
    assert!(tree.get(&area).is_some(), "undo restores the removed row");
    assert!(tree.get(&toast).is_none(), "undo clears its notice");
    assert!(
        page.focus_return().is_some(),
        "undo names the restored pencil"
    );
}

#[cfg(windows)]
#[path = "common/uia.rs"]
mod uia;
#[cfg(windows)]
#[allow(dead_code)]
#[path = "common/work_area.rs"]
mod work_area;

#[cfg(windows)]
#[test]
fn add_to_cycle_sheet_lives_in_window_closes_on_escape_and_reopens() {
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::{ActionBus, PreferencesHost};
    use tessera_ui_windows::{Win32RuntimeAdapter, platform};
    use windows::Win32::UI::Accessibility::UIA_ButtonControlTypeId;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, IsWindowEnabled, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
        VK_ESCAPE,
    };
    use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;

    let localizer = Localizer::with_locale("en");
    let add_label = localizer.text("ui-layouts-add-layout");
    let sheet_title = localizer.text("ui-layouts-add-title");
    let close_label = localizer.text("ui-button-close");

    let adapter = Win32RuntimeAdapter::new();
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Layouts));

    let timeout = std::time::Duration::from_secs(30);
    let window = uia::wait_until(timeout, uia::process_window).expect("Layouts window appears");
    uia::wait_until(timeout, || {
        uia::has_named_element(window, &add_label).then_some(())
    })
    .expect("Add to cycle button appears");

    assert!(uia::invoke_named(window, &add_label), "open Add to cycle");
    uia::wait_until(timeout, || {
        (uia::has_named_element(window, &sheet_title)
            && uia::has_named_element(window, &close_label))
        .then_some(())
    })
    .expect("Add to cycle sheet opens inside the window");

    // SAFETY: `window` is the live Preferences HWND.
    let owner_enabled = unsafe { IsWindowEnabled(window) }.as_bool();
    assert!(
        owner_enabled,
        "owner Preferences window stays enabled while the in-window sheet is open"
    );

    // SAFETY: brings `window` to foreground and sends Escape to dismiss the sheet.
    unsafe {
        let _ = SetForegroundWindow(window);
        let inputs = [
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_ESCAPE,
                        ..Default::default()
                    },
                },
            },
            INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: VK_ESCAPE,
                        dwFlags: KEYEVENTF_KEYUP,
                        ..Default::default()
                    },
                },
            },
        ];
        SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
    }

    uia::wait_until(timeout, || {
        (!uia::has_named_element(window, &sheet_title)).then_some(())
    })
    .expect("Escape closes the Add to cycle sheet");

    let focus_restored = uia::wait_until(timeout, || {
        uia::with_uia(window, |automation, _| {
            // SAFETY: UI Automation reads the live focus element of the open window.
            unsafe {
                let focused = automation.GetFocusedElement()?;
                Ok(focused.CurrentControlType()? == UIA_ButtonControlTypeId
                    && focused.CurrentName()? == add_label.as_str())
            }
        })
        .filter(|ok| *ok)
    });
    assert!(
        focus_restored.is_some(),
        "closing the sheet restores keyboard focus to Add to cycle"
    );

    assert!(uia::invoke_named(window, &add_label), "reopen Add to cycle");
    uia::wait_until(timeout, || {
        (uia::has_named_element(window, &sheet_title)
            && uia::has_named_element(window, &close_label))
        .then_some(())
    })
    .expect("reopening Add to cycle shows the declared sheet again");
}
