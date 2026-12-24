// SPDX-License-Identifier: GPL-3.0-or-later
//! Use the same read as undo, with the default and live models in reverse.
use super::values::{Delta, Setting};
use super::*;
use crate::preferences::shortcuts::combination_label;
use crate::preferences::{self as p, PreferencesChange as C, PreferencesModel as Model, edit};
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
            (C::SetBindings(a), C::SetBindings(b)) => names(a, b, &m.localizer()).len(),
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

fn binding(table: &Bindings, name: &str, l: &Localizer) -> String {
    let keys = match name {
        "mod1" => Some(table.mod1.join(" + ")),
        "mod2" => Some(table.mod2.join(" + ")),
        "mod3" => table.mod3.as_ref().map(|v| v.join(" + ")),
        "mod4" => table.mod4.as_ref().map(|v| v.join(" + ")),
        _ => match table.commands.get(name) {
            Some(CommandBinding::Key(b)) => Some(format!("{} + {}", b.modifier, b.key)),
            _ => None,
        },
    };
    keys.unwrap_or_else(|| UI_SETTING_UNBOUND.text(l))
}
fn names(a: &Bindings, b: &Bindings, l: &Localizer) -> Vec<String> {
    let mut keys: std::collections::BTreeSet<_> = a
        .commands
        .keys()
        .chain(b.commands.keys())
        .cloned()
        .collect();
    keys.extend((1..=4).map(|n| format!("mod{n}")));
    keys.into_iter()
        .filter(|n| binding(a, n, l) != binding(b, n, l))
        .collect()
}
fn lines(diff: &[Delta], l: &Localizer, m: &Model) -> Vec<TextRef> {
    let mut lines = vec![];
    for d in diff {
        if let (C::SetBindings(a), C::SetBindings(b)) = (&d.before, &d.after) {
            for name in names(a, b, l) {
                lines.push(changed(
                    p::command_label(&name, l),
                    binding(b, &name, l),
                    binding(a, &name, l),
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
        Setting::Keys(Some(name)) => p::command_label(name, l),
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
                binding(b, n, l)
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
}
