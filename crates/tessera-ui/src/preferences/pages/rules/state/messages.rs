// SPDX-License-Identifier: GPL-3.0-or-later
//! Bind the rules and the current editor to the rows of this snapshot.
use super::*;

#[derive(Clone, Copy)]
pub(super) enum RuleAction {
    Enabled,
    Edit,
    Remove,
    Move(bool),
}
#[derive(Clone, Copy)]
pub(super) enum Field {
    App,
    Title,
    Float,
    Main,
    Sticky,
    Fullscreen,
    Area,
    Match(RuleMatch),
    Apply,
    Destination,
    Window,
}
#[derive(Clone, Copy)]
pub(super) enum Message {
    New,
    Test,
    Default(bool),
    Small,
    Threshold,
    Undo,
    Verdict,
    Rule(usize, RuleAction),
    Close,
    Save,
    Pick,
    Field(Field),
}

impl RulesPageState {
    pub(crate) fn has_message(&self, node: &NodeId) -> bool {
        self.bindings.0.contains_key(node)
    }

    pub(super) fn bind(&mut self) {
        let content = self.content();
        let page = page_id(&content);
        self.bindings.0.clear();
        let mut bind = |id: NodeId, message| {
            if self.tree.get(&id).is_some()
                || self
                    .dialog
                    .as_ref()
                    .is_some_and(|sheet| sheet.get(&id).is_some())
            {
                self.bindings.0.insert(id, message);
            }
        };
        bind(new_id(&page), Message::New);
        bind(empty_action_id(&page), Message::New);
        let test = page.child("test");
        bind(test.child("window"), Message::Test);
        bind(
            test.child("verdict")
                .child("lines")
                .child("chain")
                .child("edit-rule"),
            Message::Verdict,
        );
        let mode = page.child("others").child("card").child("mode");
        bind(mode.keyed("option", "tile"), Message::Default(true));
        bind(mode.keyed("option", "float"), Message::Default(false));
        let (switch, limit) = small_windows_controls(&content);
        bind(switch, Message::Small);
        bind(limit, Message::Threshold);
        bind(
            page.keyed("toast", "removed").child("action"),
            Message::Undo,
        );
        let rows = self.state.rows();
        for (place, row) in rows.iter().enumerate() {
            let id = list_id(&page, row.source).keyed("row", row_key(&rows, place));
            for (key, action) in [
                ("enabled", RuleAction::Enabled),
                ("edit", RuleAction::Edit),
                ("remove", RuleAction::Remove),
                ("move-earlier", RuleAction::Move(true)),
                ("move-later", RuleAction::Move(false)),
            ] {
                bind(control_id(&id, key), Message::Rule(place, action));
            }
        }
        if self.dialog.is_none() {
            return;
        }
        let dialog = rule_editor::dialog_id(&self.window);
        let when = dialog.child("when");
        let then = dialog.child("then");
        let app = when.child("app");
        let area = then.child("area");
        bind(dialog.child("close"), Message::Close);
        bind(dialog.child("footer").child("cancel"), Message::Close);
        bind(dialog.child("footer").child("save"), Message::Save);
        bind(app.child("pick"), Message::Pick);
        for (kind, key, _) in MATCHES {
            bind(
                when.child("match").keyed("option", key),
                Message::Field(Field::Match(kind)),
            );
        }
        for (id, field) in [
            (app.child("entry"), Field::App),
            (when.child("title").child("entry"), Field::Title),
            (then.child("float").child("switch"), Field::Float),
            (then.child("open-in-main"), Field::Main),
            (then.child("sticky"), Field::Sticky),
            (then.child("open-fullscreen"), Field::Fullscreen),
            (area.child("switch"), Field::Area),
            (dialog.child("apply").child("switch"), Field::Apply),
            (area.child("choice"), Field::Destination),
            (app.child("windows"), Field::Window),
        ] {
            bind(id, Message::Field(field));
        }
    }
}
