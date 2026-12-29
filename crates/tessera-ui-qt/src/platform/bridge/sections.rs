// SPDX-License-Identifier: GPL-3.0-or-later
//! The `SectionsModel` methods of the Qt bridge, moved out of `bridge.rs` (cxx-qt accepts `impl qobject::X` outside the bridge module).

use super::*;
use crate::preferences::shell;
use cxx_qt::CxxQtType;
use tessera_ui::SectionId;
use tessera_ui::toolkit::component::Symbol;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::realize::{Placement, resolve_tree};

/// The pill a badge of `level` is drawn in, as the JSON `Sidebar.qml` reads; empty for none.
fn badge_look(
    drawn: &tessera_ui::toolkit::drawn::DrawnValues,
    level: Option<tessera_ui::toolkit::component::Level>,
    spoken: &str,
) -> String {
    level.map_or_else(String::new, |level| {
        let mut look = crate::peers::json::nav_badge_json(drawn, level);
        look["spoken"] = spoken.into();
        look.to_string()
    })
}

/// The nodes of the core's shell tree, which carry the marks of the sidebar.
fn shell_marks(drawn: &DrawnValues, localizer: &tessera_i18n::Localizer) -> Vec<ResolvedNode> {
    let tree = tessera_ui::preferences::pages::shell::shell(|_| true, SectionId::Application, None);
    resolve_tree(&tree, drawn, localizer, Placement::Containers, false).unwrap_or_default()
}

/// The published raster of the node of `marks` that carries `symbol`, as JSON; empty for none.
fn art_of(marks: &[ResolvedNode], symbol: Symbol) -> Option<crate::symbols::SymbolArt> {
    marks
        .iter()
        .find(|node| node.symbol == Some(symbol))
        .and_then(crate::symbols::publish)
}

impl qobject::SectionsModel {
    pub fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let Some(entry) = usize::try_from(index.row())
            .ok()
            .and_then(|row| self.entries.get(row))
        else {
            return QVariant::default();
        };
        let Some(role) = SectionRole::from_id(role) else {
            return QVariant::default();
        };
        match role {
            SectionRole::Group => variant(&entry.group),
            SectionRole::Title => variant(&entry.title),
            SectionRole::Choice => variant(&entry.choice),
            SectionRole::Subtitle => variant(&entry.subtitle),
            SectionRole::Icon => variant(&entry.icon),
            SectionRole::Section => QVariant::from(&entry.section),
            SectionRole::Anchor => variant(&entry.anchor),
            SectionRole::Panel => variant(&entry.panel),
            SectionRole::Description => variant(&entry.description),
            SectionRole::Badge => variant(&entry.badge),
            SectionRole::BadgeLook => variant(&entry.badge_look),
            SectionRole::SymbolArt => variant(
                &entry
                    .symbol_art
                    .as_ref()
                    .map(|art| serde_json::json!(art).to_string())
                    .unwrap_or_default(),
            ),
        }
    }

    pub fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        roles(&SectionRole::ALL.map(|role| (role.id(), role.name())))
    }

    pub fn row_count(&self, _parent: &QModelIndex) -> i32 {
        i32::try_from(self.entries.len()).unwrap_or(i32::MAX)
    }

    pub fn load(self: Pin<&mut Self>) {
        let entries = app()
            .map(|app| {
                let words = app.localizer();
                let drawn = app.drawn();
                let marks = shell_marks(&drawn, &words);
                shell::nav(&app.model(), &words)
                    .into_iter()
                    .enumerate()
                    .map(|(position, page)| Entry {
                        group: page.group,
                        title: page.title,
                        choice: page.choice,
                        subtitle: page.description,
                        icon: page.icon.to_owned(),
                        symbol_art: art_of(&marks, Symbol::Section(page.section)),
                        section: i32::try_from(position).unwrap_or(0),
                        anchor: String::new(),
                        panel: crate::preferences::navigation::panel_role(page.section).to_owned(),
                        description: String::new(),
                        badge: page.badge,
                        badge_look: badge_look(&drawn, page.badge_level, &page.badge_spoken),
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.replace(entries);
    }

    /// Re-reads the badges and the compact labels after a render, without resetting the
    /// model: a Pro change lands while search and selection stay where they are. A different
    /// row count (sections offered changed) falls back to a full load.
    pub fn refresh_nav(mut self: Pin<&mut Self>) {
        if self.rust().search_has_query {
            return;
        }
        let Some((fresh, drawn)) =
            app().map(|app| (shell::nav(&app.model(), &app.localizer()), app.drawn()))
        else {
            self.as_mut().load();
            return;
        };
        if fresh.len() != self.rust().entries.len() {
            self.as_mut().load();
            return;
        }
        {
            let mut model = self.as_mut().rust_mut();
            for (entry, page) in model.entries.iter_mut().zip(fresh.iter()) {
                entry.badge.clone_from(&page.badge);
                entry.badge_look = badge_look(&drawn, page.badge_level, &page.badge_spoken);
                entry.choice.clone_from(&page.choice);
            }
        }
        if let Some(last) = self.rust().entries.len().checked_sub(1) {
            let parent = QModelIndex::default();
            let first = self.index(0, 0, &parent);
            let last = self.index(i32::try_from(last).unwrap_or(i32::MAX), 0, &parent);
            self.as_mut()
                .data_changed(&first, &last, &cxx_qt_lib::QVector::<i32>::default());
        }
    }

    pub fn search_art(&self) -> QString {
        let art = app().and_then(|app| {
            let marks = shell_marks(&app.drawn(), &app.localizer());
            art_of(&marks, Symbol::Search)
        });
        let json = art
            .as_ref()
            .map(|art| serde_json::json!(art).to_string())
            .unwrap_or_default();
        *self.search_art.borrow_mut() = art;
        QString::from(&json)
    }

    pub fn search_label(&self) -> QString {
        app().map_or_else(QString::default, |app| {
            QString::from(&shell::search_texts(&app.model(), &app.localizer()).0)
        })
    }

    pub fn search_placeholder(&self) -> QString {
        app().map_or_else(QString::default, |app| {
            QString::from(&shell::search_texts(&app.model(), &app.localizer()).1)
        })
    }

    pub fn search(mut self: Pin<&mut Self>, query: &QString) {
        let query = String::from(query);
        self.as_mut().rust_mut().search.set_query(&query);
        let has_query = !self.rust().search.is_blank();
        let hint_visible = self.rust().search.hint_visible();
        self.as_mut().set_search_has_query(has_query);
        self.as_mut().set_search_hint_visible(hint_visible);

        let entries = if self.rust().search.is_blank() {
            Vec::new()
        } else {
            app()
                .map(|app| {
                    let words = app.localizer();
                    let sections = app.sections();
                    app.search(self.rust().search.query())
                        .into_iter()
                        .map(|hit| {
                            // The row shows the section's name; "In <section>" is only what a
                            // screen reader is told, and the core words it.
                            let description =
                                tessera_ui::preferences::navigation::navigation_result_label(
                                    &words,
                                    hit.section,
                                );
                            Entry {
                                group: String::new(),
                                subtitle: hit.section_title,
                                description,
                                title: hit.label.clone(),
                                choice: hit.label,
                                icon: String::new(),
                                symbol_art: None,
                                section: i32::try_from(hit.page).unwrap_or(0),
                                anchor: hit.anchor,
                                panel: sections
                                    .get(hit.page)
                                    .map_or("", |section| {
                                        crate::preferences::navigation::panel_role(*section)
                                    })
                                    .to_owned(),
                                badge: String::new(),
                                badge_look: String::new(),
                            }
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        self.replace(entries);
    }

    pub fn escape(mut self: Pin<&mut Self>) -> bool {
        let answer = self.as_mut().rust_mut().search.on_escape();
        let cleared = answer != tessera_ui::preferences::pages::state::Escape::Pass;
        if cleared {
            let has_query = !self.rust().search.is_blank();
            let hint_visible = self.rust().search.hint_visible();
            self.as_mut().set_search_has_query(has_query);
            self.as_mut().set_search_hint_visible(hint_visible);
            self.replace(Vec::new());
        }
        cleared
    }

    pub fn answer_to_open(&self, marked: i32) -> i32 {
        tessera_ui::preferences::navigation::result_index_to_open(
            self.rust().entries.len(),
            usize::try_from(marked).ok(),
        )
        .and_then(|index| i32::try_from(index).ok())
        .unwrap_or(-1)
    }

    pub fn step_answer(&self, marked: i32, forward: bool) -> i32 {
        let count = i32::try_from(self.rust().entries.len()).unwrap_or(i32::MAX);
        tessera_ui::preferences::navigation::SearchPresentation::step(marked, count, forward)
    }

    pub fn search_text(&self) -> QString {
        QString::from(self.search.query())
    }

    fn replace(mut self: Pin<&mut Self>, entries: Vec<Entry>) {
        // SAFETY: `begin_reset_model` is paired with `end_reset_model` below.
        unsafe { self.as_mut().begin_reset_model() };
        let count = i32::try_from(entries.len()).unwrap_or(i32::MAX);
        self.as_mut().rust_mut().entries = entries;
        // SAFETY: closes the reset begun above.
        unsafe { self.as_mut().end_reset_model() };
        self.set_count(count);
    }
}
