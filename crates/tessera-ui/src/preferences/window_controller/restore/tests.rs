// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn compact_session_footer_preserves_section_spacing() {
    let model = Model::new(&tessera_i18n::Localizer::with_locale("en"));
    let mut page = TreeNode::new(
        NodeId::root(crate::toolkit::id::Surface::Preferences),
        NodeKind::Group,
    );
    page.layout.gap = None;
    foot(&mut page, SectionId::Session, &[], &model);
    assert_eq!(page.children.len(), 2);
    for child in page.children {
        assert_eq!(
            child.layout.lead.or(page.layout.gap),
            Some(crate::toolkit::names::Spacing::Section)
        );
    }
}

#[test]
fn the_foot_names_the_undo_key_in_the_language_of_the_window() {
    for (locale, names, key) in [
        ("en", p::ModifierNames::Super, "Ctrl+Z"),
        ("de", p::ModifierNames::Super, "Strg+Z"),
        ("de", p::ModifierNames::Glyphs, "⌘Z"),
    ] {
        let localizer = tessera_i18n::Localizer::with_locale(locale);
        let mut model = Model::new(&localizer);
        model.general.terms.modifier_names = names;
        model.general.accent_follow = !model.general.accent_follow;
        let mut page = TreeNode::new(
            NodeId::root(crate::toolkit::id::Surface::Preferences),
            NodeKind::Page,
        );
        foot(&mut page, SectionId::Application, &[], &model);
        let help = page.children[0]
            .text
            .as_ref()
            .expect("the help")
            .resolve(&localizer);
        assert!(help.contains(key), "{help:?} does not name {key}");
    }
}

fn keys(modifier: &str, key: &str) -> CommandBinding {
    CommandBinding::Key(tessera_settings::shortcuts::KeyBinding {
        modifier: modifier.into(),
        key: key.into(),
    })
}

/// The lines of the question for a page whose table differs from the default by `change`.
fn shortcut_lines(names: ModifierNames, change: impl FnOnce(&mut Bindings)) -> Vec<String> {
    let l = Localizer::with_locale("en");
    let mut m = Model::from_config(tessera_settings::Settings::default(), &l);
    m.general.terms.modifier_names = names;
    change(m.bindings.as_mut().expect("the table is readable"));
    lines(&changes(SectionId::Shortcuts, &[], &m), &l, &m)
        .iter()
        .map(|line| line.resolve(&l))
        .collect()
}

#[rstest::rstest]
#[case::one_command(
    ModifierNames::Super,
    "cycle-layout",
    Some(("mod2", "space")),
    "Cycle layout forward: Ctrl+Alt+Shift+Space → Alt+Shift+Space."
)]
#[case::one_command_in_glyphs(
    ModifierNames::Glyphs,
    "cycle-layout",
    Some(("mod2", "space")),
    "Cycle layout forward: ⌃⌥⇧Space → ⌥⇧Space."
)]
#[case::a_shortcut_that_is_not_set(
    ModifierNames::Super,
    "cycle-layout",
    None,
    "Cycle layout forward: No shortcut → Alt+Shift+Space."
)]
fn a_changed_shortcut_has_the_keys_of_the_page(
    #[case] names: ModifierNames,
    #[case] command: &str,
    #[case] set: Option<(&str, &str)>,
    #[case] line: &str,
) {
    let lines = shortcut_lines(names, |table| {
        let to = set.map_or(CommandBinding::Disabled, |(base, key)| keys(base, key));
        table.commands.insert(command.into(), to);
    });
    assert_eq!(lines, [line]);
}

/// Every command of the base combination gets other keys, but only one setting changed.
#[test]
fn a_changed_base_combination_is_one_line_with_its_name() {
    let first = shortcut_lines(ModifierNames::Win, |table| {
        table.mod1 = vec!["super".into()]
    });
    assert_eq!(first, ["Base combination 1: Win → Alt+Shift."]);
    let third = shortcut_lines(ModifierNames::Win, |table| {
        table.mod3 = Some(vec!["shift".into(), "control".into()]);
    });
    assert_eq!(third, ["Base combination 3: Ctrl+Shift → No shortcut."]);
}

/// Two spellings of the same keys differ in the file, so the restore changes them and says so.
#[test]
fn a_changed_spelling_of_the_same_keys_keeps_its_line() {
    let lines = shortcut_lines(ModifierNames::Super, |table| {
        table.mod1 = vec!["alt".into(), "shift".into()];
    });
    assert_eq!(lines, ["Base combination 1: Alt+Shift → Alt+Shift."]);
}

/// Restores the page with every shortcut changed, and takes it back.
#[test]
fn a_restored_shortcuts_page_names_every_change_and_comes_back() {
    use crate::preferences::pages::dialogs::confirm_button_id;
    let l = Rc::new(Localizer::with_locale("en"));
    let mut m = Model::from_config(tessera_settings::Settings::default(), &l);
    let standard = m.bindings.clone().expect("the table is readable");
    let mut own = standard.clone();
    own.mod4 = Some(vec!["command".into()]);
    for command in own.commands.values_mut() {
        *command = keys("mod4", "f5");
    }
    m.bindings = Some(own.clone());
    let model = Rc::new(std::cell::RefCell::new(m));
    let read = Rc::clone(&model);
    let mut window = super::super::tests::with_pages::controller_with_snapshot(
        Rc::clone(&l),
        Rc::new(move || read.borrow().clone()),
    );
    let mut host = Vec::new();
    window.handle(WindowInput::Open { page: None }, &mut host);
    window.handle(WindowInput::SectionPicked(SectionId::Shortcuts), &mut host);
    let page = window.finished_page().expect("the page is open");
    let button = page
        .nodes()
        .find(|node| node.id.to_string().ends_with("/restore-page"))
        .expect("the button of the page")
        .id
        .clone();
    window.handle(WindowInput::Edit(button, Edit::Press), &mut host);

    let question = window.question().expect("the question is open").root();
    let text = question.children[0]
        .text
        .as_ref()
        .expect("the lines")
        .resolve(&l);
    let said: Vec<_> = text.lines().collect();
    assert_eq!(
        said.len(),
        own.commands.len() + 3,
        "a head, a line for each change, a foot"
    );
    for command in own.commands.keys() {
        let start = format!("{}: Super+F5 → ", p::command_label(command, &l));
        assert!(said.iter().any(|line| line.starts_with(&start)), "{start}");
    }
    assert!(said.contains(&"Base combination 4: Super → No shortcut."));
    assert!(
        !text.contains("mod4"),
        "a name of the settings file: {text}"
    );

    let confirm = confirm_button_id(&question.id);
    window.handle(WindowInput::Edit(confirm, Edit::Press), &mut host);
    let restore = C::SetBindings(Box::new(standard.clone()));
    assert!(host.contains(&WindowCommand::Submit(restore.clone())));
    model.borrow_mut().bindings = Some(standard);
    window.handle(WindowInput::ChangeAnswered(restore, Ok(())), &mut host);
    window.handle(WindowInput::Undo, &mut host);
    let back = C::SetBindings(Box::new(own));
    assert!(host.contains(&WindowCommand::Submit(back)));
}
