// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use serde_json::{Value, json};
use tessera_ui::preferences::{WelcomePress, edit::Edit, welcome};
use tessera_ui::toolkit::component::{Look, NodeKind, TreeNode};
use tessera_ui::toolkit::names::Spacing;

#[test]
fn welcome_window_draws_the_shared_commands_and_both_previews() {
    let mut model = PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &tessera_i18n::Localizer::with_locale("en"),
    );
    model.welcome = Some(tessera_ui::preferences::Welcome {
        start_at_login: Some(true),
        can_arrange: true,
        needs_permission: false,
    });
    let value = payload(&model, &welcome::Install::default()).unwrap();
    assert_eq!(value["rows"].as_array().unwrap().len(), 5);
    assert_eq!(value["pictures"].as_array().unwrap().len(), 2);
    assert_eq!(value["enabled"], true);
    assert_eq!(value["defaultAction"], "main");
    assert_eq!(
        (&value["margin"], &value["gap"]),
        (&json!("page"), &json!("related"))
    );
    assert_eq!(value["notes"], json!([]));
    for line in value["rows"]
        .as_array()
        .unwrap()
        .iter()
        .chain([&value["all"]])
    {
        assert!(
            line["label"].is_string() && line["keys"].as_array().unwrap().len() > 1,
            "{line}"
        );
    }
    model.welcome.as_mut().unwrap().can_arrange = false;
    let waiting = payload(&model, &welcome::Install::default()).unwrap();
    assert_eq!(waiting["defaultAction"], "later");
    assert!(waiting["waiting"].as_str().is_some_and(|s| !s.is_empty()));
    model.welcome = None;
    assert!(payload(&model, &welcome::Install::default()).is_none());
}

/// The nodes under `node` that hold no other node.
fn leaves<'a>(node: &'a TreeNode, found: &mut Vec<&'a TreeNode>) {
    if node.children.is_empty() {
        found.push(node);
    }
    for child in &node.children {
        leaves(child, found);
    }
}

fn payload(model: &PreferencesModel, install: &welcome::Install) -> Option<Value> {
    let root = install.tree(model)?;
    let l = model.localizer();
    let label = |n: &TreeNode| n.text.as_ref().map(|t| t.resolve(&l)).unwrap_or_default();
    let (content, answers, margin) = welcome::split(root.clone())?;
    let space = |name: Option<Spacing>| name.map(|name| format!("{name:?}").to_lowercase());
    let children = &root.children;
    let part = |key| children.iter().find(|n| n.id == welcome::id().child(key));
    // A line of shortcuts: its words and its keys, each one a key cap.
    let line = |node: &TreeNode| {
        let mut texts = Vec::new();
        leaves(node, &mut texts);
        let of = |cap| {
            texts
                .iter()
                .filter(move |n| (n.look == Look::Keycap) == cap)
        };
        json!({"label":of(false).next().map(|n| label(n)),"keys":of(true).map(|n| label(n)).collect::<Vec<_>>(),
        "spoken":node.accessible_name.as_ref().map(|t| t.resolve(&l))})
    };
    let shortcuts = part("keys");
    let rows: Vec<_> = shortcuts
        .iter()
        .flat_map(|n| &n.children[0].children)
        .map(line)
        .collect();
    let notes: Vec<_> = children
        .iter()
        .skip(1)
        .filter(|n| n.kind == NodeKind::Note)
        .map(label)
        .collect();
    let drawn = crate::peers::json::drawn_json(&model.drawn);
    let login = children.iter().find(|n| n.kind == NodeKind::Switch)?;
    let actions = children.last()?;
    let default_action = welcome::initial_focus(actions).name()?;
    let footer = &actions.children;
    let pictures: Vec<_> = children[1]
        .children
        .iter()
        .filter_map(|n| {
            let layout = n.preview.as_ref()?.layout?;
            let scene = tessera_ui::preview::build_scene(layout, &Default::default())?;
            Some(tessera_ui::preview::render_svg(&scene, &model.drawn))
        })
        .collect();
    Some(
        json!({"margin":space(margin),"gap":space(content.layout.gap),"buttonGap":space(answers.layout.gap),"defaultAction":default_action,"title":label(&root),"intro":label(&children[0]),"pictures":pictures,"five":shortcuts.map(label),"rows":rows,"all":part("all").map(line),"cap":drawn["keycap"],"card":drawn["card"],
    "notes":notes,"login":label(login),"checked":model.welcome?.start_at_login.unwrap_or(false),"available":login.enabled,
    "reason":login.disabled_reason.as_ref().map(|t|t.resolve(&l)), "later":label(&footer[0]),"main":label(&footer[1]),"enabled":footer[1].enabled,"waiting":footer[1].disabled_reason.as_ref().map(|t|t.resolve(&l))}),
    )
}

#[derive(Default)]
pub(super) struct Welcome {
    root: Cell<Option<shim::Root>>,
    install: RefCell<welcome::Install>,
}

impl Welcome {
    pub(super) fn show(self: &Rc<Self>, services: Services, raise: bool) -> bool {
        let model = (services.snapshot)();
        let Some(data) = payload(&model, &self.install.borrow()) else {
            if let Some(root) = self.root.take() {
                root.invoke("dismiss");
            }
            return false;
        };
        let root = if let Some(root) = self.root.get() {
            root
        } else {
            if !raise {
                return false;
            }
            let Some(root) =
                shim::load("qrc:/qt/qml/app/tesseratiling/tessera/qml/WelcomeWindow.qml")
            else {
                return false;
            };
            self.root.set(Some(root));
            let _ = (services.on_change)(PreferencesChange::WelcomeShown);
            let weak = Rc::downgrade(self);
            shim::every(
                Duration::from_millis(80),
                Box::new(move || {
                    let Some(this) = weak.upgrade() else {
                        return false;
                    };
                    if this.root.get().is_none() {
                        return false;
                    }
                    this.tick(&services, root);
                    this.root.get().is_some()
                }),
            );
            root
        };
        root.set_text("welcome", "payload", &data.to_string());
        if raise {
            root.invoke("present");
        }
        true
    }

    fn tick(self: &Rc<Self>, services: &Services, root: shim::Root) {
        let done = self.install.borrow_mut().poll();
        let answer = root.text_of("welcome", "answer").unwrap_or_default();
        // Read the checkbox separately so a second click in this timer period cannot erase it.
        let login = root.text_of("welcome", "loginEdit").unwrap_or_default();
        if !done && answer.is_empty() && login.is_empty() {
            return;
        }
        root.set_text("welcome", "answer", "");
        if !login.is_empty() {
            root.set_text("welcome", "loginEdit", "");
            let _ = (services.on_change)(PreferencesChange::SetWelcomeStartAtLogin(login == "on"));
        }
        let model = (services.snapshot)();
        let Some(w) = model.welcome else {
            self.root.take();
            root.invoke("dismiss");
            return;
        };
        let change = match answer.as_str() {
            "closed" => Some(PreferencesChange::PressWelcome(WelcomePress::Closed)),
            "later" => Some(PreferencesChange::PressWelcome(WelcomePress::NotNow)),
            "yes" | "no" => {
                self.install.borrow_mut().answer(&model, answer == "yes");
                None
            }
            "main" => {
                if let Some(tree) = self.install.borrow_mut().ask(&model) {
                    let l = model.localizer();
                    let words: Vec<_> = std::iter::once(tree.root())
                        .chain(&tree.root().children)
                        .map(|n| n.text.as_ref().map(|t| t.resolve(&l)).unwrap_or_default())
                        .collect();
                    root.set_text("welcome", "prompt", &json!(words).to_string());
                    root.invoke("ask");
                    return;
                }
                if let Some(welcome::Action::Change(c)) =
                    welcome::event(w, &welcome::main_button(), Edit::Press)
                {
                    Some(c)
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(c) = change {
            let _ = (services.on_change)(c);
        }
        self.show(services.clone(), false);
    }
}
