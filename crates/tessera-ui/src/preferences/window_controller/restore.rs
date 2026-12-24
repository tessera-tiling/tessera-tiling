// SPDX-License-Identifier: GPL-3.0-or-later
//! Use the same read as undo, with the default and live models in reverse.
use super::values::{Delta, Setting};
use super::*;
use crate::preferences::shortcuts::{
    accelerator_of, canonical_modifiers, combination_label, joined, keycap_titles_on,
};
use crate::preferences::{
    self as p, ModifierNames, PreferencesChange as C, PreferencesModel as Model, edit,
};
use crate::toolkit::component::{NodeKind, TextArg};
use crate::view_model::PreferencesDraft;
use tessera_i18n::ids::*;
use tessera_settings::shortcuts::{Bindings, CommandBinding};

fn controls(section: SectionId, m: &Model) -> Vec<Setting> {
    use ControlId as K;
    use SectionId as S;
    if matches!(section, S::Contributed(_)) {
        return vec![];
    }
    if section == S::Shortcuts {
        return vec![Setting::Keys(None)];
    }
    let mut draft = PreferencesDraft::for_locale(m.locale);
    draft.model.preferences = m.clone();
    let mut keys = Vec::new();
    for row in draft.section_controls(section) {
        if let Some(k) = K::parse(&row.id)
            && k != K::Autostart
            && k != K::Tiling
        {
            let key = Setting::Control(match k {
                K::PaddingTop | K::PaddingRight | K::PaddingBottom | K::PaddingLeft => {
                    K::TilingPadding
                }
                K::RuleSmallWindows => K::RuleSmallThreshold,
                other => other,
            });
            if !keys.contains(&key) && key.value_of(m).is_some() {
                keys.push(key);
            }
        }
    }
    if section == S::Layouts {
        keys.push(Setting::Cycle);
        for id in [K::MainPaneRatio, K::MainPaneCount, K::TilingLayout] {
            let key = Setting::Control(id);
            if !keys.contains(&key) && m.general.control_offered(id.id()) {
                keys.push(key);
            }
        }
    }
    if matches!(section, S::Session | S::Layouts) {
        for row in &m.workspace_layout_rows {
            keys.push(Setting::Area(row.workspace, None));
        }
        // The shared arrangement shows none of these, and to save one would end it.
        if m.arrangement == p::ArrangementChoice::IndependentPerOutput {
            for (w, o, _) in &m.workspace_output_layouts {
                keys.push(Setting::Area(*w, Some(o.clone())));
            }
        }
    }
    if section == S::Rules && !keys.contains(&Setting::Control(K::RuleSmallThreshold)) {
        keys.push(Setting::Control(K::RuleSmallThreshold));
    }
    keys
}
fn defaults(m: &Model) -> Model {
    let mut d = Model::from_config(tessera_settings::Settings::default(), &m.localizer());
    d.general.terms = m.general.terms;
    d.general.ui_styles.clone_from(&m.general.ui_styles);
    d.general.unavailable.clone_from(&m.general.unavailable);
    d.general.decorations_support = m.general.decorations_support.clone();
    d.general.mcp_tools.clone_from(&m.general.mcp_tools);
    d.outputs.clone_from(&m.outputs);
    d.floating.applications.clone_from(&m.floating.applications);
    d.workspace_layout_rows.clone_from(&m.workspace_layout_rows);
    for r in &mut d.workspace_layout_rows {
        r.layout = d.selected_layout;
    }
    d
}
fn difference(keys: Vec<Setting>, m: &Model) -> Vec<Delta> {
    let d = defaults(m);
    keys.into_iter()
        .filter_map(|key| {
            let before = key.value_of(&d)?;
            let after = key.value_of(m)?;
            (before != after).then_some(Delta { key, before, after })
        })
        .collect()
}
pub(super) fn changes(section: SectionId, m: &Model) -> Vec<Delta> {
    difference(controls(section, m), m)
}

pub(crate) fn foot(page: &mut TreeNode, section: SectionId, m: &Model) {
    let keys = controls(section, m);
    if keys.is_empty() {
        return;
    }
    let diff = difference(keys, m);
    let count = diff
        .iter()
        .map(|d| match (&d.before, &d.after) {
            (C::SetBindings(a), C::SetBindings(b)) => names(a, b).len(),
            _ => 1,
        })
        .sum::<usize>();
    let key = if m.general.terms.modifier_names == p::ModifierNames::Glyphs {
        "⌘Z".to_owned()
    } else {
        combination_label("<Control>z", &m.localizer()).expect("the undo key has a name")
    };
    let help = if section == SectionId::Shortcuts && m.bindings.is_none() {
        TextRef::new(UI_RESTORE_UNREADABLE)
    } else if count == 0 {
        TextRef::new(UI_RESTORE_STANDARD)
    } else {
        TextRef::new(UI_RESTORE_COUNT)
            .arg("count", TextArg::Count(count as i64))
            .arg("key", TextArg::Shortcut(key))
    };
    let help = if section == SectionId::Rules {
        TextRef::lines([TextRef::new(UI_RESTORE_RULES), help])
    } else {
        help
    };
    let id = page.id.child("restore-help");
    // Areas arranges the board and its rows without a page-wide gap.
    let footer = |mut node: TreeNode| {
        if section == SectionId::Session {
            node.layout.lead = Some(crate::toolkit::names::Spacing::Section);
        }
        node
    };
    page.children.push(footer(
        TreeNode::new(id.clone(), NodeKind::Note).with_text(help),
    ));
    page.children.push(footer(
        TreeNode::new(page.id.child("restore-page"), NodeKind::Button)
            .with_text(TextRef::new(UI_RESTORE_PAGE))
            .with_described_by([id])
            .with_enabled(count > 0),
    ));
}

/// The number of the base combination that the settings file calls `mod1` to `mod4`.
fn base_number(name: &str) -> Option<u8> {
    let number = name.strip_prefix("mod")?.parse().ok()?;
    (1..=p::BASE_GROUP_COUNT)
        .contains(&number)
        .then_some(number)
}
fn base(table: &Bindings, number: u8) -> Option<&[String]> {
    match number {
        1 => Some(&table.mod1),
        2 => Some(&table.mod2),
        3 => table.mod3.as_deref(),
        _ => table.mod4.as_deref(),
    }
}
/// The keys of `name` as the settings file holds them, which is what a restore changes.
fn stored(table: &Bindings, name: &str) -> Option<String> {
    if let Some(number) = base_number(name) {
        return base(table, number).map(|keys| keys.join(" + "));
    }
    match table.commands.get(name) {
        Some(CommandBinding::Key(b)) => Some(format!("{} + {}", b.modifier, b.key)),
        _ => None,
    }
}
/// The keys of `name` as the page Shortcuts shows them.
fn binding(table: &Bindings, name: &str, l: &Localizer, names: ModifierNames) -> String {
    let caps = match base_number(name) {
        Some(number) => {
            let held = canonical_modifiers(base(table, number).unwrap_or_default());
            tessera_i18n::BASE_KEYS
                .iter()
                .filter(|(key, _)| held.iter().any(|held| held == key))
                .map(|(key, _)| p::modifier_label(key, names, l))
                .collect()
        }
        None => keycap_titles_on(names, &accelerator_of(table, name), l),
    };
    if caps.is_empty() {
        stored(table, name).unwrap_or_else(|| UI_SETTING_UNBOUND.text(l))
    } else {
        joined(names, &caps)
    }
}
/// The name of a shortcut or of a base combination on the page Shortcuts.
fn shortcut_name(name: &str, l: &Localizer) -> String {
    base_number(name).map_or_else(
        || p::command_label(name, l),
        |number| {
            TextRef::new(UI_SHORTCUTS_BASE)
                .arg("number", TextArg::Count(i64::from(number)))
                .resolve(l)
        },
    )
}
fn names(a: &Bindings, b: &Bindings) -> Vec<String> {
    let mut keys: std::collections::BTreeSet<_> = a
        .commands
        .keys()
        .chain(b.commands.keys())
        .cloned()
        .collect();
    keys.extend((1..=p::BASE_GROUP_COUNT).map(|n| format!("mod{n}")));
    keys.into_iter()
        .filter(|n| stored(a, n) != stored(b, n))
        .collect()
}
fn lines(diff: &[Delta], l: &Localizer, m: &Model) -> Vec<TextRef> {
    let mut lines = vec![];
    for d in diff {
        if let (C::SetBindings(a), C::SetBindings(b)) = (&d.before, &d.after) {
            for name in names(a, b) {
                lines.push(changed(
                    shortcut_name(&name, l),
                    binding(b, &name, l, m.general.terms.modifier_names),
                    binding(a, &name, l, m.general.terms.modifier_names),
                ));
            }
        } else {
            lines.push(changed(
                label(d, l),
                shown(&d.key, &d.after, l, m),
                shown(&d.key, &d.before, l, m),
            ));
        }
    }
    lines
}
impl WindowController {
    pub(super) fn ask_restore(&mut self, node: &NodeId, host: &mut dyn WindowHost) {
        let Some(m) = self.snapshot() else { return };
        if m.pending_reload {
            self.notices
                .borrow_mut()
                .say(Level::Info, TextRef::new(UI_SETTING_STALE));
            return;
        }
        self.history.follow(&m);
        self.history.preview_area = Some(m.active_workspace);
        self.history.preview = changes(self.shown(), &m);
        let mut rows = lines(&self.history.preview, &self.localizer, &m);
        let count = rows.len();
        if count == 0 {
            return;
        }
        rows.insert(0, TextRef::new(UI_RESTORE_ONLY));
        rows.push(TextRef::new(UI_RESTORE_SAFE));
        self.ask(
            DialogRequest::RestorePage {
                body: TextRef::lines(rows),
                count,
            },
            Some(node.clone()),
            host,
        );
    }
}
fn label(d: &Delta, l: &Localizer) -> String {
    match &d.key {
        Setting::Control(k) | Setting::Output(_, k) => k.label_id().text(l),
        Setting::Cycle => UI_SETTING_CYCLE.text(l),
        Setting::Floating(r) => r.bundle_id.clone(),
        Setting::Assignment(r) => r.id.clone(),
        Setting::Keys(Some(name)) => shortcut_name(name, l),
        Setting::Area(w, o) => format!(
            "{} {} {}",
            UI_LABEL_INITIAL_LAYOUT.text(l),
            w + 1,
            o.as_deref().unwrap_or("")
        ),
        _ => p::preference_control_id(&d.before, SessionTerms::default()).text(l),
    }
}
fn shown(key: &Setting, c: &C, l: &Localizer, m: &Model) -> String {
    let on = |b| {
        if b {
            UI_SETTING_ON.text(l)
        } else {
            UI_SETTING_OFF.text(l)
        }
    };
    match c {
        C::OnOutput { change, .. } => shown(key, change, l, m),
        C::SetMargins(v) => format!(
            "{} {}",
            v.top,
            p::length_unit_message_on(m.general.terms).text(l)
        ),
        C::SetPaddingSides {
            top,
            right,
            bottom,
            left,
        } => format!(
            "{top} / {right} / {bottom} / {left} {}",
            p::length_unit_message_on(m.general.terms).text(l)
        ),
        C::SetMainPaneRatio(v) | C::SetCenteredMaxWidth(v) => format!("{v}%"),
        C::SetWindowResizeStep(v) => format!("{v}%"),
        C::SetHudDuration(v) => format!("{v} ms"),
        C::SetWindowMinimumWidth(v) | C::SetWindowMinimumHeight(v) => {
            format!("{v} {}", p::length_unit_message_on(m.general.terms).text(l))
        }
        C::SetWindowMaxCount(v) | C::SetMainPaneCount(v) | C::SetAdaptiveColumnMinWidth(v) => {
            v.to_string()
        }
        C::SetRules(r) => r
            .small_window_threshold
            .map_or_else(|| on(false), |n| n.to_string()),
        C::SetTilingEnabled(enabled)
        | C::SetAutostart(enabled)
        | C::SetRuleEnabled { enabled, .. } => on(*enabled),
        C::SetHideMenuBarIcon(v) => on(!v),
        C::SetAccentColor(v) => v.clone(),
        C::SelectLayout(id)
        | C::SetWorkspaceLayout { layout: id, .. }
        | C::SetWorkspaceOutputLayout { layout: id, .. } => p::layout_label(*id, l),
        C::SetLayoutCycle(ids) => ids
            .iter()
            .map(|id| p::layout_label(*id, l))
            .collect::<Vec<_>>()
            .join(", "),
        C::SetBindings(b) => {
            if let Setting::Keys(Some(n)) = key {
                binding(b, n, l, m.general.terms.modifier_names)
            } else {
                UI_TAB_SHORTCUTS.text(l)
            }
        }
        C::SetMcpPermissions { tools: v, .. } => v.len().to_string(),
        C::SelectScope(s) => s.label(l),
        C::SetArrangement(a) => a.message_id().text(l),
        C::SetWindowSessionsLaunch(v) => on(*v),
        _ => {
            let (Setting::Control(k) | Setting::Output(_, k)) = key else {
                return String::new();
            };

            for state in [true, false] {
                if edit::change_for(k.id(), Edit::Toggle(state), m, l)
                    .is_some_and(|r| r.as_ref().ok() == Some(c))
                {
                    return on(state);
                }
            }
            for (i, text) in edit::choices(k.id(), m, l).into_iter().enumerate() {
                if edit::change_for(k.id(), Edit::Choice(i), m, l)
                    .is_some_and(|r| r.as_ref().ok() == Some(c))
                {
                    return text;
                }
            }
            k.label_id().text(l)
        }
    }
}
fn changed(label: String, old: String, value: String) -> TextRef {
    TextRef::new(UI_SETTING_CHANGED)
        .arg("label", TextArg::Data(label))
        .arg("old", TextArg::Data(old))
        .arg("value", TextArg::Data(value))
}
pub(super) fn description(d: &Delta, l: &Localizer, away: Option<String>, m: &Model) -> TextRef {
    if away.is_none()
        && let (C::SetLayoutCycle(before), C::SetLayoutCycle(after)) = (&d.before, &d.after)
    {
        let named =
            |id, layout| TextRef::new(id).arg("name", TextArg::Data(p::layout_label(layout, l)));
        if let Some(id) = before.iter().find(|id| !after.contains(id)) {
            return named(UI_SETTING_CYCLE_REMOVED, *id);
        }
        if let Some(id) = after.iter().find(|id| !before.contains(id)) {
            return named(UI_SETTING_CYCLE_ADDED, *id);
        }
        if let Some((position, id)) = after.iter().enumerate().max_by_key(|(i, id)| {
            before
                .iter()
                .position(|x| x == *id)
                .map_or(0, |old| old.abs_diff(*i))
        }) {
            return named(UI_SETTING_CYCLE_MOVED, *id)
                .arg("position", TextArg::Count((position + 1) as i64));
        }
    }
    let name = label(d, l);
    let old = shown(&d.key, &d.before, l, m);
    if let Some(page) = away {
        TextRef::new(UI_SETTING_UNDONE)
            .arg("page", TextArg::Data(page))
            .arg("label", TextArg::Data(name))
            .arg("value", TextArg::Data(old))
    } else {
        changed(name, old, shown(&d.key, &d.after, l, m))
    }
}
pub(super) fn restored(page: SectionId, count: usize) -> TextRef {
    TextRef::new(UI_RESTORE_DONE)
        .arg("page", TextArg::Text(TextRef::new(page.message_id())))
        .arg("count", TextArg::Count(count as i64))
}

#[test]
fn setting_notice_names_the_layout_removed_from_the_cycle() {
    use tessera_core::layout::LayoutId;
    let l = Localizer::with_locale("en");
    let m = Model::new(&l);
    let d = Delta {
        key: Setting::Cycle,
        before: C::SetLayoutCycle(vec![LayoutId::Tall, LayoutId::Grid]),
        after: C::SetLayoutCycle(vec![LayoutId::Tall]),
    };
    assert_eq!(
        description(&d, &l, None, &m).resolve(&l),
        "“Grid” was removed from the cycle."
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_session_footer_preserves_section_spacing() {
        let model = Model::new(&tessera_i18n::Localizer::with_locale("en"));
        let mut page = TreeNode::new(
            NodeId::root(crate::toolkit::id::Surface::Preferences),
            NodeKind::Group,
        );
        page.layout.gap = None;
        foot(&mut page, SectionId::Session, &model);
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
            foot(&mut page, SectionId::Application, &model);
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
        lines(&changes(SectionId::Shortcuts, &m), &l, &m)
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
}
