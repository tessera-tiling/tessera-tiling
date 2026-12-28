// SPDX-License-Identifier: GPL-3.0-or-later
//! The window chrome: the navigation shell and the frame of the shown page.

use super::shell_chord::key_event;
use super::*;
use crate::platform::window::prepare_preferences_window;
use tessera_ui::preferences::navigation::starts_search;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::recorder::KeyCaptureTranslator as _;
use tessera_ui_platform_windows::Win32KeyCaptureTranslator;
use windows_reactor::{TextTrimming, TooltipExt};

mod sidebar;

impl PreferencesWindow {
    pub(crate) fn shell(&self, context: &mut ViewContext<Self>) -> View {
        let localizer = self.app.localizer();
        let compact = self.app.host().narrow();
        if tracing::enabled!(tracing::Level::DEBUG) {
            // Observe the root without dispatching a message that could repaint the window.
            context.on_color_scheme(|actual: windows_reactor::ColorScheme| {
                tracing::debug!(
                    ?actual,
                    system = ?WindowsEnvironmentAppearance::default().color_scheme(),
                    contrast = ?theme::contrast(),
                    "Preferences root theme"
                );
            });
        }
        let secondary = self.secondary;
        context.window_title(if secondary {
            localizer.text(tessera_i18n::ids::UI_WELCOME_TITLE)
        } else {
            self.app.window_title()
        });
        let (width, height) = if secondary {
            (
                f64::from(tessera_ui::preferences::welcome::WIDTH),
                f64::from(tessera_ui::preferences::welcome::HEIGHT),
            )
        } else {
            (
                f64::from(WindowSpec::PREFERENCES.width()),
                f64::from(WindowSpec::PREFERENCES.height()),
            )
        };
        context.window_visuals(
            WindowVisuals::new()
                .backdrop(WindowBackdrop::Mica)
                .theme(theme::window_theme(self.scheme))
                .client_size(width, height),
        );
        // The native window exists only after the first layout: fix its frame when its size is
        // first reported.
        context.on_window_size(context.callback(move |size: windows_reactor::WindowSize| {
            prepare_preferences_window(secondary);
            Message::WindowWidth(size.width as u32)
        }));
        if let Some(trees) = &self.custom_trees {
            let views: Vec<KeyedView> = trees
                .iter()
                .enumerate()
                .map(|(index, tree)| {
                    #[cfg(test)]
                    if let Some(target) = &self.focus_probe {
                        let resolved = tree.root().focus_target(target);
                        return KeyedView::new(
                            format!("test-{index}"),
                            crate::peers::tree::render_with_focus(
                                tree.root(),
                                &localizer,
                                context,
                                (compact, 600),
                                None,
                                resolved.map(|id| (id, &self.page_item)),
                                None,
                            ),
                        );
                    }
                    KeyedView::new(
                        format!("test-{index}"),
                        crate::peers::tree::render_inspectable(
                            tree.root(),
                            &localizer,
                            context,
                            compact,
                        ),
                    )
                })
                .collect();
            return StackPanel::new().keyed_children(views).into();
        }
        let model = self.app.model();
        if secondary {
            return self.welcome_view(&model, context);
        }
        let tree = self.app.shell_tree();
        let shown = self.app.shown();
        let mut page = self.app.page_tree();
        let (mut children, notice) = self.live_regions(page.as_mut(), &localizer);
        let sections = pages::navigation_entries(&localizer, &model);
        let pane = (!compact).then(|| sidebar::width(&sections, &localizer, &tree));
        // The core puts the focus on a sidebar row (opening the window, or giving it back after a
        // question): the row of that node takes the keyboard focus once it is realized.
        let nav_focus = self.nav_item.borrow().clone().unwrap_or_default();
        *self.nav_item.borrow_mut() = Some(nav_focus.clone());
        let focused_row = {
            let host = self.app.host();
            host.focused()
                .and_then(|id| {
                    SectionId::all()
                        .iter()
                        .copied()
                        .find(|section| nav_item_id(*section) == *id)
                })
                .map(|section| (section, host.focus_seq()))
        };
        // A question opened with the window holds the focus; the row takes it when it closes.
        if let Some((_, seq)) = focused_row.filter(|_| !self.app.has_modal()) {
            let target = nav_focus.clone();
            // The window's own initial focus runs at Loading, before this item can take it.
            // One later pass, per focus generation, lands after that. A later view of the same
            // generation does not ask again, so a click or a key keeps the focus it moved.
            if self.pending.nav_armed.get() != seq {
                self.pending.nav_armed.set(seq);
                let _ = context.sender().send(Message::FocusNav);
            }
            context.use_effect("nav-focus", seq, move || {
                let _ = target.request_focus();
                None
            });
        }
        // What the core asks the screen reader to say (a confirmed move) is a UI Automation
        // notification raised from the search field, shown in both forms; the focus stays put.
        let announcer = ElementRef::<AutoSuggestBox>::new();
        if self.pending.focus_search.replace(false) {
            let search = announcer.clone();
            context.use_effect("focus-search", (), move || {
                let _ = search.request_focus();
                None
            });
        }
        let announced = {
            let host = self.app.host();
            host.announced().map(|text| {
                (
                    crate::peers::tree::text_on_windows(text, &localizer),
                    host.announce_seq(),
                )
            })
        };
        if let Some((text, seq)) = announced {
            let target = announcer.clone();
            context.use_effect("announce", seq, move || {
                let _ = target.request_notification(
                    AutomationNotification::new(&text)
                        .kind(AutomationNotificationKind::ActionCompleted)
                        .processing(AutomationNotificationProcessing::ImportantMostRecent)
                        .activity_id("tessera-announce"),
                );
                None
            });
        }
        let item = |entry: &pages::NavEntry| {
            let is_selected = entry.slug == shown.id();
            let row = NavigationViewItem::new()
                .tag(entry.slug)
                .automation_id(
                    SectionId::from_id(entry.slug)
                        .map(|section| nav_item_id(section).to_string())
                        .unwrap_or_default(),
                )
                .automation_name(sidebar::spoken(&tree, entry, &localizer))
                .is_selected(is_selected)
                .icon(Icon::font(entry.glyph));
            let row = if focused_row.map(|(section, _)| section.id()) == Some(entry.slug) {
                row.element_ref(&nav_focus)
            } else {
                row
            };
            let label = TextBlock::new()
                .text(entry.label.clone())
                .vertical_alignment(VerticalAlignment::Center)
                .text_trimming(TextTrimming::CharacterEllipsis)
                .tooltip(&entry.label);
            let row = match sidebar::badge(&tree, entry) {
                None => row.content(label),
                // The badge stands at the right end of the row (`margin-left: auto`).
                Some(badge) => row.content(
                    Grid::new()
                        .columns([GridLength::STAR, GridLength::Auto])
                        .column_spacing(f64::from(DesignValues::SIDEBAR_BADGE_GAP))
                        .horizontal_alignment(HorizontalAlignment::Stretch)
                        .keyed_children([
                            KeyedView::new("label", label),
                            KeyedView::new(
                                "badge",
                                sidebar::outlined(badge, is_selected)
                                    .grid_column(1)
                                    .vertical_alignment(VerticalAlignment::Center)
                                    .content(render(badge, &localizer, context, compact)),
                            ),
                        ]),
                ),
            };
            KeyedView::new(entry.slug, row)
        };
        let dark = WindowsEnvironmentAppearance::default().color_scheme() == ColorScheme::Dark;
        let caption = |group: NavGroup| {
            let title = group.title(&localizer);
            let ink = crate::peers::tree::ink(
                ColorSpec::role(tessera_ui::toolkit::names::Color::SecondaryText),
                dark,
            );
            KeyedView::new(
                format!("group-{}", group.message_id().map_or("", |id| id.as_str())),
                TextBlock::new()
                    .text(title.as_str())
                    .automation_name(title.as_str())
                    .text_trimming(TextTrimming::CharacterEllipsis)
                    .font_size(f64::from(DesignValues::SIDEBAR_CAPTION_SIZE))
                    .font_weight(crate::peers::tree::weight(
                        DesignValues::WINDOWS_SIDEBAR_CAPTION_WEIGHT,
                    ))
                    .padding(Thickness::new(10.0, 4.0, 10.0, 4.0))
                    .foreground(ink)
                    .tooltip(title),
            )
        };
        let (menu_slots, footer_entries) = pages::navigation_panes(&sections);
        let menu: Vec<KeyedView> = menu_slots
            .into_iter()
            .map(|slot| match slot {
                pages::NavSlot::Caption(group) => caption(group),
                pages::NavSlot::Entry(entry) => item(entry),
            })
            .collect();
        // Decorative, so it stays out of the menu items: WinUI would wrap it in a focusable item.
        let rule = (!footer_entries.is_empty()).then(|| {
            let rule = pages::pane_rule(&DrawnValues::for_design(Design::Windows), dark);
            let [left, top, right, bottom] = rule.margin;
            let (alpha, ink) =
                theme::contrast().map_or(rule.fill, |contrast| (u8::MAX, contrast.window_text));
            Border::new()
                .height(rule.height)
                .margin(Thickness::new(left, top, right, bottom))
                .background(Color::argb(
                    alpha,
                    ink as u8,
                    (ink >> 8) as u8,
                    (ink >> 16) as u8,
                ))
        });
        let footer: Vec<KeyedView> = footer_entries.into_iter().map(&item).collect();
        let page_view = Border::new()
            .is_tab_stop(false)
            .on_got_focus(context.callback(|info: windows_reactor::FocusEventInfo| {
                if info.is_direct {
                    Message::FocusNav
                } else {
                    Message::ReclaimNav
                }
            }))
            .content(self.page(context, page.as_ref(), &localizer, pane));

        // The bar names the application, as the prototype's does; the window keeps its own title
        // for the taskbar and assistive technology. The `Title` of the control would replace that
        // title, so the name stands in its header. Narrow, the name would push the header under
        // the caption buttons.
        let mark = title_bar_mark_icon();
        let title_bar = TitleBar::new()
            .preferred_height(WindowTitleBarHeight::Standard)
            .grid_row(0);
        let title_bar = if let Some((gap, font)) =
            tessera_ui::preferences::PreferencesWindowPolicy::windows_brand(compact)
        {
            title_bar.left_header(
                StackPanel::new()
                    .orientation(windows_reactor::Orientation::Horizontal)
                    .spacing(gap)
                    .keyed_children([
                        KeyedView::new("mark", mark),
                        KeyedView::new(
                            "name",
                            TextBlock::new()
                                .text(ShellText::Brand.text(&localizer, 0))
                                .font_size(font)
                                .vertical_alignment(VerticalAlignment::Center),
                        ),
                    ]),
            )
        } else {
            title_bar.left_header(mark)
        };
        let title_bar = match tree.nodes().find(|node| node.kind == NodeKind::Header) {
            Some(header) => title_bar.right_header(render(header, &localizer, context, compact)),
            None => title_bar,
        };
        children.push(KeyedView::new("header", title_bar));
        if compact {
            // Narrow, the core's band replaces the side pane: its "Section" caption and the
            // page selector across the window, under the search.
            let selector = tessera_ui::preferences::pages::nav::selector_id();
            let band = tree
                .nodes()
                .find(|node| node.children.iter().any(|child| child.id == selector));
            let mut top = vec![KeyedView::new(
                "search",
                self.search_box(context, &announcer),
            )];
            if let Some(band) = band {
                top.push(KeyedView::new(
                    "compact-nav",
                    render(band, &localizer, context, compact),
                ));
            }
            children.push(KeyedView::new(
                "search",
                Border::new()
                    .grid_row(1)
                    .padding(sidebar::compact_padding())
                    .content(StackPanel::new().keyed_children(top)),
            ));
            children.push(KeyedView::new(
                "navigation-compact",
                Border::new().grid_row(2).content(page_view),
            ));
        } else {
            let navigation = NavigationView::new()
                .open_pane_length(f64::from(pane.unwrap_or_default()))
                .pane_display_mode(NavigationViewPaneDisplayMode::Left)
                .is_settings_visible(false)
                .is_pane_toggle_button_visible(false)
                .is_back_button_visible(NavigationViewBackButtonVisible::Collapsed)
                .on_selected_tag_changed(context.callback(|tag: Option<Rc<str>>| {
                    Message::Section(tag.map(|tag| tag.to_string()))
                }))
                .keyed_menu_items(menu)
                .keyed_footer_menu_items(footer)
                .content(page_view)
                .pane_custom_content(self.search_box(context, &announcer));
            let navigation =
                match rule {
                    // WinUI shows a line of its own there once the items overflow the pane.
                    Some(rule) => navigation.pane_footer(rule).resource_overrides(
                        ResourceOverrides::new().set(
                            "NavigationViewItemSeparatorForeground",
                            Color::argb(0, 0, 0, 0),
                        ),
                    ),
                    None => navigation,
                };
            children.push(KeyedView::new(
                "navigation-wide",
                Border::new().grid_row(2).content(navigation),
            ));
        }
        let edge_gap = f64::from(DrawnValues::for_design(Design::Windows).toast.edge_gap);
        for toast in notice {
            let enter = toast.id.clone();
            let exit = enter.clone();
            let focus = enter.clone();
            let blur = enter.clone();
            children.push(KeyedView::new(
                toast.id.to_string(),
                Border::new()
                    .grid_row(2)
                    .horizontal_alignment(HorizontalAlignment::Center)
                    .vertical_alignment(VerticalAlignment::Bottom)
                    .margin(Thickness::new(0.0, 0.0, 0.0, edge_gap))
                    .on_pointer_entered(
                        context.callback(move |_| Message::Hold(enter.clone(), true, true)),
                    )
                    .on_pointer_exited(
                        context.callback(move |_| Message::Hold(exit.clone(), true, false)),
                    )
                    .on_got_focus(
                        context.callback(move |_| Message::Hold(focus.clone(), false, true)),
                    )
                    .on_lost_focus(
                        context.callback(move |_| Message::Hold(blur.clone(), false, false)),
                    )
                    .content(render(&toast, &localizer, context, compact)),
            ));
        }
        if let Some(question_tree) = self.app.question() {
            let generation = self.app.host().question_gen();
            let key = format!("question-{generation}");
            let dialog = if let Some(external) = &self.external_ask {
                external.question.dialog(context, generation)
            } else if let Some(confirm) = ConfirmDialog::of(question_tree.root(), &localizer) {
                confirm.dialog(context, generation)
            } else {
                let focus = ElementRef::<TextBox>::new();
                let target = initial_focus(&question_tree.root().id);
                if target.is_some() {
                    let focus = focus.clone();
                    context.use_effect(
                        "question-focus",
                        (question_tree.root().id.clone(), generation),
                        move || {
                            let _ = focus.request_focus();
                            None
                        },
                    );
                }
                ContentDialog::new()
                    .title(dialog_title(&question_tree, &localizer))
                    .content(render_focused(
                        question_tree.root(),
                        &localizer,
                        context,
                        compact,
                        target.map(|target| (target, &focus)),
                        None,
                    ))
                    .is_open(true)
                    .on_closed(
                        context.callback(move |result| Message::QuestionClosed(generation, result)),
                    )
            };
            children.push(KeyedView::new(
                key,
                Border::new().grid_row(3).content_dialog(dialog),
            ));
        } else if let Some(dialog) = self.app.page_dialog() {
            let focus = ElementRef::<TextBox>::new();
            let target = initial_focus(&dialog.root().id);
            if target.is_some() {
                let focus = focus.clone();
                context.use_effect(
                    "dialog-focus",
                    (dialog.root().id.clone(), self.pick_seq),
                    move || {
                        let _ = focus.request_focus();
                        None
                    },
                );
            }
            let generation = self.page_dialog_gen;
            let item = ElementRef::new();
            let host = self.app.host();
            let requested = host.focused().and_then(|id| dialog.root().focus_target(id));
            if requested.is_some() {
                let reference = item.clone();
                context.use_effect("sheet-focus", (generation, host.focus_seq()), move || {
                    let _ = reference.request_focus();
                    None
                });
            }
            drop(host);
            children.push(KeyedView::new(
                format!("page-dialog-{generation}"),
                Border::new().grid_row(3).content_dialog(
                    ContentDialog::new()
                        .title(dialog_title(&dialog, &localizer))
                        .content(crate::peers::tree::render_with_focus(
                            dialog.root(),
                            &localizer,
                            context,
                            (compact, self.width),
                            target.map(|target| (target, &focus)),
                            requested.map(|id| (id, &item)),
                            None,
                        ))
                        .is_open(true)
                        .on_closed(
                            context.callback(move |_| Message::PageDialogClosed(generation)),
                        ),
                ),
            ));
        }
        let grid = Grid::new()
            .rows([
                GridLength::Auto,
                GridLength::Auto,
                GridLength::Star(1.0),
                GridLength::Auto,
            ])
            .keyed_children(children);
        let editing = self.field_focus;
        let recording = self
            .app
            .page_tree()
            .as_ref()
            .and_then(recording_recorder)
            .is_some();
        let asks = self.app.has_modal();
        let sender = context.sender();
        Border::new()
            .content(grid)
            .on_preview_key_down(RoutedCallback::new(move |info: KeyEventInfo| {
                if crate::preferences::window::settings_undo(
                    info.key.0,
                    info.modifiers == InputModifiers::CONTROL,
                    editing,
                    recording,
                ) {
                    sender.send(Message::Undo)
                } else if Win32KeyCaptureTranslator
                    .translate(&key_event(&info, true))
                    .is_some_and(|stroke| starts_search(Design::Windows, &stroke, recording, asks))
                {
                    sender.send(Message::FocusSearch)
                } else {
                    false
                }
            }))
            .into()
    }

    pub(crate) fn page(
        &self,
        context: &mut ViewContext<Self>,
        tree: Option<&TreeNode>,
        localizer: &Localizer,
        pane: Option<u32>,
    ) -> View {
        let compact = pane.is_none();
        let Some(tree) = tree else {
            return StackPanel::new().into();
        };
        let drawn = DrawnValues::for_design(Design::Windows);
        let foot = f64::from(page_foot(tree));
        let room = crate::preferences::paint::page_room(self.width, pane, &drawn);
        let host = self.app.host();
        let focus_button = if let Some(target) = host.focused().and_then(|id| tree.focus_target(id))
        {
            let seq = host.focus_seq();
            if self.pending.page_armed.get() != seq {
                self.pending.page_armed.set(seq);
                let _ = context.sender().send(Message::FocusPage(seq));
            }
            Some((target, &self.page_item))
        } else {
            None
        };
        drop(host);
        // The page tree heads itself with its title; the window adds none.
        let children = vec![KeyedView::new(
            "controls",
            render_with_focus(
                tree,
                localizer,
                context,
                (compact, room),
                None,
                focus_button,
                self.typed.as_ref(),
            ),
        )];
        let side = f64::from(if compact {
            drawn.page_padding_compact
        } else {
            drawn.page_padding
        });
        let block = f64::from(drawn.page_padding_block);
        let scroll = ScrollViewer::new().content(
            Border::new()
                .padding(Thickness::new(
                    side,
                    if compact {
                        f64::from(drawn.page_compact_top)
                    } else {
                        block
                    },
                    side,
                    foot,
                ))
                .content(
                    StackPanel::new()
                        .spacing(f64::from(drawn.page_gap))
                        .keyed_children(children),
                ),
        );
        let view: View = Grid::new()
            .keyed_children([KeyedView::new(self.app.shown().id(), scroll)])
            .into();
        let page = Border::new().content(view);
        let Some(id) = recording_recorder(tree) else {
            super::shell_chord::uninstall();
            return page.into();
        };
        super::shell_chord::install(
            self.completion.clone(),
            std::sync::Arc::clone(&self.shell_key),
        );
        let shell_key = std::sync::Arc::clone(&self.shell_key);
        let step = |pressed: bool| {
            let id = id.clone();
            let capture = Rc::clone(&self.recording);
            let sender = context.sender();
            let pending = Rc::clone(&self.pending);
            let shell_key = std::sync::Arc::clone(&shell_key);
            move |info: KeyEventInfo| {
                if shell_key.swap(false, std::sync::atomic::Ordering::Relaxed) {
                    return true;
                }
                let event = key_event(&info, pressed);
                let transition = capture.borrow_mut().step(&id, &event);
                let leave = matches!(
                    transition,
                    tessera_ui::toolkit::recorder::CaptureTransition::Left
                );
                let keep = transition.keeps_press();
                if sender.send(Message::RecorderStep(
                    id.clone(),
                    report_of(transition, &event),
                )) && leave
                {
                    pending.focus_search.set(true);
                }
                keep
            }
        };
        page.on_preview_key_down(RoutedCallback::new(step(true)))
            .on_key_up(RoutedCallback::new(step(false)))
            .into()
    }
}
