// SPDX-License-Identifier: GPL-3.0-or-later
//! The look of the preferences window: the widget family its sections are
//! built with and the frame (the chrome) around them.
//!
//! Provider-facing: a look outside this crate (the libadwaita provider of
//! `tessera-ui-adwaita`) implements [`GtkLook`] and [`WindowChrome`] and hands
//! the look to [`GtkRuntimeAdapter::new`](crate::GtkRuntimeAdapter::new).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::Design;
use tessera_ui::preferences::PreferencesWindowPolicy;
use tessera_ui::preferences::edit::{ControlId, Edit};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::shell::{ShellOptions, shell_with};
use tessera_ui::provider::{Desktop, Platform, UiProviderId};
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::{EventSink, UiEvent};
use tessera_ui::toolkit::factory::ToolkitFactory;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Size, TranslationTable, WindowSpec};
use tessera_ui::toolkit::names::{Measure, Spacing, Text};
use tessera_ui::toolkit::realize::{Placement, RealizeError, Realizer};

use super::sheet::{NativeDialog, OWNER_SURFACE_NAME, PlainDialogs, XfceDialogs, work_area};
use super::widgets::choice_dropdown;
use super::widgets::common::children;
use crate::peers::{GtkFactory, LookTable, px};
use tessera_ui_tables::gtk::GnomeHig;
use tessera_ui_tables::gtk::chrome::COMPACT_SELECTOR_MARGIN;

mod look;
mod seams;
mod sizing;
mod tiling;
pub use look::*;
pub use seams::*;
pub use sizing::*;
pub use tiling::*;

/// The plain chrome: the shell tree of `tessera-ui` realized by the GTK factory (the window, the
/// title bar, the sidebar, the compact selector and the content band), with the
/// parts of the window that carry behaviour of their own adopted into it.
struct PlainChrome(Design);

/// The nodes of the shell tree that take a part of the window.
struct ShellNodes {
    window: NodeId,
    sidebar: NodeId,
    list: NodeId,
    compact_selector: NodeId,
    search: NodeId,
    popup: NodeId,
    content: NodeId,
    items: Vec<NodeId>,
    /// The switch of the header and the text of its state, when the window has them.
    tiling: Option<(NodeId, NodeId)>,
}

impl ShellNodes {
    fn of(tree: &Tree) -> Self {
        let window = tree.root();
        let sidebar = child(window, NodeKind::Sidebar);
        let search = child(sidebar, NodeKind::Search);
        let list = child(sidebar, NodeKind::List);
        let compact_nav = child(window, NodeKind::Group);
        let content = child(window, NodeKind::Page);
        let header = child(window, NodeKind::Header);
        let tiling = header
            .children
            .iter()
            .any(|node| node.kind == NodeKind::Switch)
            .then(|| tiling_nodes(header));
        Self {
            tiling,
            window: window.id.clone(),
            sidebar: sidebar.id.clone(),
            list: list.id.clone(),
            compact_selector: child(compact_nav, NodeKind::Choice).id.clone(),
            search: search.id.clone(),
            popup: child(search, NodeKind::SearchPopup).id.clone(),
            content: content.id.clone(),
            items: list
                .children
                .iter()
                .filter(|node| node.kind == NodeKind::NavItem)
                .map(|node| node.id.clone())
                .collect(),
        }
    }
}

/// The first child of `node` of `kind`; the shell tree always has the ones asked for.
fn child(node: &TreeNode, kind: NodeKind) -> &TreeNode {
    node.children
        .iter()
        .find(|child| child.kind == kind)
        .unwrap_or_else(|| panic!("the shell tree has a {kind:?} under {}", node.id))
}

/// Moves the search field between the sidebar column that is its place (`home`) and the band
/// above the compact selector, so it stays on screen when the sidebar gives way.
fn place_search(search: &gtk4::Widget, home: &gtk4::Box, band: &gtk4::Box, narrow: bool) {
    let in_band = search.parent().as_ref() == Some(band.upcast_ref());
    if narrow && !in_band {
        home.remove(search);
        band.insert_child_after(search, None::<&gtk4::Widget>);
    } else if !narrow && in_band {
        band.remove(search);
        home.insert_child_after(search, None::<&gtk4::Widget>);
    }
}

impl WindowChrome for PlainChrome {
    fn build(&self, app: &gtk4::Application, parts: ChromeParts) -> ChromeWindow {
        let list = section_list(&parts.navigation);
        let rows: Vec<(SectionId, gtk4::ListBoxRow)> = SectionId::all()
            .iter()
            .copied()
            .filter_map(|section| {
                let row = section_row(list.as_ref()?, section.id())?;
                Some((section, row))
            })
            .collect();
        let shown = rows
            .first()
            .map_or(SectionId::all()[0], |(section, _)| *section);
        let sections: Vec<SectionId> = rows.iter().map(|(section, _)| *section).collect();
        let tree = shell_with(
            |section| rows.iter().any(|(offered, _)| *offered == section),
            shown,
            parts.tiling.as_ref().map(|tiling| tiling.enabled),
            &ShellOptions {
                pause_reason: parts.tiling.as_ref().and_then(|state| state.pause_reason),
                integration_reason: parts.tiling.as_ref().and_then(|t| (t.integration_reason)()),
                ..ShellOptions::default()
            },
        );
        let nodes = ShellNodes::of(&tree);

        // The navigation and the search carry behaviour of their own: the tree places them
        // where their nodes are. The page header sits above the section stack.
        // The only control the shell tree holds is the organization switch of the header: its
        // flip is the toggle command, and nothing else reports.
        let sink: EventSink = parts
            .tiling
            .as_ref()
            .map_or_else(|| Rc::new(|_: UiEvent| {}) as EventSink, tiling_sink);
        let mut factory = GtkFactory::new(app, Rc::clone(&parts.localizer), sink)
            .with_design(self.0)
            .with_table(LookTable::for_design(self.0));
        let selector = choice_dropdown(&[], tessera_ui::toolkit::layout::VALUE_TEXT_MIN_CHARS);
        selector.set_widget_name("compact-section-selector");
        selector.set_margin_start(COMPACT_SELECTOR_MARGIN);
        selector.set_margin_end(COMPACT_SELECTOR_MARGIN);
        factory.adopt(nodes.compact_selector.clone(), &selector);
        // The tree realized for the wide form holds no compact group: the band that carries the
        // caption over the selector is built here and joins the window in the compact form only.
        let caption = gtk4::Label::new(Some(
            &parts.localizer.text(tessera_i18n::ids::UI_NAV_SECTION),
        ));
        caption.set_xalign(0.0);
        caption.add_css_class("tessera-compact-nav-label");
        let strip = gtk4::Box::new(
            gtk4::Orientation::Vertical,
            px(GnomeHig.spacing(Spacing::Tight)),
        );
        strip.add_css_class("tessera-compact-nav");
        strip.append(&caption);
        strip.append(&selector);
        factory.adopt(nodes.search.clone(), &parts.search);
        factory.adopt(nodes.list.clone(), &parts.navigation);
        if let Some(popover) = find_descendant::<gtk4::Popover>(&parts.search, &|_| true) {
            factory.adopt_in_place(nodes.popup.clone(), &popover);
        }
        for (node, (_, row)) in nodes.items.iter().zip(&rows) {
            factory.adopt_in_place(node.clone(), row);
        }
        let mut realizer = Realizer::new(factory);
        realizer
            .realize(&tree, &parts.drawn, &parts.localizer, Placement::Containers)
            .expect("the shell tree realizes with container placement");

        let factory = realizer.factory();
        let native = |id: &NodeId| {
            factory
                .native(id)
                .expect("a realized node has its native widget")
        };
        let page = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        page.append(&parts.section_header);
        parts.body.set_vexpand(true);
        page.append(&parts.body);
        let mounted = factory.mount(&nodes.content, &page);
        debug_assert!(
            mounted,
            "the container of {} takes mounted content",
            nodes.content
        );
        // The stack takes the height of the section on screen, not of the tallest one.
        if let Some(stack) = parts.body.downcast_ref::<gtk4::Stack>() {
            stack.set_hhomogeneous(false);
            stack.set_vhomogeneous(false);
        }
        let window = native(&nodes.window)
            .downcast::<gtk4::ApplicationWindow>()
            .expect("the window node is an application window");
        let sidebar = native(&nodes.sidebar);
        connect_section_selector(&selector, &parts.navigation, &parts.localizer);
        let band = sidebar
            .parent()
            .and_downcast::<gtk4::Box>()
            .expect("the sidebar sits in the middle band of the window");
        let search = parts.search.clone();
        let home = search
            .parent()
            .and_downcast::<gtk4::Box>()
            .expect("the search sits in the column of the sidebar");

        // Before the first map: a tiling session decides at map time.
        window.set_title(Some(&parts.title));
        // The XFCE look titles the frame of xfwm4 with the page and the application
        // ("Áreas e janelas — Tessera"); the other looks title their header bar with the page.
        let design = self.0;
        let xfce = PreferencesWindowPolicy::plain_title_includes_brand(design);
        let localizer = Rc::clone(&parts.localizer);
        let bar_title = Rc::new(move |section: &str| {
            PreferencesWindowPolicy::plain_title(design, &localizer, section)
        });
        if let Some(header_bar) = window.titlebar().and_downcast::<gtk4::HeaderBar>()
            && let Some(header_title) = header_bar.title_widget().and_downcast::<gtk4::Label>()
        {
            if xfce {
                // GTK has no maximizable hint; its title bar offers close only.
                header_bar
                    .set_property("decoration-layout", PreferencesWindowPolicy::GTK_CLOSE_ONLY);
            }
            header_title.set_accessible_role(gtk4::AccessibleRole::Heading);
            header_title.update_property(&[
                gtk4::accessible::Property::Level(1),
                gtk4::accessible::Property::Label(&parts.section_title.label()),
            ]);
            header_title.set_ellipsize(gtk4::pango::EllipsizeMode::End);
            header_title.set_text(&bar_title(&parts.section_title.label()));
            let target = header_title.downgrade();
            let target_window = window.downgrade();
            let bar_title = bar_title.clone();
            parts.section_title.connect_label_notify(move |src| {
                let text = bar_title(&src.label());
                if let Some(target) = target.upgrade() {
                    target.set_text(&text);
                    target.update_property(&[gtk4::accessible::Property::Label(&src.label())]);
                }
                if xfce && let Some(window) = target_window.upgrade() {
                    window.set_title(Some(&text));
                }
            });
        }
        if xfce {
            window.set_title(Some(&bar_title(&parts.section_title.label())));
        }
        window.set_modal(parts.modal);
        if PreferencesWindowPolicy::plain_toolbar_below_title(design)
            && let Some((switch, _)) = &nodes.tiling
            && let Some(end) = native(switch).parent().and_downcast::<gtk4::Box>()
            && let Some(bar) = end
                .ancestor(gtk4::HeaderBar::static_type())
                .and_downcast::<gtk4::HeaderBar>()
            && let Some(overlay) = window.child()
        {
            // The xfwm4 frame holds no switch: it sits in a toolbar row of its
            // own under the title bar, the text then the switch, at the end.
            bar.remove(&end);
            end.set_hexpand(true);
            end.set_halign(gtk4::Align::End);
            // Its measures, line and highlight are the stylesheet's (`xfce_rules`).
            let toolbar = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            toolbar.add_css_class(crate::preferences::style::XFCE_TOOLBAR_CLASS);
            toolbar.append(&end);
            window.set_child(None::<&gtk4::Widget>);
            let frame = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            frame.append(&toolbar);
            overlay.set_vexpand(true);
            frame.append(&overlay);
            window.set_child(Some(&frame));
            // Under xfwm4 the frame is the window manager's (min, max, close, "page — app"): a
            // header bar of our own would draw a second, client-side one over it.
            if under_xfwm4(&window) {
                window.set_titlebar(None::<&gtk4::Widget>);
                // The window manager owns the title now. Keep a mapped heading
                // over the toolbar without drawing or measuring a second title.
                let heading = gtk4::Label::builder()
                    .accessible_role(gtk4::AccessibleRole::Heading)
                    .opacity(0.0)
                    .can_target(false)
                    .build();
                heading.update_property(&[gtk4::accessible::Property::Level(1)]);
                parts
                    .section_title
                    .bind_property("label", &heading, "label")
                    .sync_create()
                    .build();
                let layer = gtk4::Overlay::new();
                frame.remove(&toolbar);
                layer.set_child(Some(&toolbar));
                layer.add_overlay(&heading);
                frame.prepend(&layer);
            }
        }
        if xfce && let Some(content) = window.child() {
            let owner_surface = gtk4::Overlay::new();
            owner_surface.set_widget_name(OWNER_SURFACE_NAME);
            window.set_child(None::<&gtk4::Widget>);
            owner_surface.set_child(Some(&content));
            owner_surface.set_hexpand(true);
            owner_surface.set_vexpand(true);
            window.set_child(Some(&owner_surface));
        }
        if self.0 == Design::Xfce {
            window.add_css_class(crate::preferences::style::XFCE_CLASS);
        }
        // The realization lives as long as the window: its stylesheet goes with it.
        let tiling_text = nodes.tiling.as_ref().and_then(|(_, state)| {
            realizer
                .factory()
                .native(state)
                .and_downcast::<gtk4::Label>()
        });
        let shell_realizer: Rc<RefCell<Option<Realizer<GtkFactory>>>> =
            Rc::new(RefCell::new(Some(realizer)));
        if let (Some(tiling), Some((switch, _)), Some(label)) =
            (&parts.tiling, &nodes.tiling, &tiling_text)
        {
            keep_state_text(label, tiling);
            let offered: Vec<SectionId> = sections.clone();
            let reason = Rc::clone(&tiling.integration_reason);
            follow_tiling(
                tiling,
                &shell_realizer,
                move |on, pause_reason| {
                    let offered = offered.clone();
                    shell_with(
                        move |section| offered.contains(&section),
                        shown,
                        Some(on),
                        &ShellOptions {
                            pause_reason,
                            integration_reason: reason(),
                            ..ShellOptions::default()
                        },
                    )
                },
                switch.clone(),
                &parts.localizer,
                parts.drawn,
            );
        }
        when_destroyed(&window, {
            let shell_realizer = Rc::clone(&shell_realizer);
            move || {
                shell_realizer.borrow_mut().take();
            }
        });

        // The window reports its width, and the core answers which form it takes: compact when it
        // is too narrow to hold the sidebar beside the sections. The sections start in the
        // stacked form, so the window may shrink far enough for them; the first width decides
        // whether they may spread out.
        let apply_width = {
            let window = window.downgrade();
            let navigation = parts.navigation.clone();
            let (selector, search, sidebar, strip) = (
                selector.clone(),
                search.clone(),
                sidebar.clone(),
                strip.clone(),
            );
            let (window_id, sidebar_id) = (nodes.window.clone(), nodes.sidebar.clone());
            let band = band.clone();
            let shell_realizer = Rc::clone(&shell_realizer);
            let report_width = Rc::clone(&parts.report_width);

            Rc::new(move |width: i32| {
                // A surface of width zero carries no information yet, so the
                // layout keeps the form it was built with.
                if width <= 0 {
                    return;
                }

                let is_narrow = report_width(u32::try_from(width).unwrap_or(0));

                // The hidden form loses the focus: it follows the reader to the form that
                // replaces it, in both directions (WCAG 2.4.3). The search field stays on
                // screen in both forms, so a focus inside it only has to survive the move.
                let focus = window
                    .upgrade()
                    .and_then(|window| gtk4::prelude::RootExt::focus(&window));
                let inside = |focus: &gtk4::Widget, ancestor: &gtk4::Widget| {
                    focus == ancestor || focus.is_ancestor(ancestor)
                };
                let in_sidebar = focus.as_ref().is_some_and(|focus| inside(focus, &sidebar));
                let in_selector = focus
                    .as_ref()
                    .is_some_and(|focus| inside(focus, selector.upcast_ref()));
                let in_search = focus.as_ref().is_some_and(|focus| inside(focus, &search));

                if let Some(realizer) = shell_realizer.borrow().as_ref() {
                    let factory = realizer.factory();
                    factory.set_compact(is_narrow);
                    // The core's compact group is not in the tree realized for the wide form,
                    // so the selector joins the window only in the compact form.
                    if is_narrow && strip.parent().is_none() {
                        factory.mount_after(&window_id, &sidebar_id, &strip);
                    }
                }
                place_search(&search, &home, &band, is_narrow);
                // The compact form holds the section selector alone.
                search.set_visible(PreferencesWindowPolicy::show_sidebar_search(is_narrow));
                if !is_narrow && strip.parent().is_some() {
                    band.remove(&strip);
                }
                if in_search {
                    if let Some(focus) = focus.as_ref() {
                        focus.grab_focus();
                    }
                } else if is_narrow && in_sidebar {
                    selector.grab_focus();
                } else if !is_narrow && in_selector {
                    focus_section_row(&navigation);
                }
            })
        };

        let connected = Rc::new(Cell::new(false));
        let hook_surface = {
            let apply_width = Rc::clone(&apply_width);
            let window = window.downgrade();
            let connected = Rc::clone(&connected);
            move || {
                if connected.get() {
                    return true;
                }
                let Some(window) = window.upgrade() else {
                    return true;
                };
                if let Some(surface) = window.surface() {
                    let handler = surface.connect_width_notify({
                        let apply_width = Rc::clone(&apply_width);
                        let window = window.downgrade();

                        move |surface| {
                            if let Some(window) = window.upgrade() {
                                apply_width(content_width(&window, surface));
                            }
                        }
                    });
                    let surface_ref = surface.downgrade();
                    let handler = std::cell::Cell::new(Some(handler));
                    window.connect_destroy(move |_| {
                        if let (Some(surface), Some(handler)) =
                            (surface_ref.upgrade(), handler.take())
                        {
                            surface.disconnect(handler);
                        }
                    });

                    // The surface may already have its size, and the first notification
                    // only comes with the next resize.
                    apply_width(content_width(&window, &surface));
                    connected.set(true);
                    true
                } else {
                    false
                }
            }
        };

        if !hook_surface() {
            window.connect_realize(move |_| {
                hook_surface();
            });
        }

        // GTK sizes the window in its first layout, from the minimum of the form built, and never
        // shrinks it back, so the width asked for puts the window in the form that fits it before
        // that layout: `hold_width` then measures the form the width chose, and the wide form's
        // minimum never sizes a window asked to be narrow.
        window.connect_default_width_notify(move |window| {
            apply_width(window.default_width() - default_chrome(window));
        });

        window.set_default_size(parts.size.0, parts.size.1);
        hold_width(&window, parts.size.0);
        present_window(&window, parts.forward);

        let focus_navigation: Rc<dyn Fn() -> bool> = Rc::new(move || {
            let shown = strip.parent().is_some();
            if shown {
                selector.grab_focus();
            }
            shown
        });
        ChromeWindow {
            window,
            focus_navigation,
        }
    }
}

#[cfg(test)]
mod tests;
