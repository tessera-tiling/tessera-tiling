// SPDX-License-Identifier: GPL-3.0-or-later
//! The session the parity tests share: one open preferences window per
//! (locale, look), with the changes it reported, and the model and index the
//! window is built from.

use crate::support;
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_settings::Settings;
use tessera_ui::{PreferencesChange, PreferencesModel, build_search_index};

type Look = Rc<dyn tessera_ui_gtk_toolkit::preferences::GtkLook>;

use support::{find_named, find_stack, looks, settle};

/// One open preferences window, with the changes it reported.
pub struct Session {
    pub app: gtk4::Application,
    pub window: gtk4::ApplicationWindow,
    pub reported: Rc<RefCell<Vec<PreferencesChange>>>,
}

impl Session {
    /// Opens the window in `locale` with `look`; the session answers every
    /// change with `outcome`.
    pub fn open(
        tag: &str,
        locale: &str,
        look: Look,
        outcome: Result<(), tessera_ui::ChangeFailure>,
    ) -> Self {
        let localizer = Localizer::with_locale(locale);
        let model = || model_with_looks(&localizer);
        let app = support::application(format!("app.tesseratiling.test.ui_parity.{tag}"));
        let reported = Rc::new(RefCell::new(Vec::new()));
        // The window shows what the model says: the session keeps what it confirmed, and the
        // snapshot it answers holds it.
        let confirmed: Rc<RefCell<Vec<PreferencesChange>>> = Rc::default();
        crate::support::configure_with_snapshot(
            &app,
            look,
            model(),
            {
                let confirmed = Rc::clone(&confirmed);
                let localizer = Localizer::with_locale(locale);
                move || {
                    let mut model = model_with_looks(&localizer);
                    for change in confirmed.borrow().iter() {
                        apply_confirmed(&mut model, change);
                    }
                    model
                }
            },
            {
                let reported = Rc::clone(&reported);
                let confirmed = Rc::clone(&confirmed);
                move |change| {
                    if outcome.is_ok() {
                        confirmed.borrow_mut().push(change.clone());
                    }
                    reported.borrow_mut().push(change);
                    outcome.clone()
                }
            },
        );
        app.activate_action("preferences", None);
        settle();
        let windows = app.windows();
        assert_eq!(windows.len(), 1, "{tag}: exactly one preferences window");
        let window = windows[0]
            .clone()
            .downcast::<gtk4::ApplicationWindow>()
            .expect("an application window");

        Self {
            app,
            window,
            reported,
        }
    }

    pub fn root(&self) -> gtk4::Widget {
        self.window.clone().upcast()
    }

    pub fn named(&self, tag: &str, name: &str) -> gtk4::Widget {
        find_named(&self.root(), name).unwrap_or_else(|| panic!("{tag}: {name} is in the window"))
    }

    /// The widget that holds the on/off value of the control `anchor` names: the control itself,
    /// or the switch inside the row the anchor names.
    pub fn toggle(&self, tag: &str, anchor: &str) -> gtk4::Widget {
        let widget = self.named(tag, anchor);
        toggle_in(&widget).unwrap_or_else(|| panic!("{tag}: {anchor} holds no switch"))
    }

    pub fn show(&self, slug: &str) {
        find_stack(&self.root())
            .expect("the window has a section stack")
            .set_visible_child_name(slug);
        settle();
        // A control in a closed fold is not on the page: a reader opens the fold first.
        support::open_folds(&self.root());
    }

    pub fn texts(&self) -> Vec<String> {
        let mut texts = Vec::new();
        texts.extend(
            support::widgets_under(&self.root())
                .iter()
                .filter_map(|widget| {
                    let label = widget.downcast_ref::<gtk4::Label>()?;
                    support::is_shown(widget).then(|| label.text().to_string())
                }),
        );
        texts
    }

    /// The window is still the one the session opened, on the same section.
    pub fn assert_alive(&self, tag: &str, slug: &str) {
        assert_eq!(self.app.windows().len(), 1, "{tag}: the window stayed open");
        let stack = find_stack(&self.root()).expect("section stack");
        assert_eq!(
            stack.visible_child_name().as_deref(),
            Some(slug),
            "{tag}: the section did not change"
        );
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        for window in self.app.windows() {
            window.destroy();
        }
    }
}

/// `widget` when it has an `active` state, else the first widget under it that has one.
pub fn toggle_in(widget: &gtk4::Widget) -> Option<gtk4::Widget> {
    if widget.find_property("active").is_some() {
        return Some(widget.clone());
    }
    let mut child = widget.first_child();
    while let Some(next) = child {
        if let Some(found) = toggle_in(&next) {
            return Some(found);
        }
        child = next.next_sibling();
    }
    None
}

/// Puts a change the session confirmed into `model`, as the store of the application does for
/// the switches the parity rows drive; `false` for a change the model keeps elsewhere.
pub fn apply_confirmed(model: &mut PreferencesModel, change: &PreferencesChange) -> bool {
    use PreferencesChange as C;
    let general = &mut model.general;
    match *change {
        C::SetWindowMargins(on) => general.window_margins = on,
        C::SetSmartWindowMargins(on) => general.smart_window_margins = on,
        C::SetNewWindowsToMain(on) => general.new_windows_to_main = on,
        C::SetDisablePaddingOnBuiltinDisplay(on) => general.disable_padding_on_builtin_display = on,
        C::SetRestoreLayoutsOnLaunch(on) => general.restore_layouts_on_launch = on,
        C::SetHideMenuBarIcon(on) => general.hide_menu_bar_icon = on,
        C::SetIgnoreMenuBar(on) => general.ignore_menu_bar = on,
        C::SetOverflowHudWarning(on) => general.overflow_hud_warning = on,
        C::SetMcpEnabled(on) => general.mcp_enabled = on,
        C::SetFollowSpaceThrownWindows(on) => general.follow_space_thrown_windows = on,
        C::SetReturnMonitor(on) => general.return_windows_with_monitor = on,
        C::SetEnablesLayoutHud(on) => general.hud.enables_layout_hud = on,
        C::SetEnablesLayoutHudOnSpaceChange(on) => {
            general.hud.enables_layout_hud_on_space_change = on
        }
        C::SetEnablesWindowCountHud(on) => general.hud.enables_window_count_hud = on,
        C::SetMouseFollowsFocus(on) => model.mouse.mouse_follows_focus = on,
        C::SetWindowResizeStep(step) => model.layouts.window_resize_step = step,
        _ => return false,
    }
    true
}

/// Runs `body` once per (locale, look) on a synced GTK thread.
pub fn for_each(body: impl Fn(&str, &str, &Look) + Send + Sync + std::panic::UnwindSafe + 'static) {
    gtk4::test_synced(move || {
        gtk4::init().expect("GTK display is available");
        for locale in shipped_locales() {
            for (style, look) in looks() {
                body(locale, style, &look);
            }
        }
    });
}

/// The Layouts rows the page does not draw: "Scope" and "Output" are gone, and the per-monitor
/// switch is offered only with two monitors (`preferences_layouts_page.rs`); the shared index
/// keeps their anchors for the systems that still draw them.
pub const NOT_ON_THE_PAGE: &[&str] = &["session.scope", "session.output", "session.arrangement"];

/// The default model with the looks a Linux build with both providers offers; the composition
/// root fills them.
pub fn model_with_looks(localizer: &Localizer) -> PreferencesModel {
    use tessera_ui::view_model::UiStyleChoice;
    let look = |name, label_id| UiStyleChoice {
        style: tessera_settings::UiStyle::new(name),
        label_id,
    };
    let mut model = PreferencesModel::from_config(Settings::default(), localizer);
    model.custom_layouts = tessera_ui::extension::FeatureGate::Available;
    // The overlay switches apply only to the overlay channel and the smart margins only to the
    // window margins: a disabled control refuses input by design.
    model.general.notification_style = tessera_settings::NotificationStyle::Hud;
    model.general.window_margins = true;
    model.general.ui_styles = vec![
        UiStyleChoice::AUTO,
        look("gtk", tessera_i18n::ids::UI_UI_STYLE_GTK),
        look("adwaita", tessera_i18n::ids::UI_UI_STYLE_ADWAITA),
    ];
    model
}

/// The searchable controls the default session offers: the index the window builds. The
/// switch to the monitor a window was moved to is on the page only while the page moves
/// windows to monitors, so it is not expected here (`preferences_areas_monitors.rs`).
pub fn offered_index(locale: &str) -> tessera_ui::SearchIndex {
    let localizer = Localizer::with_locale(locale);
    let model = model_with_looks(&localizer);
    build_search_index(&localizer).offered(&model)
}

/// The keys of [`offered_index`].
pub fn offered_keys(locale: &str) -> BTreeSet<String> {
    offered_index(locale)
        .entries()
        .iter()
        .map(|entry| entry.key.clone())
        .collect()
}
