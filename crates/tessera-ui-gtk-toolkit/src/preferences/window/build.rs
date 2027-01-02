// SPDX-License-Identifier: GPL-3.0-or-later
//! Building the window: its widgets, render passes, the form, focus and texts, and dropping the UI.

use super::*;

impl App {
    /// Builds the native window with `look`, presents it and keeps it. `height` is the height
    /// the reader left a window this one replaces at.
    pub(super) fn build_window(&self, look: &dyn GtkLook, height: Option<i32>) {
        crate::platform::ensure_icon_resources();
        let model = (self.session.snapshot_provider)();
        let localizer = self.session.spoken();
        let drawn = model.drawn;
        let post = self.poster();
        let initial = self.controller.borrow().shown();

        let stack = gtk4::Stack::builder()
            .transition_type(gtk4::StackTransitionType::Crossfade)
            .hexpand(true)
            .vexpand(true)
            .build();
        follow_motion(&stack);
        let app = page_application();
        let views: Vec<(SectionId, Rc<PageView>)> = SectionId::all()
            .iter()
            .map(|&section| {
                let view = PageView::new(look, &app, &self.session, &post, section);
                stack.add_titled(
                    &view.widget(),
                    Some(section.id()),
                    &section.title(&localizer),
                );
                (section, view)
            })
            .collect();
        stack.set_visible_child_name(initial.id());
        // A page the stack is moved to from outside (the chrome's selector, a test) is the reader
        // picking that section: the controller decides, and the stack follows what it shows.
        stack.connect_visible_child_name_notify({
            let me = self.me.clone();
            move |stack| {
                let Some(section) = stack
                    .visible_child_name()
                    .and_then(|name| SectionId::from_id(&name))
                else {
                    return;
                };
                if let Some(app) = me.upgrade()
                    && app.shown() != section
                {
                    app.post(WindowInput::SectionPicked(section));
                }
            }
        });

        let header = PageHeader::build(initial, &localizer);
        let shell = Rc::new(NavigationShell::build_for(
            Rc::clone(&localizer),
            build_search_index(&localizer).offered(&model),
            initial,
            {
                let post = Rc::clone(&post);
                move |section| post(WindowInput::SectionPicked(section))
            },
            {
                let post = Rc::clone(&post);
                let me = self.me.clone();
                move |entry| {
                    post(WindowInput::SearchHit {
                        section: entry.section,
                        anchor: entry.anchor.clone(),
                    });
                    // A control of the window header (the organization switch) is outside the
                    // page: the search still hands the focus to it.
                    if let Some(ui) = me.upgrade().and_then(|app| app.ui())
                        && let Some(page) = ui.shown_view().map(|view| view.widget())
                        && focus::find_anchor(&page, &entry.anchor).is_none()
                        && let Some(root) = ui.stack.root()
                        && let Some(widget) = focus::find_anchor(&root.upcast(), &entry.anchor)
                    {
                        widget.grab_focus();
                    }
                }
            },
            look.design(),
        ));
        shell.search.connect_search_changed({
            let post = Rc::clone(&post);
            move |entry| post(WindowInput::Search(entry.text().to_string()))
        });
        shell.offer_only(|section| section.offered(&model));
        shell.set_badges(&localizer, &section_badges(&model));

        let followers: Rc<RefCell<Vec<Observer>>> = Rc::default();
        let fitters: Rc<RefCell<Vec<Fitter>>> = Rc::default();
        let tiling = TilingState {
            pause_reason: model.pause_reason(),
            waiting_for_answer: {
                let me = self.me.clone();
                Rc::new(move || {
                    me.upgrade()
                        .is_some_and(|app| (app.session.snapshot_provider)().welcome.is_some())
                })
            },
            integration_reason: {
                let me = self.me.clone();
                Rc::new(move || {
                    me.upgrade().and_then(|app| {
                        (app.session.snapshot_provider)().debug.integration_reason()
                    })
                })
            },
            enabled: model.tiling_enabled,
            // The way the tray and the shortcut run it: the command, no preference written.
            toggle: {
                let me = self.me.clone();
                let anchor = stack.clone().upcast::<gtk4::Widget>();
                Rc::new(move |_| {
                    run_command_action(&anchor, tessera_core::actions::ids::TOGGLE_TILING);
                    if let Some(app) = me.upgrade() {
                        app.post(WindowInput::ModelChanged);
                    }
                })
            },
            follow: {
                let followers = Rc::clone(&followers);
                Rc::new(move |observer| followers.borrow_mut().push(observer))
            },
            narrow: {
                let fitters = Rc::clone(&fitters);
                let me = self.me.clone();
                Rc::new(move |fitter| {
                    fitter(me.upgrade().is_some_and(|app| app.narrow.get()));
                    fitters.borrow_mut().push(fitter);
                })
            },
        };
        let chrome_window = look.chrome().build(
            &self.app,
            ChromeParts {
                title: localizer.text("ui-preferences-title"),
                localizer: Rc::clone(&localizer),
                size: (
                    px(WindowSpec::PREFERENCES.width()),
                    height.unwrap_or_else(|| px(WindowSpec::PREFERENCES.height())),
                ),
                modal: false,
                forward: true,
                navigation: shell.root.clone().upcast(),
                search: shell.search_bar.clone().upcast(),
                section_header: header.container.clone().upcast(),
                section_title: header.title.clone(),
                body: stack.clone().upcast(),
                tiling: Some(tiling),
                report_width: header.report_width({
                    let post = Rc::clone(&post);
                    Rc::new(move |width| post(WindowInput::Width(width)))
                }),
                drawn,
            },
        );
        let window = chrome_window.window;
        super::super::style::install(
            &window,
            &drawn,
            tessera_ui::color_scheme::SchemeChoice::from(model.general.theme),
        );
        // The toast floats over the sections; the window owns it.
        let toasts = Toasts::install(&self.app, look, &stack, &self.session, &post);
        window.add_controller(search_shortcut(&window, &shell));
        window.add_controller(escape_key(
            &window,
            &post,
            toasts.as_ref().map(Rc::downgrade),
        ));
        window.connect_close_request({
            let me = self.me.clone();
            move |window| {
                window.set_visible(false);
                if let Some(app) = me.upgrade() {
                    app.cancel_timers();
                    if let Some(ui) = app.ui() {
                        ui.question.close();
                    }
                    app.post(WindowInput::Closed);
                }
                glib::Propagation::Stop
            }
        });
        window.connect_destroy({
            let me = self.me.clone();
            move |window| {
                if let Some(app) = me.upgrade() {
                    app.destroyed(window);
                }
            }
        });
        let ui = Rc::new(Ui {
            window: window.downgrade(),
            stack,
            views,
            shell,
            header,
            toasts,
            question: Question::new(look, &self.app, &self.session, &post),
            focus_chrome: chrome_window.focus_navigation,
            followers,
            fitters,
            tick: RefCell::default(),
            shown: Cell::new(None),
        });
        // A window that was narrow before it was built again stays so until the width says.
        ui.show_form(self.narrow.get());
        let me = self.me.clone();
        *ui.tick.borrow_mut() = Some(glib::timeout_add_local(
            tessera_ui::application::FOLLOW_REFRESH,
            move || {
                me.upgrade()
                    .map_or(glib::ControlFlow::Break, |app| app.tick())
            },
        ));
        *self.ui.borrow_mut() = Some(ui);
        if let Some(app) = self.me.upgrade() {
            APPS.with_borrow_mut(|apps| apps.push((window.downgrade(), app)));
        }
    }

    /// Brings the peers of the page shown to the tree the controller's page declares now.
    pub(super) fn render(&self) {
        let Some(ui) = self.ui() else { return };
        {
            let controller = self.controller.borrow();
            if let (Some(view), Some(page)) = (ui.shown_view(), controller.page()) {
                let _ =
                    view.render_page(page, controller.finished_page().expect("the page is open"));
                if let Some(toast) = controller.page_toast_id()
                    && let Some(action) = page
                        .tree()
                        .nodes()
                        .find(|n| n.kind == tessera_ui::toolkit::component::NodeKind::Toast)
                        .and_then(|t| t.children.first())
                    && let Some(widget) = view.native(&action.id)
                {
                    let send = self.poster();
                    super::super::toast::watch_action(
                        &widget,
                        Rc::new(move |held| send(WindowInput::PageToastHeld { toast, held })),
                    );
                }
            }
            if let Some(tree) = controller.question() {
                ui.question.follow(tree);
            }
        }
        self.follow_model(&ui);
    }

    /// The parts of the window that show the session follow it: the badges and accessible names
    /// of the sections, the compact selector labels, and the organization switch of the header.
    pub(super) fn follow_model(&self, ui: &Ui) {
        let model = (self.session.snapshot_provider)();
        ui.shell.follow_model(&self.session.spoken(), &model);
        let badges = section_badges(&model);
        ui.shell.set_badges(&self.session.spoken(), &badges);
        if let Some(window) = ui.window()
            && let Some(selector) = Self::compact_selector(&window)
        {
            refresh_section_selector(&selector, &ui.shell.list);
        }
        let followers: Vec<Observer> = ui.followers.take();
        let kept: Vec<Observer> = followers
            .into_iter()
            .filter(|follow| follow(model.tiling_enabled, model.pause_reason()))
            .collect();
        ui.followers.borrow_mut().extend(kept);
    }

    /// The compact section selector under `window`, if the chrome built one.
    fn compact_selector(window: &gtk4::ApplicationWindow) -> Option<gtk4::DropDown> {
        let mut stack = vec![window.clone().upcast::<gtk4::Widget>()];
        while let Some(widget) = stack.pop() {
            if widget.widget_name() == COMPACT_SELECTOR_NAME
                && let Some(selector) = widget.downcast_ref::<gtk4::DropDown>()
            {
                return Some(selector.clone());
            }
            let mut child = widget.first_child();
            while let Some(next) = child {
                stack.push(next.clone());
                child = next.next_sibling();
            }
        }
        None
    }

    /// The window is laid out in its narrow or wide form.
    pub(super) fn form(&self, narrow: bool) {
        self.narrow.set(narrow);
        let Some(ui) = self.ui() else { return };
        ui.show_form(narrow);
        for fit in ui.fitters.borrow().iter() {
            fit(narrow);
        }
    }

    /// Moves the keyboard focus to the node `node`: a row of the sidebar, or a control of the
    /// page shown.
    pub(super) fn focus(&self, node: &NodeId) {
        let Some(ui) = self.ui() else { return };
        if SectionId::all()
            .iter()
            .copied()
            .any(|section| nav_item_id(section) == *node)
        {
            if !(ui.focus_chrome)() {
                ui.shell.focus_active();
            }
            return;
        }
        let Some(view) = ui.shown_view() else { return };
        if let Some(widget) = view.control(node).or_else(|| view.native(node)) {
            focus::focus_widget(&view.widget(), &widget);
        }
    }

    /// The window speaks another language: it is built again with the look it has, on the page
    /// it shows and at the size the reader gave it. A window with no look to build from is
    /// retexted where it stands.
    pub(super) fn retext(&self) {
        let Some(look) = self.look.borrow().clone() else {
            self.render();
            return;
        };
        let Some(window) = self.window() else { return };
        // The new window adds its own chrome to the height it is given.
        let height = crate::preferences::chrome::asked_height(&window);
        let carried = self.controller.borrow().carried();
        self.drop_ui();
        self.build_window(&*look, Some(height));
        self.show(carried.section);
        if let Some(ui) = self.ui() {
            if !carried.search.is_empty() {
                ui.shell.search.set_text(&carried.search);
            }
            if carried.focus.is_none() && !(ui.focus_chrome)() {
                ui.shell.focus_active();
            }
        }
    }

    /// The window goes with what hangs on it. A window the reader closed is no longer open to
    /// the controller, which hears of one destroyed from outside.
    pub(super) fn drop_ui(&self) {
        let Some(ui) = self.ui.take() else { return };
        self.cancel_timers();
        if let Some(tick) = ui.tick.take() {
            tick.remove();
        }
        ui.question.close();
        if let Some(window) = ui.window() {
            window.destroy();
        }
    }
}

fn follow_motion(stack: &gtk4::Stack) {
    fn update(stack: &gtk4::Stack) {
        use crate::preferences::pictures::picture::are_animations_enabled;
        stack.set_transition_duration(if are_animations_enabled() {
            GnomeHig.metric(Measure::PageFadeMillis)
        } else {
            0
        });
    }
    update(stack);
    let Some(settings) = gtk4::Settings::default() else {
        return;
    };
    let mut listeners = Vec::new();
    for property in ["gtk-enable-animations", "gtk-interface-reduced-motion"] {
        if settings.find_property(property).is_some() {
            let weak = stack.downgrade();
            listeners.push(settings.connect_notify_local(Some(property), move |_, _| {
                if let Some(stack) = weak.upgrade() {
                    update(&stack);
                }
            }));
        }
    }
    let listeners = std::cell::RefCell::new(listeners);
    stack.connect_destroy(move |_| {
        for listener in listeners.take() {
            settings.disconnect(listener);
        }
    });
}
