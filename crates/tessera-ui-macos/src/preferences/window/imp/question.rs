// SPDX-License-Identifier: GPL-3.0-or-later
//! The question sheet, focus, the search field and the texts and lists the window shows again after a change.

use super::*;

impl App {
    /// Opens the question the controller holds as a sheet of the window.
    pub(super) fn open_question(&self) {
        self.question_open.set(true);
        let mtm = self.mtm();
        let tree = {
            let controller = self.controller.borrow();
            let Some(question) = controller.question() else {
                return;
            };
            let root = question.root().clone();
            let mut window = TreeNode::new(dialogs::window_id(), NodeKind::Group);
            window.children.push(root.clone());
            (
                root,
                Tree::new(window).expect("the question is nested under the window"),
            )
        };
        let (root, tree) = tree;
        let post = self.poster();
        let events: EventSink = Rc::new(move |event| {
            if let UiEvent::Control { node, input } = event {
                post(WindowInput::Edit(node, input));
            }
        });
        let factory = AppKitFactory::new(
            mtm,
            std::sync::Arc::new(tessera_ui::UnsupportedOpener),
            events,
        )
        .with_localizer(self.ctx.spoken());
        let mut body = Realizer::new(factory);
        let drawn = (self.host.snapshot)().drawn;
        body.realize(&tree, &drawn, &self.ctx.spoken(), Placement::Containers)
            .expect("the containers of AppKit need no frame");
        let Some(sheet) = sheet_of(&body) else {
            // Nothing to show: the question ends as if the reader had closed it.
            self.question_open.set(false);
            self.post(WindowInput::QuestionClosed);
            return;
        };
        let parent = self.with_prefs(|prefs| prefs.window.native().retain());
        // The peers of the last question stay until the next one replaces them: the press
        // that answered it is still running in one of them.
        *self.question.borrow_mut() = Some(body);
        let attached = dialogs::behavior(&root).is_some_and(|behavior| behavior.attached_to_owner);
        let layout = tessera_ui::toolkit::layout::sheet_layout(&root.layout, &drawn);
        crate::preferences::widgets::open_dialog(
            &sheet,
            parent.as_deref().filter(|_| attached),
            &layout,
        );
    }

    pub(super) fn close_question(&self) {
        self.question_open.set(false);
        let sheet = self.question.borrow().as_ref().and_then(sheet_of);
        if let Some(sheet) = sheet {
            if let Some(parent) = sheet.sheetParent() {
                parent.endSheet(&sheet);
            }
            sheet.orderOut(None);
        }
    }

    /// Moves the keyboard focus to the node `node`: a row of the sidebar, or a control of
    /// the page shown.
    pub(super) fn update_listing(prefs: &Prefs, words: &Localizer, listing: Listing) {
        prefs.sections.replace(listing.positions());
        let permission = words.text("ui-permissions-title");
        *prefs.heads.borrow_mut() = listing
            .sections
            .iter()
            .map(|section| section.heading.clone())
            .chain([permission.clone()])
            .collect();
        *prefs.titles.borrow_mut() = listing
            .sections
            .iter()
            .map(|section| section.title.clone())
            .chain([permission.clone()])
            .collect();
        *prefs.picker_titles.borrow_mut() = listing
            .sections
            .iter()
            .map(|section| section.picker.clone())
            .chain([permission])
            .collect();
        // The new names can be wider: the column is measured again for them.
        size_sidebar_column(&prefs.window, &prefs.sidebar, &listing.rows);
        prefs
            .sidebar
            .speak(&words.text("ui-preferences-title"), listing.rows);
        let shown = prefs.shown_index();
        if let Some(title) = prefs.titles.borrow().get(shown) {
            prefs.window.set_title(title);
        }
        if let Some(head) = prefs.heads.borrow().get(shown) {
            set_text(&prefs.head_title, head);
        }
        let sections = words.text("ui-nav-section");
        if let Some(picker) = &prefs.section_picker {
            crate::preferences::widgets::fill_popup(
                picker.view(),
                &prefs.picker_titles.borrow(),
                shown,
            );
            set_accessibility_label(picker.view(), &sections);
        }
        if let Some(label) = &prefs.picker_label {
            set_text(label, &sections);
        }
        prefs.sidebar.select_page(shown);
    }

    pub(super) fn focus(&self, node: &NodeId) {
        let nav_row = SectionId::all()
            .iter()
            .copied()
            .any(|section| nav::item_id(section) == *node)
            || *node == self.controller.borrow().shell().permission_nav_row();
        PREFS.with_borrow(|prefs| {
            let Some(prefs) = prefs else { return };
            if nav_row {
                if let Some(picker) = &prefs.section_picker {
                    focus_view(picker.view());
                } else {
                    focus_view(prefs.sidebar.table());
                }
                return;
            }
            let target = prefs
                .mounted
                .borrow()
                .as_ref()
                .and_then(|mounted| mounted.view.view(node));
            if let Some(target) = target {
                focus_view(&target);
            }
        });
    }

    pub(super) fn clear_search(&self) {
        self.with_prefs(|prefs| {
            prefs.search_state.borrow_mut().set_query("");
            prefs.search.field().setStringValue(&NSString::from_str(""));
            prefs
                .search
                .set_hint_visible(prefs.search_state.borrow().hint_visible());
            prefs.results.hide();
        });
    }

    /// The window speaks another language: the sidebar, the titles, the search, the
    /// organization strip, the permissions page and the page shown word themselves again,
    /// the window and its peers staying.
    pub(super) fn retext(&self) {
        let words = self.ctx.spoken();
        let model = (self.host.snapshot)();
        let listing = {
            let controller = self.controller.borrow();
            listing_of_model(controller.shell(), &model, &words)
        };
        self.with_prefs(|prefs| {
            Self::update_listing(prefs, &words, listing);
            prefs
                .search
                .field()
                .setPlaceholderString(Some(&NSString::from_str(
                    &words.text("ui-nav-search-placeholder"),
                )));
            *prefs.search_index.borrow_mut() =
                crate::preferences::pages::search_index(&words, &model);
            prefs.results.hide();
            prefs.follow_model(&words, &model);
            prefs.permission_page.speak(&words);
            refresh_permission_page(prefs);
        });
        // The page the controller reopened in the new language.
        self.render();
    }

    /// The sidebar lists the permissions page only while the shell does.
    pub(in crate::preferences::window) fn relist(&self) {
        let words = self.ctx.spoken();
        let model = (self.host.snapshot)();
        let listing = {
            let controller = self.controller.borrow();
            listing_of_model(controller.shell(), &model, &words)
        };
        self.with_prefs(|prefs| {
            size_sidebar_column(&prefs.window, &prefs.sidebar, &listing.rows);
            prefs
                .sidebar
                .speak(&words.text("ui-preferences-title"), listing.rows);
            prefs.sidebar.select_page(prefs.shown_index());
        });
    }

    /// What the poll read: the shell lists the permissions page or not, and the sidebar follows
    /// when the listing moved.
    pub(in crate::preferences::window) fn set_permission_listed(&self, listed: bool) {
        let was = self.permission_listed();
        self.run_task(Task::Listed(listed));
        if was != self.permission_listed() {
            self.relist();
        }
    }

    pub(in crate::preferences::window) fn permission_listed(&self) -> bool {
        self.controller.borrow().shell().permission_row().is_some()
    }
}
