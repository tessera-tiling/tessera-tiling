// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::peers::json::{measure_name, symbol_word};
use serde_json::{Value, json};
use tessera_ui::preferences::{WelcomePress, edit::Edit, welcome};
use tessera_ui::toolkit::component::{Look, NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::{child_form, container_form};
use tessera_ui::toolkit::names::Spacing;
use tessera_ui::toolkit::realize::{Placement, resolve_tree};

#[test]
fn artwork_qt_welcome_uses_neutral_pictures() {
    let mut model = PreferencesModel::from_config(
        tessera_settings::Settings::default(),
        &tessera_i18n::Localizer::with_locale("en"),
    );
    model.welcome = Some(tessera_ui::preferences::Welcome {
        start_at_login: Some(true),
        can_arrange: true,
        needs_permission: false,
    });
    let mut scope = crate::preferences::pictures::sources::PictureScope::default();
    let value = payload(&model, &welcome::Install::default(), &mut scope).unwrap();
    for figure in value["pictures"].as_array().unwrap() {
        let key = serde_json::from_value(figure["picture"]["artwork"].clone()).unwrap();
        assert!(crate::preferences::pictures::sources::lookup(&key).is_some());
    }
}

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
    let mut scope = crate::preferences::pictures::sources::PictureScope::default();
    let value = payload(&model, &welcome::Install::default(), &mut scope).unwrap();
    assert_eq!(value["rows"].as_array().unwrap().len(), 5);
    assert_eq!(value["pictures"].as_array().unwrap().len(), 2);
    assert_eq!(value["enabled"], true);
    assert_eq!(value["defaultAction"], "main");
    // KDE lays 30 percent of the accent under its main button (`.btn.primary`, `--sel`).
    let mut on_kde = model.clone();
    on_kde.drawn = DrawnValues::for_design(tessera_ui::Design::Kde);
    let kde = payload(&on_kde, &welcome::Install::default(), &mut scope).unwrap();
    assert_eq!(kde["primaryFill"], f64::from(0x4D_u8) / 255.0);
    assert_eq!(
        (&value["margin"], &value["gap"]),
        (&json!("page"), &json!("related"))
    );
    assert_eq!(
        (&value["freeWidth"], &value["freeHeight"]),
        (&json!(welcome::FREE_WIDTH), &json!(welcome::FREE_HEIGHT))
    );
    assert_eq!(value["notice"], Value::Null);
    assert_eq!(value["head"]["symbol"], "ownapplication");
    assert_eq!(
        value["head"]["weight"],
        model.drawn.page_heading_weight.css()
    );
    assert_eq!(value["arrow"], "→");
    for (figure, caption) in value["pictures"]
        .as_array()
        .unwrap()
        .iter()
        .zip(["Before", "After"])
    {
        assert!(figure["caption"].as_str().unwrap().starts_with(caption));
        for scheme in ["light", "dark"] {
            let ops = figure["picture"][scheme].as_array().unwrap();
            let named = |name| ops.iter().any(|op| op["o"] == "text" && op["text"] == name);
            assert!(
                ["Firefox", "Terminal", "Editor"].into_iter().all(named),
                "{scheme}: {ops:?}"
            );
        }
    }
    for line in value["rows"]
        .as_array()
        .unwrap()
        .iter()
        .chain([&value["all"]])
    {
        assert!(line["label"]["text"].is_string(), "{line}");
        assert!(line["parts"].as_array().unwrap().len() > 1, "{line}");
    }
    model.welcome.as_mut().unwrap().can_arrange = false;
    let waiting = payload(&model, &welcome::Install::default(), &mut scope).unwrap();
    assert_eq!(waiting["defaultAction"], "later");
    assert!(waiting["waiting"].as_str().is_some_and(|s| !s.is_empty()));
    let state = model.welcome.as_mut().unwrap();
    state.needs_permission = true;
    let lacking = payload(&model, &welcome::Install::default(), &mut scope).unwrap();
    assert_eq!(lacking["notice"]["symbol"], "level(warning)");
    assert!(
        lacking["notice"]["detail"]
            .as_str()
            .is_some_and(|s| !s.is_empty())
    );
    model.welcome = None;
    assert!(payload(&model, &welcome::Install::default(), &mut scope).is_none());
}

fn payload(
    model: &PreferencesModel,
    install: &welcome::Install,
    scope: &mut crate::preferences::pictures::sources::PictureScope,
) -> Option<Value> {
    let root = install.tree(model)?;
    let l = model.localizer();
    let label = |n: &TreeNode| n.text.as_ref().map(|t| t.resolve(&l)).unwrap_or_default();
    let (content, answers, margin) = welcome::split(root.clone())?;
    let space = |name: Option<Spacing>| name.map(|name| format!("{name:?}").to_lowercase());
    let gap = |node: &TreeNode| {
        space(container_form(&node.layout, node.look, false, &DrawnValues::DEFAULT).gap)
    };
    let part = |key| {
        content
            .children
            .iter()
            .find(|n| n.id == welcome::id().child(key))
    };
    let line = |title: &TreeNode, carrier: &TreeNode, parts: &[TreeNode]| {
        let parts: Vec<_> = parts
            .iter()
            .map(|node| {
                json!({
                    "text": label(node),
                    "decorative": node.decorative,
                    "keycap": node.look == Look::Keycap,
                })
            })
            .collect();
        json!({
            "label": { "text": label(title), "decorative": title.decorative },
            "parts": parts,
            "spoken": carrier.accessible_name.as_ref().map(|text| text.resolve(&l)),
        })
    };
    let shortcuts = part("keys");
    let rows: Vec<_> = shortcuts
        .iter()
        .flat_map(|n| &n.children[0].children)
        .map(|row| {
            let keys = &row.children[1];
            line(&row.children[0].children[0], keys, &keys.children)
        })
        .collect();
    let drawn = model.drawn.with_accent_in_force();
    let picture_drawn = Rc::new(drawn);
    let mut sources = std::collections::HashMap::new();
    let pictures: Vec<_> = part("picture")?
        .children
        .iter()
        .filter_map(|figure| {
            let [picture, caption] = figure.children.as_slice() else {
                return None;
            };
            let drawing = crate::preferences::pictures::diagram::miniature_ops(
                picture.miniature.as_ref()?,
                &drawn,
            );
            let area = drawn.preview.area;
            let node = tessera_ui::toolkit::factory::ResolvedNode::of(
                picture,
                None,
                0,
                tessera_ui::toolkit::factory::Position::Frame(tessera_ui::toolkit::layout::Rect {
                    x: 0,
                    y: 0,
                    width: area.width(),
                    height: area.height(),
                }),
                &l,
                Rc::clone(&picture_drawn),
            );
            let id = picture.id.to_string();
            sources.insert(
                id.clone(),
                tessera_ui::preview::artwork::PictureSource::of(&node),
            );
            Some((id, drawing, label(caption)))
        })
        .collect();
    scope.replace(sources);
    let pictures: Vec<_> = pictures
        .into_iter()
        .map(|(id, mut drawing, caption)| {
            drawing["artwork"] = serde_json::to_value(scope.key(&id)).expect("picture key");
            json!({"picture": drawing, "caption": caption})
        })
        .collect();
    let resolved = resolve_tree(
        &Tree::new(root.clone()).ok()?,
        &drawn,
        &l,
        Placement::Containers,
        false,
    )
    .ok()?;
    let mut symbols = Vec::new();
    let mut art = |node: &TreeNode| {
        let art = resolved
            .iter()
            .find(|found| found.id == node.id)
            .and_then(crate::symbols::publish);
        symbols.extend(art.iter().cloned());
        art
    };
    let [mark, texts] = part("head")?.children.as_slice() else {
        return None;
    };
    let head = json!({
        "symbol": mark.symbol.map(symbol_word),
        "symbolArt": art(mark),
        "size": measure_name(welcome::MARK_SIZE),
        "weight": model.drawn.page_heading_weight.css(),
        "title": label(&texts.children[0]),
        "intro": label(&texts.children[1]),
    });
    // What is missing, or how the installation goes: the sign, the title and the line under it.
    let notice = content
        .children
        .iter()
        .find(|n| n.kind == NodeKind::Banner)
        .map(|card| {
            let texts = &card.children[0].children;
            let mut lines = texts.iter().map(label);
            json!({
                "weight": texts.first().map(|title| child_form(&title.layout, false).weight.css()),
                "symbol": card.symbol.map(symbol_word),
                "symbolArt": art(card),
                "boxed": card.look == Look::StatusBanner,
                "title": lines.next(),
                "detail": lines.next().unwrap_or_default(),
            })
        });
    scope.replace_symbols(symbols);
    let (footer, over) = answers.children.split_last()?;
    let (login, all) = over.split_last()?;
    let [later, main] = footer.children.as_slice() else {
        return None;
    };
    let values = crate::peers::json::drawn_json(&model.drawn);
    let row = model.drawn.look_box(Look::ReadRow);
    Some(json!({
        "width": welcome::WIDTH,
        "freeWidth": welcome::FREE_WIDTH,
        "freeHeight": welcome::FREE_HEIGHT,
        "margin": space(margin),
        "gap": gap(&content),
        "buttonGap": gap(footer),
        "defaultAction": welcome::initial_focus(&answers).name()?,
        "title": label(&root),
        "head": head,
        "pictures": pictures,
        "arrow": part("picture").map(|n| label(&n.children[1])),
        "five": shortcuts.map(label),
        "rows": rows,
        "row": row.map(|pad| json!({
            "inline": pad.padding_inline,
            "block": pad.padding_block,
            "least": pad.min_height,
        })),
        "all": all.first().and_then(|node| {
            let (title, parts) = node.children.split_first()?;
            Some(line(title, node, parts))
        }),
        "cap": values["keycap"],
        "card": values["card"],
        "notice": notice,
        "login": label(login),
        "checked": model.welcome?.start_at_login.unwrap_or(false),
        "available": login.enabled,
        "reason": login.disabled_reason.as_ref().map(|t| t.resolve(&l)),
        "later": label(later),
        "main": label(main),
        "primaryFill": if main.prominent {
            f64::from(model.drawn.primary_button_fill_alpha) / 255.0
        } else {
            0.0
        },
        "enabled": main.enabled,
        "waiting": main.disabled_reason.as_ref().map(|t| t.resolve(&l)),
    }))
}

#[derive(Default)]
pub(super) struct Welcome {
    root: Cell<Option<shim::Root>>,
    install: RefCell<welcome::Install>,
    scope: RefCell<crate::preferences::pictures::sources::PictureScope>,
    preview: Cell<bool>,
}

/// Holds the preview window and its picture sources until the caller closes it.
pub struct WelcomePreview {
    root: shim::Root,
    welcome: Rc<Welcome>,
}

impl WelcomePreview {
    pub fn root(&self) -> shim::Root {
        self.root
    }
}

impl Drop for WelcomePreview {
    fn drop(&mut self) {
        self.welcome.scope.borrow_mut().clear();
        self.welcome.root.take();
    }
}

/// Opens the window of the first start alone, for a capture.
pub fn open_first_start(services: Services) -> Option<WelcomePreview> {
    let welcome = Rc::new(Welcome::default());
    welcome.preview.set(true);
    welcome.show(services, true);
    Some(WelcomePreview {
        root: welcome.root.get()?,
        welcome,
    })
}

impl Welcome {
    pub(super) fn show(self: &Rc<Self>, services: Services, raise: bool) -> bool {
        if self.root.get().is_none() && !raise {
            self.scope.borrow_mut().clear();
            return false;
        }
        let model = (services.snapshot)();
        let data = {
            let mut scope = self.scope.borrow_mut();
            payload(&model, &self.install.borrow(), &mut scope)
        };
        let Some(data) = data else {
            self.scope.borrow_mut().clear();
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
                self.scope.borrow_mut().clear();
                return false;
            };
            self.root.set(Some(root));
            let _ = (services.on_change)(PreferencesChange::WelcomeShown);
            let weak = Rc::downgrade(self);
            shim::every(
                tessera_ui::application::QT_WELCOME_POLL,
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
        if self.preview.get() && answer == "closed" {
            let _ = (services.on_change)(PreferencesChange::PressWelcome(WelcomePress::Closed));
            self.root.take();
            self.scope.borrow_mut().clear();
            root.invoke("dismiss");
            return;
        }
        if !login.is_empty() {
            root.set_text("welcome", "loginEdit", "");
            let _ = (services.on_change)(PreferencesChange::SetWelcomeStartAtLogin(login == "on"));
        }
        let model = (services.snapshot)();
        let Some(w) = model.welcome else {
            self.scope.borrow_mut().clear();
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
