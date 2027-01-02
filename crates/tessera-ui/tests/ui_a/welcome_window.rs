// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::{PreferencesModel, Welcome, welcome};
use tessera_ui::toolkit::component::{Look, NodeKind, TreeNode};
/// The rows in the box under the heading of the shortcuts.
fn shortcut_rows(page: &TreeNode) -> &[TreeNode] {
    let [card] = page.children[2].children.as_slice() else {
        panic!("one box holds the shortcuts")
    };
    assert_eq!(card.kind, NodeKind::Card);
    &card.children
}

/// The texts under `node` that are drawn as a key cap, in reading order.
fn caps(node: &TreeNode, l: &Localizer) -> Vec<String> {
    let own = (node.look == Look::Keycap).then(|| node.text.as_ref().unwrap().resolve(l));
    own.into_iter()
        .chain(node.children.iter().flat_map(|child| caps(child, l)))
        .collect()
}

/// The one name a reader hears for `node`: its declared name or its text, and nothing for a
/// part the row only draws (a key cap or a label folded into the shortcut's own name).
fn spoken(node: &TreeNode, l: &Localizer) -> Option<String> {
    if node.decorative {
        return None;
    }
    node.accessible_name
        .as_ref()
        .or(node.text.as_ref())
        .map(|text| text.resolve(l))
}

#[test]
fn welcome_window_draws_each_key_as_a_key_cap() {
    let l = Localizer::with_locale("en");
    let mut model = pending("en");
    let keys = &mut model.shortcuts.command_accelerators;
    keys.insert("focus-cw".into(), "<Alt><Shift>k".into());
    keys.insert("show-shortcuts".into(), "<Alt><Shift>s".into());
    let tree = welcome::tree(&model).unwrap();
    assert_eq!(caps(&shortcut_rows(&tree)[1], &l), ["Alt", "Shift", "K"]);
    // The line stands in the part that never scrolls, over the login choice.
    let (_, answers, _) = welcome::split(tree.clone()).unwrap();
    let all = &answers.children[0];
    assert_eq!(all.id, welcome::answers().child("all"));
    assert_eq!(answers.children[1].id, welcome::login());
    assert_eq!(caps(all, &l), ["Alt", "Shift", "S"]);
}

#[test]
fn welcome_window_speaks_one_name_per_shortcut_and_keeps_the_key_caps_quiet() {
    let l = Localizer::with_locale("en");
    let mut model = pending("en");
    let keys = &mut model.shortcuts.command_accelerators;
    keys.insert("cycle-layout".into(), "<Alt><Shift>space".into());
    keys.insert("focus-cw".into(), "<Alt><Shift>k".into());
    keys.insert("swap-main".into(), "<Alt><Shift>Return".into());
    keys.insert("toggle-float".into(), "<Alt><Shift>t".into());
    keys.insert("toggle-tiling".into(), "<Ctrl><Alt><Shift>t".into());
    let tree = welcome::tree(&model).unwrap();
    for row in shortcut_rows(&tree) {
        let names: Vec<String> = row
            .nodes()
            .filter_map(|node| spoken(node, &l))
            .filter(|name| !name.is_empty())
            .collect();
        assert_eq!(
            names.len(),
            1,
            "the shortcut speaks one name that carries its command and its key, got {names:?}"
        );
        for cap in caps(row, &l) {
            assert!(
                !names.contains(&cap),
                "a key cap is read on its own instead of inside the shortcut's name: {cap}"
            );
        }
    }
}

#[test]
fn welcome_window_without_shortcuts_shows_no_empty_box() {
    let mut model = pending("en");
    model.shortcuts.command_accelerators.clear();
    let tree = welcome::tree(&model).unwrap();
    assert!(
        tree.children
            .iter()
            .all(|node| node.id != welcome::id().child("keys"))
    );
}

#[test]
fn welcome_window_has_five_named_commands_in_every_language() {
    for locale in shipped_locales() {
        let mut model = PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &Localizer::with_locale(locale),
        );
        assert!(welcome::tree(&model).is_none());
        model.welcome = Some(Welcome {
            start_at_login: Some(true),
            needs_permission: false,
            can_arrange: true,
        });
        let tree = welcome::tree(&model).unwrap();
        let rows = shortcut_rows(&tree);
        assert_eq!(rows.len(), 5);
        for row in rows {
            // The shortcut speaks one name that carries the command and its key; the label and
            // the key caps are the parts it draws, so the name rides the row's keys group.
            assert!(
                row.nodes().any(|node| node.accessible_name.is_some()),
                "each shortcut names its command and its key"
            );
        }
        let footer = &tree.children.last().unwrap().children.last().unwrap();
        assert_eq!(footer.children.len(), 2);
        assert!(footer.children[1].enabled);
        model.welcome.as_mut().unwrap().can_arrange = false;
        let tree = welcome::tree(&model).unwrap();
        assert!(
            !tree
                .children
                .last()
                .unwrap()
                .children
                .last()
                .unwrap()
                .children[1]
                .enabled
        );
    }
}

#[test]
fn welcome_window_keeps_its_answers_outside_the_content_and_one_margin_around_both() {
    use tessera_ui::toolkit::{layout::Align, names::Spacing};
    let (content, answers, margin) =
        welcome::split(welcome::tree(&pending("en")).unwrap()).unwrap();
    assert_eq!((margin, content.layout.pad), (Some(Spacing::Page), None));
    assert_eq!(answers.layout.gap, Some(Spacing::Related));
    assert_eq!(answers.layout.gap, content.layout.gap);
    assert_eq!(answers.children.len(), 3);
    let [_, login, footer] = answers.children.as_slice() else {
        panic!("the login choice stands over the two buttons");
    };
    assert_eq!(login.id, welcome::login());
    assert_eq!(footer.children[1].id, welcome::main_button());
    assert!(footer.children[1].prominent && !footer.children[0].prominent);
    assert_eq!(footer.layout.buttons, Some(Align::End));
    assert!(content.children.iter().all(|node| node.id != answers.id));
}

#[test]
fn welcome_window_tray_explains_the_hold_in_every_locale() {
    use tessera_ui::tray::TrayMenuModel;
    let mut model = TrayMenuModel::new(false, tessera_core::layout::LayoutId::Floating, vec![]);
    model.waiting_for_answer = true;
    for locale in shipped_locales() {
        let l = Localizer::with_locale(locale);
        assert_eq!(
            model.tooltip(&l),
            l.text(tessera_i18n::ids::UI_WELCOME_TOOLTIP)
        );
    }
}

#[test]
fn welcome_window_events_and_unavailable_login() {
    use tessera_ui::preferences::{PreferencesChange as C, WelcomePress, edit::Edit};
    let mut model = PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &Localizer::with_locale("en"),
    );
    let mut state = Welcome {
        start_at_login: None,
        needs_permission: false,
        can_arrange: false,
    };
    model.welcome = Some(state);
    let install = welcome::Install::default();
    let tree = install.tree(&model).unwrap();
    let login = &tree.children.last().unwrap().children[1];
    assert_eq!(login.id, welcome::login());
    assert!(!login.enabled && login.disabled_reason.is_some());
    assert!(welcome::event(state, &login.id, Edit::Toggle(true)).is_none());
    let main = welcome::main_button();
    assert!(welcome::event(state, &main, Edit::Press).is_none());
    state.needs_permission = true;
    assert_eq!(
        welcome::event(state, &main, Edit::Press),
        Some(welcome::Action::AskPermission)
    );
    state.needs_permission = false;
    state.can_arrange = true;
    assert_eq!(
        welcome::event(state, &main, Edit::Press),
        Some(welcome::Action::Change(C::PressWelcome(
            WelcomePress::Arrange
        )))
    );
}

#[test]
fn welcome_window_header_waits_without_disabling_a_ready_switch() {
    use tessera_ui::preferences::pages::shell::{ShellOptions, shell_with};
    let tree = shell_with(
        |_| true,
        tessera_ui::SectionId::Application,
        Some(false),
        &ShellOptions {
            waiting_for_answer: true,
            ..Default::default()
        },
    );
    let header = tree.nodes().find(|n| n.kind == NodeKind::Header).unwrap();
    let l = Localizer::with_locale("en");
    assert!(header.children.iter().any(|n| {
        n.text
            .as_ref()
            .is_some_and(|t| t.resolve(&l) == l.text(tessera_i18n::ids::UI_WELCOME_WAIT))
    }));
    assert!(
        header
            .children
            .iter()
            .any(|n| n.kind == NodeKind::Switch && n.enabled)
    );
}

fn pending(locale: &str) -> PreferencesModel {
    let mut model = PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &Localizer::with_locale(locale),
    );
    model.welcome = Some(Welcome {
        start_at_login: Some(false),
        needs_permission: false,
        can_arrange: false,
    });
    model
}

#[test]
fn welcome_window_consent_cancel_retry_and_next_login() {
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};
    use tessera_i18n::ids::{UI_INTEGRATION_RETRY, UI_WELCOME_RELOGIN};
    use tessera_ui::{IntegrationError, IntegrationFault, IntegrationHandle, IntegrationState};
    use tessera_ui_test_support::test_support::FakeIntegration;

    let mut model = pending("en");
    model.debug.backend = Some(Default::default());
    let provider = FakeIntegration::new(IntegrationState::Absent);
    model.debug.integration = Some(IntegrationHandle::new(provider.clone()));
    let mut install = welcome::Install::default();
    let prompt = install.ask(&model).unwrap();
    assert!(
        prompt
            .root()
            .id
            .to_string()
            .starts_with(&welcome::id().to_string())
    );
    assert!(!install.answer(&model, false));
    assert_eq!(provider.applied.load(Ordering::SeqCst), 0);
    *provider.fail.lock().unwrap() = Some(IntegrationError {
        fault: IntegrationFault::Files,
        detail: "denied".into(),
    });
    for retry in [false, true] {
        assert!(install.ask(&model).is_some());
        assert!(install.answer(&model, true));
        let busy = install.tree(&model).unwrap();
        assert!(
            !busy
                .children
                .last()
                .unwrap()
                .children
                .last()
                .unwrap()
                .children[1]
                .enabled
        );
        let start = Instant::now();
        while !install.poll() {
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::yield_now();
        }
        let tree = install.tree(&model).unwrap();
        let main = &tree
            .children
            .last()
            .unwrap()
            .children
            .last()
            .unwrap()
            .children[1];
        assert_eq!(main.enabled, !retry);
        let l = Localizer::with_locale("en");
        if retry {
            assert_eq!(
                main.disabled_reason.as_ref().unwrap().resolve(&l),
                format!(
                    "{}\n{}",
                    l.text(tessera_i18n::ids::UI_WELCOME_INSTALLED),
                    l.text(UI_WELCOME_RELOGIN)
                )
            );
            assert!(install.ask(&model).is_none());
        } else {
            assert_eq!(
                main.text.as_ref().unwrap().resolve(&l),
                l.text(UI_INTEGRATION_RETRY)
            );
            *provider.fail.lock().unwrap() = None;
        }
        assert_eq!(model.welcome.unwrap().start_at_login, Some(false));
    }
}

/// A Tessera that starts again before the next login still says what is missing.
#[test]
fn welcome_window_asks_for_the_login_an_earlier_install_waits_for() {
    use tessera_i18n::ids::{UI_WELCOME_INSTALLED, UI_WELCOME_RELOGIN};
    use tessera_ui::{IntegrationHandle, IntegrationState};
    use tessera_ui_test_support::test_support::FakeIntegration;

    let mut model = pending("en");
    model.debug.backend = Some(Default::default());
    let provider = FakeIntegration::new(IntegrationState::NextLogin);
    model.debug.integration = Some(IntegrationHandle::new(provider));
    let mut install = welcome::Install::default();
    let tree = install.tree(&model).unwrap();
    let footer = tree.children.last().unwrap().children.last().unwrap();
    let main = &footer.children[1];
    let l = Localizer::with_locale("en");
    assert!(!main.enabled);
    assert_eq!(
        main.disabled_reason.as_ref().unwrap().resolve(&l),
        format!(
            "{}\n{}",
            l.text(UI_WELCOME_INSTALLED),
            l.text(UI_WELCOME_RELOGIN)
        )
    );
    assert!(install.ask(&model).is_none());
}

fn row_id(command: &'static str) -> tessera_ui::toolkit::id::NodeId {
    welcome::id().child("keys").child("card").child(command)
}

#[test]
fn welcome_window_keys_follow_platform_rebinding_and_removal() {
    use tessera_core::actions::ids as cmd;
    use tessera_ui::preferences::{
        ModifierNames, PreferencesChange as C, WelcomePress, edit::Edit,
    };
    use tessera_ui::toolkit::component::{NodeState, Tree};
    for locale in shipped_locales() {
        let l = Localizer::with_locale(locale);
        let mut model = pending(locale);
        for names in [
            ModifierNames::Win,
            ModifierNames::Super,
            ModifierNames::Glyphs,
        ] {
            model.general.terms.modifier_names = names;
            let commands = [
                cmd::CYCLE_LAYOUT,
                cmd::FOCUS_CW,
                cmd::SWAP_MAIN,
                cmd::TOGGLE_FLOAT,
                cmd::TOGGLE_TILING,
            ];
            for (i, cmd) in commands.iter().enumerate() {
                model
                    .shortcuts
                    .command_accelerators
                    .insert((*cmd).into(), format!("<Super>F{}", i + 1));
            }
            model
                .shortcuts
                .command_accelerators
                .remove(cmd::SHOW_SHORTCUTS);
            let root = welcome::tree(&model).unwrap();
            for (child, key) in root
                .children
                .iter()
                .zip(["head", "picture", "keys", "answers"])
            {
                assert_eq!(child.id, welcome::id().child(key));
            }
            assert_eq!(root.children.len(), 4);
            let rows = shortcut_rows(&root);
            for (i, cmd) in commands.iter().enumerate() {
                assert_eq!(rows[i].id, row_id(cmd));
                let key = format!("F{}", i + 1);
                assert_eq!(caps(&rows[i], &l).last(), Some(&key));
                let spoken = rows[i]
                    .nodes()
                    .find_map(|node| node.accessible_name.as_ref().map(|name| name.resolve(&l)))
                    .expect("the shortcut names its command and its key");
                assert!(spoken.contains(&key), "{spoken}");
            }
            let login = &root.children[3].children[root.children[3].children.len() - 2];
            assert_eq!(login.state, NodeState::Checked(false));
            assert_eq!(
                welcome::event(model.welcome.unwrap(), &login.id, Edit::Toggle(true)),
                Some(welcome::Action::Change(C::SetWelcomeStartAtLogin(true)))
            );
            assert_eq!(
                welcome::event(
                    model.welcome.unwrap(),
                    &root.children[3].children.last().unwrap().children[0].id,
                    Edit::Press
                ),
                Some(welcome::Action::Change(C::PressWelcome(
                    WelcomePress::NotNow
                )))
            );
            for node in Tree::new(root).unwrap().nodes() {
                if let Some(text) = &node.text {
                    assert!(!text.resolve(&l).is_empty());
                }
            }
            model
                .shortcuts
                .command_accelerators
                .remove(cmd::CYCLE_LAYOUT);
            let unbound = welcome::tree(&model).unwrap();
            let rows = shortcut_rows(&unbound);
            assert_eq!(rows.len(), 4);
            assert_eq!(rows[0].id, row_id(cmd::FOCUS_CW));
            let spoken = rows[0]
                .nodes()
                .find_map(|node| node.accessible_name.as_ref().map(|name| name.resolve(&l)))
                .expect("the shortcut names its command and its key");
            assert!(!spoken.contains("F1") && !spoken.is_empty());
            let waiting = &unbound.children.last().unwrap().children[1].children[1];
            assert!(!waiting.enabled && waiting.disabled_reason.is_some());
        }
    }
}

#[test]
fn welcome_uses_a_count_free_heading_for_fewer_shortcuts() {
    let mut model = pending("en");
    model
        .shortcuts
        .command_accelerators
        .remove(tessera_core::actions::ids::CYCLE_LAYOUT);
    let tree = welcome::tree(&model).unwrap();
    let group = &tree.children[2];
    assert_eq!(shortcut_rows(&tree).len(), 4);
    let l = Localizer::with_locale("en");
    assert_eq!(
        group.text.as_ref().unwrap().resolve(&l),
        l.text(tessera_i18n::ids::UI_SECTION_SHORTCUTS)
    );
}

/// The node `id` under `page`.
fn part<'a>(page: &'a TreeNode, id: &tessera_ui::toolkit::id::NodeId) -> Option<&'a TreeNode> {
    (page.id == *id)
        .then_some(page)
        .or_else(|| page.children.iter().find_map(|child| part(child, id)))
}

#[test]
fn welcome_window_heads_with_the_icon_the_title_and_the_sentence() {
    use tessera_ui::toolkit::component::{HeadingLevel, Symbol};
    let page = welcome::tree(&pending("en")).unwrap();
    let l = Localizer::with_locale("en");
    let head = &page.children[0];
    assert_eq!(head.children[0].symbol, Some(Symbol::OwnApplication));
    let texts = &head.children[1].children;
    assert_eq!(texts[0].heading, Some(HeadingLevel::One));
    let said: Vec<_> = texts
        .iter()
        .map(|node| node.text.as_ref().unwrap().resolve(&l))
        .collect();
    assert_eq!(
        said,
        [
            "Welcome to Tessera",
            "Tessera arranges your open windows so that none covers another."
        ]
    );
}

#[test]
fn welcome_window_names_the_same_applications_before_and_after() {
    let mut model = pending("en");
    let l = Localizer::with_locale("en");
    for layout in tessera_core::layout::LayoutId::ALL.iter().copied() {
        model.selected_layout = layout;
        let page = welcome::tree(&model).unwrap();
        let picture = part(&page, &welcome::id().child("picture")).unwrap();
        let [before, _, after] = picture.children.as_slice() else {
            panic!("two pictures and the arrow between them");
        };
        let names = |figure: &TreeNode| {
            let drawn = figure.children[0].miniature.clone().unwrap();
            let mut names: Vec<_> = drawn
                .tiled
                .into_iter()
                .chain(drawn.floating)
                .map(|piece| piece.letter)
                .collect();
            names.sort();
            (names, drawn.hidden)
        };
        assert_eq!(
            names(before).0,
            ["Editor", "Firefox", "Terminal"],
            "{layout:?}"
        );
        let (shown, hidden) = names(after);
        assert_eq!(shown.len() + hidden, 3, "{layout:?}");
        assert!(shown.iter().all(|name| !name.is_empty()), "{layout:?}");
        let caption = |figure: &TreeNode| figure.children[1].text.as_ref().unwrap().resolve(&l);
        assert_eq!(caption(before), "Before");
        assert_eq!(
            caption(after),
            format!(
                "After: {}",
                l.text(tessera_ui::preferences::layout_message(layout).as_str())
            )
        );
        for figure in [before, after] {
            assert_eq!(figure.children[0].preview.as_ref().unwrap().cap_width, None);
        }
    }
}

#[test]
fn welcome_window_says_what_is_missing_on_a_notice_card() {
    use tessera_ui::toolkit::component::{Level, Symbol};
    let mut model = pending("en");
    model.welcome.as_mut().unwrap().needs_permission = true;
    let page = welcome::tree(&model).unwrap();
    let card = part(&page, &welcome::id().child("missing")).unwrap();
    assert_eq!(
        (card.look, card.symbol),
        (Look::StatusBanner, Some(Symbol::Level(Level::Warning)))
    );
    let l = Localizer::with_locale("en");
    assert_eq!(
        card.accessible_name.as_ref().unwrap().resolve(&l),
        "The Accessibility permission is missing\nWithout it, Tessera cannot move windows."
    );
}

#[test]
fn welcome_window_says_where_to_turn_tessera_on_until_the_grant_arrives() {
    use tessera_ui::preferences::pages::permission::PermissionPane;
    let l = Localizer::with_locale("en");
    let mut model = pending("en");
    model.welcome.as_mut().unwrap().needs_permission = true;
    for (pane, name) in [
        (PermissionPane::Accessibility, "Accessibility"),
        (
            PermissionPane::AppProtectionOverride,
            "System & App Protection Override",
        ),
    ] {
        model.permission_pane = pane;
        let page = welcome::permission_tree(&model, true).unwrap();
        let card = part(&page, &welcome::id().child("missing")).unwrap();
        assert_eq!(
            card.accessible_name.as_ref().unwrap().resolve(&l),
            format!(
                "The Accessibility permission is missing\nIn System Settings, turn on Tessera \
                 under Privacy & Security → {name}."
            )
        );
    }
    let state = model.welcome.as_mut().unwrap();
    (state.needs_permission, state.can_arrange) = (false, true);
    let page = welcome::permission_tree(&model, true).unwrap();
    assert!(part(&page, &welcome::id().child("missing")).is_none());
    let main = part(&page, &welcome::main_button()).unwrap();
    assert!(main.enabled);
    assert_eq!(
        main.text.as_ref().unwrap().resolve(&l),
        "Arrange my windows"
    );
}

#[test]
fn welcome_window_named_pages_remain_explicit() {
    use tessera_ui::preferences::navigation::SectionId;
    assert_eq!(
        welcome::destination(None, true),
        welcome::Destination::Welcome
    );
    assert_eq!(
        welcome::destination(Some(SectionId::Application), true),
        welcome::Destination::Preferences(Some(SectionId::Application))
    );
    assert_eq!(
        welcome::destination(None, false),
        welcome::Destination::Preferences(None),
        "an open window keeps its page"
    );
}

#[test]
fn welcome_action_columns_follow_the_breakpoint() {
    assert!(welcome::stack_actions(459));
    assert!(welcome::stack_actions(460));
    assert!(!welcome::stack_actions(461));
}

#[test]
fn welcome_window_leaves_page_margins_free_on_a_small_screen() {
    assert_eq!((welcome::FREE_WIDTH, welcome::FREE_HEIGHT), (44, 88));
}
