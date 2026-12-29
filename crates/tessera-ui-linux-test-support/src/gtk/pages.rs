// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared fixtures for the preferences window tests: an open window per locale, accessible-name
//! checks, and the finders and actions of the window's own parts (sidebar, section stack,
//! search, rule editor, retry line).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::extension::SectionContribution;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::rules::page_id;
use tessera_ui::preferences::{
    OpenWindowRow, OpenWindows, WindowPlacement, WorkspaceAssignmentRow, WorkspaceLayoutRow,
};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook, PreferencesServices};
use tessera_ui_gtk_toolkit::present_preferences_with_services;

use super::audit::control_names;
use super::{
    ancestors, cards, children, collect_labels, find_named, find_typed, find_widget, settle,
    settle_page_layout, walk,
};

/// The boxes of the modifiers of the Shortcuts page, as the tree names them
/// (`shortcuts.modifier-group.<group>.<key>`): the page declares the groups and the keys it
/// shows, the test reads them.
fn modifier_boxes(root: &gtk4::Widget) -> Vec<String> {
    let prefix = "shortcuts.modifier-group.";
    let mut boxes: Vec<String> = widgets_under(root)
        .into_iter()
        .map(|widget| widget.widget_name().to_string())
        .filter(|name| {
            name.strip_prefix(prefix)
                .is_some_and(|rest| rest.split('.').count() == 2)
        })
        .collect();
    boxes.sort();
    boxes
}

/// Every widget under `root`, depth first, including `root` itself.
pub fn widgets_under(root: &gtk4::Widget) -> Vec<gtk4::Widget> {
    let mut found = Vec::new();
    walk(root, &mut |widget| found.push(widget.clone()));
    found
}

/// The name a node of the Rules page carries when the core gives it no anchor: the id of the
/// node, `path` being the ids under the page.
pub fn rules_node(path: &[&'static str]) -> String {
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    if path == ["new"] {
        return tessera_ui::preferences::pages::rules::new_id(&page_id(&content)).to_string();
    }
    path.iter()
        .fold(page_id(&content), |id, part| id.child(part))
        .to_string()
}

/// The name of the button of the warnings group of the About page that opens the Shortcuts
/// page: the id of its node, which the core gives no anchor.
pub fn open_shortcuts_node() -> String {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
        .keyed("page", SectionId::About.id())
        .keyed("group", "warnings")
        .child("card")
        .keyed("row", "conflicts")
        .child("open-shortcuts")
        .to_string()
}

/// The rows of the lists of the Rules page under `root`, the exceptions first, then the area
/// rules: the widgets named by the id of a row node.
pub fn rule_rows(root: &gtk4::Widget) -> Vec<gtk4::Widget> {
    ["exceptions", "areas"]
        .into_iter()
        .flat_map(|list| {
            let prefix = format!("{}/row:", rules_node(&[list, "list"]));
            widgets_under(root).into_iter().filter(move |widget| {
                widget
                    .widget_name()
                    .strip_prefix(&prefix)
                    .is_some_and(|key| !key.contains('/'))
            })
        })
        .collect()
}

/// The control `key` of the rule row `row` (`enabled`, `move-earlier`, `edit`, ...).
pub fn rule_row_control(root: &gtk4::Widget, row: &gtk4::Widget, key: &str) -> gtk4::Widget {
    let grouped = format!("{}/controls/{key}", row.widget_name());
    let direct = format!("{}/{key}", row.widget_name());
    find_named(root, &grouped)
        .or_else(|| find_named(root, &direct))
        .unwrap_or_else(|| panic!("no control named {grouped}"))
}

/// A registered, never-exported test application with a process-unique id: a closed window's
/// application unexports from the session bus only once GTK finalizes it, so reopening the same
/// id at once fails with "an object is already exported". Needs a display.
pub fn application(id: impl AsRef<str>) -> gtk4::Application {
    static OPENED: AtomicUsize = AtomicUsize::new(0);
    gtk4::init().expect("GTK display is available");
    if std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|desktop| {
        desktop
            .split(':')
            .any(|name| name.eq_ignore_ascii_case("xfce"))
    }) && gtk4::gdk::Display::default()
        .is_some_and(|display| display.is::<gdk4_x11::X11Display>())
    {
        super::x11::require_free_keyboard(id.as_ref(), None);
    }
    let app = gtk4::Application::builder()
        .application_id(format!(
            "{}.n{}",
            id.as_ref(),
            OPENED.fetch_add(1, Ordering::Relaxed)
        ))
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk4::gio::Cancellable>)
        .expect("the test application registers");
    app
}

/// One change a test applies to the model before the window opens.
type ModelEdit = Box<dyn Fn(&mut PreferencesModel)>;

/// How a preferences window of a test is opened; see [`OpenPreferences::builder`].
pub struct PreferencesBuilder {
    look: Rc<dyn GtkLook>,
    id: String,
    locale: Option<&'static str>,
    edits: Vec<ModelEdit>,
    refusing: Option<ChangeFailure>,
    size: Option<(i32, i32)>,
    open_windows: Option<OpenWindows>,
    sections: Vec<std::sync::Arc<dyn SectionContribution>>,
}

impl PreferencesBuilder {
    /// The application id of the window, unique per open.
    #[must_use]
    pub fn id(mut self, id: &str) -> Self {
        self.id = format!("app.tesseratiling.test.preferences.{id}");
        self
    }

    /// Draws the window in `locale`: the model it opens with is built for that language.
    #[must_use]
    pub fn locale(mut self, locale: &'static str) -> Self {
        self.locale = Some(locale);
        self
    }

    /// Shapes the model the window opens with, after the defaults and earlier edits.
    #[must_use]
    pub fn model(mut self, edit: impl Fn(&mut PreferencesModel) + 'static) -> Self {
        self.edits.push(Box::new(edit));
        self
    }

    /// Makes every edit fail with `failure` instead of being accepted.
    #[must_use]
    pub fn refusing(mut self, failure: ChangeFailure) -> Self {
        self.refusing = Some(failure);
        self
    }

    /// Opens the window at `width` x `height`.
    #[must_use]
    pub fn size(mut self, width: i32, height: i32) -> Self {
        self.size = Some((width, height));
        self
    }

    /// The windows the session lists to the window.
    #[must_use]
    pub fn open_windows(mut self, windows: OpenWindows) -> Self {
        self.open_windows = Some(windows);
        self
    }

    /// Adds the pages of the sections `sections` contribute to the window.
    #[must_use]
    pub fn sections(mut self, sections: Vec<std::sync::Arc<dyn SectionContribution>>) -> Self {
        self.sections = sections;
        self
    }

    /// Presents the window and settles the main loop.
    pub fn open(self) -> OpenPreferences {
        // The window is worded from its model, so windows in two languages can be open at once.
        let app = application(&self.id);
        let localizer = Localizer::with_locale(self.locale.unwrap_or("en"));
        let mut model = PreferencesModel::from_config(Settings::default(), &localizer);
        // Every Pro control is drawn unless a test asks for another access.
        model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
            .into_iter()
            .collect();
        for edit in &self.edits {
            edit(&mut model);
        }
        let changes = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&changes);
        let refusing = self.refusing;
        // The session is the source of truth: an accepted change is written into the model the
        // window reads again, so the rows that depend on it follow it.
        let model = Rc::new(RefCell::new(model));
        let opened_with = model.borrow().clone();
        let session = Rc::clone(&model);
        let saved = Rc::clone(&model);
        let mut services = PreferencesServices::new(
            Rc::new(move || model.borrow().clone()),
            Rc::new(move |change| {
                sink.borrow_mut().push(change.clone());
                if let Some(failure) = refusing.clone() {
                    return Err(failure);
                }
                write_confirmed(&mut saved.borrow_mut(), &change);
                Ok(())
            }),
        );
        if let Some(windows) = self.open_windows {
            services = services.with_open_windows(Rc::new(move || windows.clone()));
        }
        services = services.with_sections(self.sections);
        let window = present_preferences_with_services(&app, self.look.as_ref(), &services);
        if let Some((width, height)) = self.size {
            window.set_default_size(width, height);
            // Held like the fixed width: a width under it stands for a monitor that narrow.
            tessera_ui_gtk_toolkit::preferences::hold_width(&window, width);
        }
        window.present();
        settle();

        OpenPreferences {
            app,
            window,
            changes,
            model: opened_with,
            session,
        }
    }
}

/// What the session writes into its model for the changes of the Appearance margins; any other
/// change leaves the model as it is.
fn write_confirmed(model: &mut PreferencesModel, change: &PreferencesChange) {
    use PreferencesChange as C;
    let general = &mut model.general;
    match change {
        C::SetWindowMargins(on) => general.window_margins = *on,
        C::SetSmartWindowMargins(on) => general.smart_window_margins = *on,
        C::SetIgnoreMenuBar(on) => general.ignore_menu_bar = *on,
        C::SetDisablePaddingOnBuiltinDisplay(on) => {
            general.disable_padding_on_builtin_display = *on
        }
        C::SetMargins(margins) => {
            general.window_margins = margins.top > 0;
            general.window_margin_size = margins.top;
        }
        C::SetPadding(all) => general.screen_padding = tessera_ui::uniform_margins(true, *all),
        C::SetPaddingSides {
            top,
            right,
            bottom,
            left,
        } => {
            general.screen_padding = tessera_ui::preferences::Margins {
                top: *top,
                right: *right,
                bottom: *bottom,
                left: *left,
            };
        }
        _ => {}
    }
}

/// The open preferences window of a test, destroyed when the handle drops.
pub struct OpenPreferences {
    pub app: gtk4::Application,
    pub window: gtk4::ApplicationWindow,
    /// Every edit the window reported, in order, whether it was accepted or refused.
    pub changes: Rc<RefCell<Vec<PreferencesChange>>>,
    /// The model the window opened with: the rules the Rules page lists come from it.
    pub model: PreferencesModel,
    /// The model the session holds now: what the window reads on its next snapshot.
    pub session: Rc<RefCell<PreferencesModel>>,
}

impl Drop for OpenPreferences {
    fn drop(&mut self) {
        // A test that destroyed the window itself has already left the application's list.
        if self
            .app
            .windows()
            .contains(self.window.upcast_ref::<gtk4::Window>())
        {
            self.window.destroy();
        }
    }
}

impl OpenPreferences {
    /// The window of `look` in English with default settings; shape it with the builder methods.
    pub fn builder(look: Rc<dyn GtkLook>) -> PreferencesBuilder {
        PreferencesBuilder {
            look,
            id: "app.tesseratiling.test.preferences".into(),
            locale: None,
            edits: Vec::new(),
            refusing: None,
            size: None,
            open_windows: None,
            sections: Vec::new(),
        }
    }

    /// The window drawn with `PlainLook` in `locale`, with two workspace layouts and one
    /// workspace assignment so the per-workspace pages have rows.
    pub fn open(id: &str, locale: &'static str) -> Self {
        Self::builder(Rc::new(PlainLook))
            .id(&format!("gtkPages.{id}.{}", locale.replace('-', "_")))
            .locale(locale)
            .model(|model| {
                model.per_workspace_layouts = true;
                model.workspace_layout_rows = vec![
                    WorkspaceLayoutRow {
                        workspace: 0,
                        name: "1".into(),
                        layout: LayoutId::Tall,
                    },
                    WorkspaceLayoutRow {
                        workspace: 1,
                        name: "2".into(),
                        layout: LayoutId::Wide,
                    },
                ];
                model.workspace_assignment_rows = vec![WorkspaceAssignmentRow {
                    enabled: true,
                    id: "Terminal".into(),
                    window_titles: vec!["shell".into()],
                    destination: tessera_core::rules::RuleDestination::named(
                        tessera_core::model::WorkspaceId::new(0),
                    ),
                }];
            })
            .open()
    }

    /// The page hosting `section` in the preferences window stack, shown first: the window
    /// builds a page only when it is shown.
    pub fn page(&self, section: SectionId) -> gtk4::Widget {
        tessera_ui_gtk_toolkit::preferences::show_section(&self.window, section);
        // Under mutter a new page could stay at 0 x 0 below an allocated stack until the next
        // frame; raising the window has the compositor paint it, so GTK lays the page out.
        self.window.present();
        settle();
        section_stack(self.window.upcast_ref())
            .child_by_name(section.id())
            .unwrap_or_else(|| panic!("missing page for {section:?}"))
    }
}

/// The pages the redesign added or rebuilt.
pub const NEW_PAGES: [SectionId; 5] = [
    SectionId::Session,
    SectionId::Rules,
    SectionId::Layouts,
    SectionId::Shortcuts,
    SectionId::About,
];

fn placed(app: &str, window: u64, area: u32) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: app.to_lowercase(),
        title: Some(format!("{app} window")),
        placement: Some(WindowPlacement {
            output: None,
            state: tessera_ui::preferences::PlacementState::Tiled,
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
        }),
        workspace: Some(area),
    }
}

/// The window of `look` with something on every new page: three areas on two monitors with
/// windows in them, a floating rule and three area rules (so the order buttons show).
pub fn new_pages(look: Rc<dyn GtkLook>) -> PreferencesBuilder {
    OpenPreferences::builder(look)
        .open_windows(OpenWindows::Listed(vec![
            placed("Firefox", 1, 0),
            placed("Mail", 2, 0),
            placed("Calc", 3, 1),
        ]))
        .model(|model| {
            model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()];
            model.workspace_layout_rows = (0..3)
                .map(|workspace| WorkspaceLayoutRow {
                    workspace,
                    name: format!("{}", workspace + 1),
                    layout: LayoutId::Tall,
                })
                .collect();
            model.floating.applications = vec![tessera_settings::FloatingBundle {
                bundle_id: "firefox".to_owned(),
                window_titles: Vec::new(),
                enabled: true,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            }];
            model.workspace_assignment_rows = [("slack", 1), ("mail", 0), ("editor", 1)]
                .into_iter()
                .map(|(id, workspace)| WorkspaceAssignmentRow {
                    enabled: true,
                    id: id.to_owned(),
                    window_titles: Vec::new(),
                    destination: tessera_core::rules::RuleDestination::named(
                        tessera_core::model::WorkspaceId::new(workspace),
                    ),
                })
                .collect();
        })
}

/// Shows `section` (Shortcuts with the filter on "All") and returns what is cut on it at the
/// window's width: a shown label that is ellipsized (one whose tooltip carries the whole text
/// gives way by design), a scrolled window that scrolls sideways, or a page that asks for more
/// width than it is given.
pub fn cut_on_page(open: &OpenPreferences, section: SectionId) -> Vec<String> {
    let slug = section.id();
    section_stack(open.window.upcast_ref()).set_visible_child_name(slug);
    let page = open.page(section);
    if section == SectionId::Shortcuts {
        find_named(&page, "shortcuts.filter.choice.all")
            .and_downcast::<gtk4::ToggleButton>()
            .expect("the Shortcuts page offers the filter \"All\"")
            .set_active(true);
    }
    settle_page_layout();
    super::wait_until(|| page.is_mapped() && page.width() > 0); // A busy display allocates late.
    let mut cut = Vec::new();
    let mut labels = Vec::new();
    collect_labels(&page, &mut labels);
    for label in labels {
        let text = label.text();
        if label.is_mapped()
            && !text.is_empty()
            && label.tooltip_text().as_deref() != Some(text.as_str())
            && label.layout().is_ellipsized()
        {
            cut.push(format!("{slug}: '{text}' is ellipsized"));
        }
    }
    walk(open.window.upcast_ref(), &mut |widget| {
        if let Some(scroller) = widget.downcast_ref::<gtk4::ScrolledWindow>()
            && scroller.is_mapped()
        {
            let across = scroller.hadjustment();
            if across.upper() > across.page_size() + 1.0 {
                cut.push(format!(
                    "{slug}: {} scrolls sideways ({} px of content in {} px)",
                    widget.widget_name(),
                    across.upper(),
                    across.page_size()
                ));
            }
        }
    });
    let (minimum, _, _, _) = page.measure(gtk4::Orientation::Horizontal, -1);
    if minimum > page.width() {
        cut.push(format!(
            "{slug}: the page needs {minimum} px, it is given {}",
            page.width()
        ));
    }
    cut
}

/// Every control the redesign added, with the name a reader hears for it. A missing widget
/// panics, so a renamed one cannot pass by being absent. Opens and cancels the rule editor.
pub fn new_control_names(open: &OpenPreferences) -> Vec<(String, String)> {
    /// The controls under `widget`, which must hold at least one.
    fn under(window: &gtk4::Window, widget: &gtk4::Widget) -> Vec<(String, String)> {
        let found = control_names(window, widget);
        assert!(
            !found.is_empty(),
            "{} holds no control",
            widget.widget_name()
        );
        found
            .into_iter()
            .map(|(control, name)| (control.widget_name().to_string(), name))
            .collect()
    }
    let window: &gtk4::Window = open.window.upcast_ref();
    let root: &gtk4::Widget = open.window.upcast_ref();
    let named =
        |name: &str| find_named(root, name).unwrap_or_else(|| panic!("no widget named {name}"));
    let mut names = Vec::new();
    // The window builds a page when it is shown: each page is opened before it is read.
    let show = |section: SectionId| {
        tessera_ui_gtk_toolkit::preferences::show_section(&open.window, section);
        settle();
    };

    // Areas and windows: the cards of the board and the "Move to…" of the first row. The
    // selection bar exists only with a selection, which the page does not start with.
    show(SectionId::Session);
    for card in cards(&named("session.board")) {
        names.extend(under(window, &card));
    }
    // The choice is a GtkDropDown in the plain look and a titled combo row under libadwaita.
    let move_to = find_widget(&named("session.windows"), &|widget| {
        widget.is::<gtk4::DropDown>() || super::is_titled_row(widget)
    })
    .expect("a row of the list moves its window");
    names.extend(under(window, &move_to));
    // Rules: the exception row, the area rule rows and their order buttons.
    show(SectionId::Rules);
    let rows = rule_rows(root);
    assert_eq!(
        rows.len(),
        open.model.floating.applications.len() + open.model.workspace_assignment_rows.len(),
        "the Rules page lists a row per rule of the model"
    );
    for row in &rows {
        names.extend(under(window, row));
    }
    for row in &rows[1..] {
        for button in ["move-earlier", "move-later"] {
            names.extend(under(window, &rule_row_control(root, row, button)));
        }
    }
    // Layouts: the cards of the gallery and the "Where to use" table, all of them built by
    // the tree the core declares.
    show(SectionId::Layouts);
    let page = named("layouts.page");
    let cards: Vec<gtk4::Widget> = widgets_under(&page)
        .into_iter()
        .filter(|widget| {
            widget.accessible_role() == gtk4::AccessibleRole::ToggleButton
                && !widget.is::<gtk4::ToggleButton>()
        })
        .collect();
    for card in &cards {
        names.extend(under(window, card));
    }
    names.extend(under(window, &named("layouts.table")));
    // Shortcuts: a box per modifier of each base combination, which the page lists once its
    // card is open.
    show(SectionId::Shortcuts);
    named("shortcuts.modifier-group")
        .downcast::<gtk4::Button>()
        .expect("the bases card has its toggle")
        .emit_clicked();
    settle();
    for box_name in modifier_boxes(root) {
        names.extend(under(window, &named(&box_name)));
    }

    // The rule editor: a dialog of its own, or one inside the window.
    show(SectionId::Rules);
    open_rule_form(&open.window);
    let save = editor_widget(root, "rules.editor.save").expect("the editor saves");
    let editor = std::iter::once(save.clone())
        .chain(ancestors(&save))
        .find(|widget| {
            widget.is::<gtk4::Window>()
                || super::is_dialog_root(widget)
                || widget.widget_name() == "preferences.sheet-layer"
        })
        .expect("the editor is a dialog");
    let editor_window = save
        .root()
        .and_downcast::<gtk4::Window>()
        .expect("the editor is in a window");
    names.extend(under(&editor_window, &editor));
    editor_widget(root, "rules.editor.cancel")
        .and_downcast::<gtk4::Button>()
        .expect("the editor can be cancelled")
        .emit_clicked();
    settle();
    names
}

mod controls;
pub use controls::*;
