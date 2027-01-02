// SPDX-License-Identifier: GPL-3.0-or-later
//! The `RowsModel` methods of the Qt bridge, moved out of `bridge.rs` (cxx-qt accepts
//! `impl qobject::X` outside the bridge module).
//!
//! The rows are the ones `tessera-ui` declares in the tree of the open page; every role the
//! delegate reads comes from that tree, and every edit the reader makes goes back to the node
//! the tree names.

use super::*;
use crate::peers::json::tag_json;
use crate::preferences::widgets::PageRow;
use crate::preferences::widgets::*;
use crate::profile::QtProfile;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::toolkit::component::{CardPosition, Look, NodeKind, NodeState, TagTone};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::profile::Profile;

impl qobject::RowsModel {
    /// The node of the tree the row `row` is.
    fn node(&self, row: &PageRow) -> Option<&tessera_ui::toolkit::component::TreeNode> {
        self.tree.as_ref().and_then(|tree| tree.get(&row.node))
    }

    /// The node of the tree that holds the control of the row `row`.
    fn control(&self, row: &PageRow) -> Option<&tessera_ui::toolkit::component::TreeNode> {
        self.tree.as_ref()?.get(row.control.as_ref()?)
    }

    /// The card or box-only fold group that holds the row `row`, if the core declares one.
    fn card(&self, row: &PageRow) -> Option<&tessera_ui::toolkit::component::TreeNode> {
        let tree = self.tree.as_ref()?;
        let parent = tree
            .nodes()
            .find(|node| node.children.iter().any(|child| child.id == row.node))?;
        (parent.kind == tessera_ui::toolkit::component::NodeKind::Card
            || self.control(row).is_some_and(|control| control.box_only))
        .then_some(parent)
    }
    /// The widest the core lets the box of the row `row` grow where it places it, as the name
    /// of its measure. The row's own stack is the same in the wide and the compact form.
    fn box_width(&self, row: &PageRow) -> Option<String> {
        let id = row.control.as_ref()?;
        let parent = self
            .tree
            .as_ref()?
            .nodes()
            .find(|node| node.children.iter().any(|child| &child.id == id))?;
        let at = parent.children.iter().position(|child| &child.id == id)?;
        tessera_ui::toolkit::layout::placed_layout(parent, at, false)
            .max_width
            .map(|measure| format!("{measure:?}").to_lowercase())
    }
    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(app) = app() else {
            return QVariant::default();
        };
        let Some(row) = usize::try_from(index.row())
            .ok()
            .and_then(|row| self.rows.get(row))
        else {
            return QVariant::default();
        };
        let Some(role) = RowRole::from_id(role) else {
            return QVariant::default();
        };
        let localizer = app.localizer();
        let drawn = app.drawn();
        let node = self.node(row);
        let control = self.control(row);
        match role {
            RowRole::NodeId => variant(&row.node.to_string()),
            RowRole::Kind => variant(QtProfile::role(row.kind).qml),
            RowRole::DisabledReason => variant(
                &control
                    .and_then(|control| control.disabled_reason.as_ref())
                    .map(|reason| reason.resolve(&localizer))
                    .unwrap_or_default(),
            ),
            RowRole::Title => variant(&row.title),
            RowRole::Description => variant(&row.description),
            RowRole::Value => {
                let radios = radios_of(control);
                variant(&if radios.is_empty() {
                    value_of(popup_of(control).or(control), &localizer)
                } else {
                    radios
                        .iter()
                        .filter_map(|option| radio_of(option))
                        .find(|radio| radio.state == NodeState::Checked(true))
                        .map(|radio| text_of(Some(radio), &localizer))
                        .unwrap_or_default()
                })
            }
            RowRole::Swatch => variant(
                control
                    .and_then(|node| match &node.state {
                        NodeState::Text(text) => tessera_ui::toolkit::component::color_swatch(text),
                        _ => None,
                    })
                    .unwrap_or_default(),
            ),
            RowRole::Options => {
                let radios = radios_of(control);
                let options: QStringList = if radios.is_empty() {
                    popup_of(control)
                        .map(|popup| {
                            popup
                                .options
                                .iter()
                                .map(|option| {
                                    QString::from(option.text.resolve(&localizer).as_str())
                                })
                                .collect()
                        })
                        .unwrap_or_default()
                } else {
                    radios
                        .iter()
                        .map(|option| QString::from(text_of(radio_of(option), &localizer).as_str()))
                        .collect()
                };
                QVariant::from(&options)
            }
            RowRole::OptionHelp => {
                let help: QStringList = radios_of(control)
                    .iter()
                    .map(|option| {
                        let note = option
                            .children
                            .iter()
                            .find(|part| part.kind == NodeKind::Note);
                        QString::from(text_of(note, &localizer).as_str())
                    })
                    .collect();
                QVariant::from(&help)
            }
            RowRole::Tag => variant(
                &node
                    .and_then(|node| {
                        node.children
                            .iter()
                            .find(|child| matches!(child.look, Look::Tag(_)))
                    })
                    .map(|tag| {
                        let mut pill = tag_json(&drawn);
                        pill["muted"] = (tag.look == Look::Tag(TagTone::Muted)).into();
                        pill["failure"] = (tag.look == Look::Tag(TagTone::Failure)).into();
                        pill["text"] = text_of(Some(tag), &localizer).into();
                        pill.to_string()
                    })
                    .unwrap_or_default(),
            ),
            // The note under the pop-up exists only while the option it shows has help.
            RowRole::PopupHelp => variant(&text_of(
                control.and_then(|control| {
                    control
                        .children
                        .iter()
                        .find(|part| part.kind == NodeKind::Note)
                }),
                &localizer,
            )),
            RowRole::Selected => {
                let radios = radios_of(control);
                let at = if radios.is_empty() {
                    popup_of(control).and_then(|popup| popup.selected)
                } else {
                    radios.iter().position(|option| {
                        radio_of(option).is_some_and(|r| r.state == NodeState::Checked(true))
                    })
                };
                QVariant::from(&at.and_then(|at| i32::try_from(at).ok()).unwrap_or(-1))
            }
            RowRole::Enabled => QVariant::from(&row.enabled),
            RowRole::Error => variant(&text_of(child(node, "error"), &localizer)),
            RowRole::From => QVariant::from(&bound(control, false)),
            RowRole::To => QVariant::from(&bound(control, true)),
            RowRole::Unit => variant(&text_of(child(node, "unit"), &localizer)),
            RowRole::BoxWidth => variant(&self.box_width(row).unwrap_or_default()),
            RowRole::DiagramShapes => variant(
                &node
                    .and_then(|row| row.children.iter().find(|child| child.diagram.is_some()))
                    .map(|picture| {
                        let key = self.picture_scope.key(&picture.id.to_string());
                        crate::preferences::pictures::diagram::shapes_json(
                            &drawn,
                            picture.diagram.as_ref().expect("diagram child"),
                            Some(serde_json::to_value(key).expect("picture key")),
                        )
                    })
                    .unwrap_or_default(),
            ),
            RowRole::DiagramName => variant(&text_of(child(node, "diagram"), &localizer)),
            RowRole::Card => variant(
                self.card(row)
                    .and_then(|card| {
                        let children: Vec<NodeId> =
                            card.children.iter().map(|child| child.id.clone()).collect();
                        CardPosition::of(&children, &row.node)
                    })
                    .map(CardPosition::as_str)
                    .unwrap_or(""),
            ),
            RowRole::Position => QVariant::from(&i32::try_from(row.position).unwrap_or(i32::MAX)),
            RowRole::InFold => QVariant::from(&self.card(row).is_some()),
            RowRole::Group => variant(row.group.as_deref().unwrap_or_default()),
        }
    }

    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        roles(&RowRole::ALL.map(|role| (role.id(), role.name())))
    }

    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        i32::try_from(self.rows.len()).unwrap_or(i32::MAX)
    }

    /// Shows the page of the section at position `section` of the sidebar: the controller
    /// switches to it, and the rows follow.
    pub fn show_section(self: Pin<&mut Self>, section: i32) {
        if let Some(app) = app()
            && let Some(section) = usize::try_from(section)
                .ok()
                .and_then(|at| app.sections().get(at).copied())
        {
            let shown = app.controller().shown();
            if shown != section {
                app.post(WindowInput::SectionPicked(section));
            }
        }
        self.refresh_all();
    }

    /// The controller drew the page again (or the notices changed): the rows, the head and
    /// the notices are read again.
    pub fn refresh(self: Pin<&mut Self>) {
        self.refresh_all();
    }

    pub fn toggle(self: Pin<&mut Self>, row: i32, on: bool) {
        self.edited(row, Edit::Toggle(on));
    }

    pub fn text(self: Pin<&mut Self>, row: i32, text: &QString) {
        let text = String::from(text);
        self.edited(row, Edit::Text(text));
    }

    pub fn select(self: Pin<&mut Self>, row: i32, index: i32) {
        let Ok(index) = usize::try_from(index) else {
            return;
        };
        // A radio column answers on the radio of the option; a pop-up on the pop-up itself,
        // which sits in a group while its options have help.
        let target = {
            let Some(row) = usize::try_from(row).ok().and_then(|row| self.rows.get(row)) else {
                return;
            };
            let control = self.control(row);
            let radios = radios_of(control);
            let empty = radios.is_empty();
            tessera_ui::toolkit::event::routing::option_edit(
                !empty,
                radios
                    .get(index)
                    .and_then(|option| radio_of(option))
                    .map(|node| &node.id),
                empty
                    .then(|| popup_of(control))
                    .flatten()
                    .map(|node| &node.id),
                index,
            )
        };
        if let Some((node, edit)) = target {
            self.send(node, edit);
        }
    }

    pub fn press(self: Pin<&mut Self>, row: i32) {
        self.edited(row, Edit::Press);
    }

    /// Escape, sent with no node: the controller answers (the box shows its confirmed value
    /// or the window closes). It always takes it.
    pub fn escape(self: Pin<&mut Self>) -> bool {
        if let Some(app) = app() {
            app.post(WindowInput::Escape);
        }
        self.refresh_all();
        true
    }

    /// A button of a failure band: the controller sends what it asks for.
    pub fn press_band(self: Pin<&mut Self>, band: i32, button: i32) {
        if let (Some(app), Ok(band), Ok(button)) =
            (app(), usize::try_from(band), usize::try_from(button))
        {
            app.press_band(band, button);
        }
        self.refresh_all();
    }

    pub fn relaunch(self: Pin<&mut Self>) {
        if let Some(app) = app() {
            app.post(WindowInput::Submit(
                tessera_ui::preferences::PreferencesChange::Relaunch,
            ));
        }
        self.refresh_all();
    }

    pub fn row_of_anchor(&self, anchor: &QString) -> i32 {
        let anchor = String::from(anchor);
        self.tree
            .as_ref()
            .and_then(|tree| {
                tessera_ui::toolkit::component::settings::settings_anchor(tree, &anchor)
            })
            .and_then(|node| self.rows.iter().position(|row| row.node == node.id))
            .and_then(|row| i32::try_from(row).ok())
            .unwrap_or(-1)
    }

    /// The edit the reader made to the row `row`, as the tree declares it.
    fn edited(self: Pin<&mut Self>, row: i32, edit: Edit) {
        let Some(control) = usize::try_from(row)
            .ok()
            .and_then(|row| self.rows.get(row))
            .and_then(|row| row.control.clone())
        else {
            return;
        };
        self.send(control, edit);
    }

    /// Hands `edit` to the controller, which decides the change; the views read the rows
    /// again.
    fn send(self: Pin<&mut Self>, node: NodeId, edit: Edit) {
        if let Some(app) = app() {
            app.post(WindowInput::Edit(node, edit));
        }
        self.refresh_all();
    }

    /// The page the controller shows changed: the rows are read again. A page of the same
    /// shape (the same kind at each row, so each delegate stays right) tells the views its values
    /// changed; another shape resets the model.
    fn refresh_all(mut self: Pin<&mut Self>) {
        let (tree, rows) = shown_rows();
        let mut sources = std::collections::HashMap::new();
        if let (Some(tree), Some(app)) = (&tree, app()) {
            let localizer = app.localizer();
            let drawn = Rc::new(app.drawn());
            for row in &rows {
                if let Some(node) = tree.get(&row.node) {
                    for picture in std::iter::once(node).chain(&node.children) {
                        if let Some(source) = crate::preferences::pictures::sources::source_for(
                            picture,
                            Rc::clone(&drawn),
                            &localizer,
                        ) {
                            sources.insert(picture.id.to_string(), source);
                        }
                    }
                }
            }
        }
        self.as_mut().rust_mut().picture_scope.replace(sources);
        if rows.len() == self.rows.len()
            && rows
                .iter()
                .zip(&self.rows)
                .all(|(new, old)| new.kind == old.kind)
        {
            {
                let mut model = self.as_mut().rust_mut();
                model.tree = tree;
                model.rows = rows;
            }
            if let Some(last) = self.rows.len().checked_sub(1) {
                let parent = QModelIndex::default();
                let first = self.index(0, 0, &parent);
                let last = self.index(i32::try_from(last).unwrap_or(i32::MAX), 0, &parent);
                self.as_mut()
                    .data_changed(&first, &last, &cxx_qt_lib::QVector::<i32>::default());
            }
        } else {
            // SAFETY: `rows_begin_reset_model` is paired with `rows_end_reset_model` below.
            unsafe { self.as_mut().rows_begin_reset_model() };
            {
                let mut model = self.as_mut().rust_mut();
                model.tree = tree;
                model.rows = rows;
            }
            // SAFETY: closes the reset begun above.
            unsafe { self.as_mut().rows_end_reset_model() };
        }
        let count = i32::try_from(self.rows.len()).unwrap_or(i32::MAX);
        self.as_mut().set_count(count);
        self.sync_page();
    }

    /// The head of the page, the drawn values and the notices the controller holds now.
    fn sync_page(mut self: Pin<&mut Self>) {
        let Some(app) = app() else {
            return;
        };
        let drawn = crate::peers::json::drawn_json(&app.drawn());
        let (title, description, window_title) = app.page_head();
        let feedback = app.feedback();
        let bands: serde_json::Value = feedback
            .bands
            .iter()
            .map(|band| {
                let buttons = tessera_ui::preferences::page_composition::failure_actions(&band.buttons).iter().enumerate().map(|(index, button)| {
                    serde_json::json!({ "label": button.label, "enabled": button.enabled, "prominent": button.prominent, "visible": tessera_ui::preferences::page_composition::failure_action_visible(index, &button.label) })
                });
                serde_json::json!({
                    "text": band.text,
                    "lines": band.lines,
                    "beforeDescription": band.before_description,
                    "symbolArt": band.symbol_art,
                    "buttons": buttons.collect::<Vec<_>>(),
                })
            })
            .collect();
        self.as_mut()
            .set_bands(QString::from(bands.to_string().as_str()));
        self.as_mut().set_drawn(QString::from(drawn.to_string()));
        self.as_mut()
            .set_header_title(QString::from(title.as_str()));
        self.as_mut()
            .set_window_title_name(QString::from(window_title.as_str()));
        self.as_mut()
            .set_description(QString::from(description.as_str()));
        self.as_mut().set_restart_pending(feedback.restart_pending);
    }
}

/// The tree of the page the controller shows and the rows it declares.
pub(crate) fn shown_rows() -> (Option<tessera_ui::toolkit::component::Tree>, Vec<PageRow>) {
    app().map_or_else(|| (None, Vec::new()), |app| app.shown_page_rows())
}
