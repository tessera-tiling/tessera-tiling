// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::ApplicationIdentity;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::{OpenWindowRow, OpenWindows, WindowPlacement, WorkspaceLayoutRow};
use tessera_ui::toolkit::component::Look;
use tessera_ui::toolkit::layout::TranslationTable as _;
use tessera_ui::toolkit::names::{Measure, Spacing};

pub(crate) fn host(sink: Rc<RefCell<Vec<Item>>>) -> Host {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.per_workspace_layouts = true;
    model.shortcuts.registration = tessera_ui::preferences::ShortcutRegistration::Registered;
    model.workspace_layout_rows = [(0, "Main"), (1, "Code"), (2, "Chat")]
        .into_iter()
        .map(|(workspace, name)| WorkspaceLayoutRow {
            workspace,
            name: name.into(),
            layout: LayoutId::Floating,
        })
        .collect();
    host_of(model, sink)
}

/// The name of the portrait monitor of [`monitors`], longer than the line of its card.
pub(crate) const LONG: &str = "A portrait monitor with a name longer than its line";

/// The session of a landscape monitor, the one the user is on, and a portrait one.
pub(crate) fn monitors() -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.monitors = vec![(1, "Left".into()), (2, LONG.into())];
    model.monitor_move_targets = model.monitors.clone();
    model.monitor_sizes = [(1, (2560, 1440)), (2, (1080, 1920))].into();
    model.focused_output = Some(1);
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "monitors".into());
    model
}

/// A window over the session of `model`, whose drawn items land in `sink`.
pub(crate) fn host_of(model: PreferencesModel, sink: Rc<RefCell<Vec<Item>>>) -> Host {
    host_with_pages(model, sink, Vec::new())
}

/// The services of a window that no loop runs.
pub(super) fn services() -> Services {
    Services {
        focus: Box::new(|_| {}),
        raise: Box::new(|| {}),
        copy: Box::new(|_| {}),
        run: Box::new(|_| {}),
        paint_dialog: Rc::new(|_, _| {}),
        after: Box::new(|_, _| {}),
        wake: Rc::new(|| {}),
    }
}

pub(super) fn host_with_pages(
    model: PreferencesModel,
    sink: Rc<RefCell<Vec<Item>>>,
    pages: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
) -> Host {
    host_served(model, sink, pages, services())
}

fn host_served(
    model: PreferencesModel,
    sink: Rc<RefCell<Vec<Item>>>,
    pages: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
    services: Services,
) -> Host {
    let localizer = Localizer::with_locale("en");
    let windows = OpenWindows::Listed(
        [
            (1, "firefox", "Docs", 0),
            (2, "alacritty", "shell", 0),
            (3, "code", "main.rs", 1),
        ]
        .into_iter()
        .map(|(id, app, title, area)| OpenWindowRow {
            app: app.into(),
            app_name: None,
            instance: String::new(),
            title: Some(title.into()),
            size: None,
            placement: Some(WindowPlacement::new(WindowId::new(id), area)),
            workspace: Some(area),
            identity: ApplicationIdentity::new(),
        })
        .collect(),
    );
    let session = WindowSession::new(
        Rc::new(localizer),
        Rc::new(|_| Ok(())),
        Rc::new(move || model.clone()),
        NoticesState::new(window_id(), content_id(), true, false),
    )
    .with_sections(pages)
    .with_open_windows(Rc::new(move || windows.clone()));
    Host::new(
        session,
        DrawnValues::DEFAULT,
        Box::new(move |items, _, _| *sink.borrow_mut() = items),
        Box::new(|| {}),
        services,
    )
}

/// A pill is measured as the core draws it: its text at the pill's size, inside the pill's
/// padding and border, so the painter's text never runs past the tint.
#[test]
fn a_pill_is_measured_with_its_padding_and_text_size() {
    let localizer = Localizer::with_locale("en");
    let mut here = TreeNode::new(window_id().child("here"), NodeKind::Info)
        .with_text(TextRef::verbatim("You are here"));
    here.look = Look::Here;
    let values = DrawnValues::DEFAULT.areas.here;
    let size = surface_draw::BODY * values.text_percent as f32 / 100.0;
    let text = super::measure::shaped("You are here", 1000.0, size, false);
    let chrome = (values.padding_inline + values.border_width) * 2;
    assert_eq!(
        measure(&here, 1000, &localizer).width,
        text.width.ceil() as u32 + chrome
    );
}

/// A key cap is measured as the core draws it: its text at the key cap's size, inside the key
/// cap's padding and border.
#[test]
fn a_key_cap_is_measured_with_its_padding_and_text_size() {
    let localizer = Localizer::with_locale("en");
    let mut key = TreeNode::new(window_id().child("key"), NodeKind::Info)
        .with_text(TextRef::verbatim("Shift"));
    key.look = Look::Keycap;
    let values = DrawnValues::DEFAULT.keycap;
    let size = surface_draw::BODY * values.text_percent as f32 / 100.0;
    let text = super::measure::shaped("Shift", 1000.0, size, false);
    let chrome = (values.shape.padding_inline + values.shape.border_width) * 2;
    assert_eq!(
        measure(&key, 1000, &localizer).width,
        text.width.ceil() as u32 + chrome
    );
}

/// The keys of the drag modifier are drawn as the key caps the core names.
#[test]
fn the_drag_modifier_keys_are_drawn_as_key_caps() {
    let items = drawn_on(SectionId::Mouse);
    let keys: Vec<_> = items
        .iter()
        .filter(|item| item.id.to_string().contains("/drag-modifier/keys/key:"))
        .collect();
    assert!(!keys.is_empty(), "the drag modifier keys are drawn");
    for key in keys {
        assert_eq!(
            key.style.keycap,
            Some(DrawnValues::DEFAULT.keycap),
            "{:?}",
            key.id
        );
    }
}

/// A shortcut recorder draws as a button, so it is measured as one: its text keeps the
/// button's padding and height instead of being cut.
#[test]
fn a_shortcut_recorder_is_measured_as_a_button() {
    let localizer = Localizer::with_locale("en");
    let text = TextRef::verbatim("Press the combination");
    let button = TreeNode::new(window_id().child("b"), NodeKind::Button).with_text(text.clone());
    let recorder =
        TreeNode::new(window_id().child("r"), NodeKind::ShortcutRecorder).with_text(text);
    assert_eq!(
        measure(&recorder, 1000, &localizer),
        measure(&button, 1000, &localizer)
    );
}

#[test]
fn icon_button_reserves_the_neutral_symbol_width() {
    use tessera_ui::toolkit::component::Symbol;
    let node = TreeNode::new(window_id().child("copy"), NodeKind::Button).with_symbol(Symbol::Copy);
    let padding = iced::widget::button::DEFAULT_PADDING;
    let expected = IcedTable.metric(Measure::IconSide) + (padding.left + padding.right) as u32;
    assert_eq!(
        measure(&node, 1000, &Localizer::with_locale("en")).width,
        expected
    );
}

/// The icon of an application is a square of the icon side the core names, whatever the
/// name of the application, so the names beside it line up from row to row.
#[test]
fn an_application_icon_is_measured_as_the_icon_side() {
    use tessera_ui::toolkit::app_glyph::AppGlyph;
    use tessera_ui::toolkit::component::Symbol;
    use tessera_ui::toolkit::layout::TranslationTable as _;
    let localizer = Localizer::with_locale("en");
    let icon = |app: &'static str| {
        TreeNode::new(window_id().child(app), NodeKind::Diagram)
            .with_text(TextRef::verbatim(app))
            .with_symbol(Symbol::Application(AppGlyph::of([app, app])))
    };
    let side = IcedTable.metric(Measure::IconSide);
    for app in ["firefox", "alacritty"] {
        assert_eq!(
            measure(&icon(app), 1000, &localizer),
            Size {
                width: side,
                height: side
            }
        );
    }
}

/// The tray's neutral consent input opens the core question over the page that offers the change.
#[test]
fn the_integration_consent_input_opens_the_core_question() {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    tessera_ui::preferences::capture::missing_integration(&mut model);
    let sink = Rc::new(RefCell::new(Vec::new()));
    let mut host = host_of(model, Rc::clone(&sink));
    host.handle_input(WindowInput::Open {
        page: Some(SectionId::Session.id().to_owned()),
    });
    host.handle_input(WindowInput::AskIntegrationInstall);
    assert!(
        host.controller.question().is_some(),
        "the tray's input opened no consent"
    );
}

/// The page keeps the page margin the core names from the sidebar and from the window's right
/// edge, so a trailing control never sits flush with the frame.
#[test]
fn the_page_keeps_its_margin_inside_the_window() {
    let sink = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(Rc::clone(&sink));
    host.handle_input(WindowInput::Open { page: None });
    host.open(SectionId::all()[0]);
    let width = 1120;
    host.resized(width, 780);
    let margin = IcedTable.spacing(Spacing::Page);
    let items = sink.borrow();
    let sidebar = items
        .iter()
        .find(|item| item.id == window_id().child("window").child("sidebar"))
        .expect("the sidebar is drawn");
    let start = sidebar.frame.0 + sidebar.frame.2;
    let page: Vec<_> = items
        .iter()
        .filter(|item| item.id.is_under(&content_id()) && item.id != content_id())
        .collect();
    assert!(!page.is_empty());
    for item in page {
        assert!(
            item.frame.0 >= start + margin,
            "{} at {:?}",
            item.id,
            item.frame
        );
        assert!(
            item.frame.0 + item.frame.2 <= width - margin,
            "{} at {:?}",
            item.id,
            item.frame
        );
    }
}

/// The window draws the shell the core declares: the search field above the section list, the
/// captions of the section groups and one row per offered section, not a list of its own.
#[test]
fn the_window_draws_the_core_shell() {
    use tessera_ui::preferences::navigation::search_node;
    let sink = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(Rc::clone(&sink));
    host.handle_input(WindowInput::Open { page: None });
    host.open(SectionId::Spacing);
    let items = sink.borrow();
    let drawn = |id: &NodeId| items.iter().any(|item| item.id == *id);
    assert!(drawn(&search_node()), "the sidebar search is drawn");
    for section in host.sections() {
        assert!(drawn(&nav::item_id(section)), "{section:?} has its row");
    }
    let captions = items
        .iter()
        .filter(|item| item.id.is_child_of(&nav::list_id()))
        .filter(|item| matches!(item.widget, Widget::Label(_)))
        .count();
    assert!(
        captions >= 3,
        "the section groups are captioned: {captions}"
    );
}

/// Return in the search field opens the first result; a query that finds nothing opens nothing.
#[test]
fn return_in_the_search_opens_the_first_result() {
    use crate::input::{IcedInput, to_neutral};
    use tessera_ui::preferences::navigation::search_node;
    let mut host = host(Rc::default());
    host.handle_input(WindowInput::Open { page: None });
    host.open(SectionId::About);
    for (query, opens) in [("qqqq", false), ("gap", true)] {
        host.event(to_neutral(&search_node(), IcedInput::Text(query.into())));
        host.event(to_neutral(&search_node(), IcedInput::Press));
        assert_eq!(
            host.controller.shown() != SectionId::About,
            opens,
            "{query}"
        );
        assert!(
            host.controller.is_open(),
            "{query}: Return without a result leaves the window as it is"
        );
    }
}

/// The key the field shows puts the focus into it, and no other key does: Shift stays out and
/// Command+K is not the key the field shows, on any system.
#[test]
fn the_search_key_focuses_the_search_field() {
    use tessera_ui::preferences::chord::{ChordKey, ChordMods};
    use tessera_ui::preferences::navigation::search_node;
    use tessera_ui::toolkit::recorder::RawKeyStroke;
    let focused = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(Rc::default());
    let seen = Rc::clone(&focused);
    host.services.focus = Box::new(move |id| seen.borrow_mut().push(id));
    host.handle_input(WindowInput::Open { page: None });
    host.resized(1120, 780);
    focused.borrow_mut().clear();
    let press = |mods| RawKeyStroke {
        key: ChordKey::Char('k'),
        mods,
        pressed: true,
    };
    let control = |shift| ChordMods {
        control: true,
        shift,
        ..ChordMods::default()
    };
    host.chord(&press(control(true)));
    assert!(focused.borrow().is_empty(), "{:?}", focused.borrow());
    host.chord(&press(ChordMods {
        super_key: true,
        ..ChordMods::default()
    }));
    assert!(focused.borrow().is_empty(), "{:?}", focused.borrow());
    host.chord(&press(control(false)));
    assert_eq!(*focused.borrow(), [search_node()]);
}

/// The search key stays with a recording and with an open question: the core decides, and both
/// take the chord before the search field ever sees it.
#[test]
fn the_search_key_stays_with_a_recording_and_with_an_open_question() {
    use tessera_ui::preferences::chord::{ChordKey, ChordMods};
    use tessera_ui::preferences::navigation::search_node;
    use tessera_ui::preferences::pages::dialogs::DialogRequest;
    use tessera_ui::toolkit::component::NodeKind;
    use tessera_ui::toolkit::recorder::RawKeyStroke;
    let focused = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(Rc::default());
    let seen = Rc::clone(&focused);
    host.services.focus = Box::new(move |id| seen.borrow_mut().push(id));
    host.handle_input(WindowInput::Open { page: None });
    host.resized(1120, 780);
    let press = RawKeyStroke {
        key: ChordKey::Char('k'),
        mods: ChordMods {
            control: true,
            ..ChordMods::default()
        },
        pressed: true,
    };

    host.open(SectionId::Shortcuts);
    let recorder = host
        .controller
        .page()
        .expect("the shortcuts page is open")
        .tree()
        .nodes()
        .find(|node| node.kind == NodeKind::ShortcutRecorder)
        .expect("a recorder of the page")
        .id
        .clone();
    host.handle_input(WindowInput::Edit(recorder.clone(), Edit::Toggle(true)));
    focused.borrow_mut().clear();
    host.chord(&press);
    assert!(
        focused.borrow().is_empty(),
        "the recording keeps Ctrl+K: {:?}",
        focused.borrow()
    );

    host.handle_input(WindowInput::Edit(recorder, Edit::Toggle(false)));
    host.handle_input(WindowInput::Ask {
        request: DialogRequest::ResetLayouts,
        focus_return: None,
    });
    focused.borrow_mut().clear();
    host.chord(&press);
    assert!(
        focused.borrow().is_empty(),
        "the open question keeps Ctrl+K: {:?}",
        focused.borrow()
    );

    host.handle_input(WindowInput::Escape);
    focused.borrow_mut().clear();
    host.chord(&press);
    assert_eq!(*focused.borrow(), [search_node()], "the key is back");
}

/// A heading keeps the proportional system face in bold: narrow letters take less room than
/// wide ones, as in the body text, never the fixed advance of a monospace fallback.
#[test]
fn a_bold_heading_keeps_a_proportional_face() {
    let narrow = super::measure::shaped("iiiiiiiiii", 1000.0, 16.0, true).width;
    let wide = super::measure::shaped("MMMMMMMMMM", 1000.0, 16.0, true).width;
    assert!(
        narrow * 2.0 < wide,
        "bold i×10 {narrow} against M×10 {wide}"
    );
}

/// The items of the window open on `section`, 1120 × 780.
fn drawn_on(section: SectionId) -> Vec<Item> {
    let sink = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(Rc::clone(&sink));
    host.handle_input(WindowInput::Open { page: None });
    host.open(section);
    host.resized(1120, 780);
    sink.take()
}

/// The window's title stands in a bar across the top, as high as the title bar the table names,
/// and the sidebar starts under it.
#[test]
fn the_title_bar_spans_the_window_above_the_sidebar() {
    let items = drawn_on(SectionId::Spacing);
    let bar = items
        .iter()
        .find(|item| item.id == window_id().child("window").child("header"))
        .expect("the header is drawn");
    let high = IcedTable.metric(Measure::TitlebarHeight);
    assert!(
        matches!(&bar.widget, Widget::TitleBar { title, .. } if !title.is_empty()),
        "{:?}",
        bar.widget
    );
    assert_eq!(bar.frame, (0, 0, 1120, high));
    let sidebar = items
        .iter()
        .find(|item| item.id == window_id().child("window").child("sidebar"))
        .expect("the sidebar is drawn");
    assert_eq!(sidebar.frame.1, high);
}

/// The window runs the way its language does: right to left, the sidebar ends at the right edge.
#[test]
fn a_right_to_left_language_mirrors_the_window() {
    let sink = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(Rc::clone(&sink));
    host.session.set_localizer(Rc::new(
        Localizer::with_locale("en").with_text_direction(tessera_i18n::TextDirection::Rtl),
    ));
    host.handle_input(WindowInput::Open { page: None });
    host.resized(1120, 780);
    let items = sink.take();
    let sidebar = items
        .iter()
        .find(|item| item.id == window_id().child("window").child("sidebar"))
        .expect("the sidebar is drawn");
    assert_eq!(sidebar.frame.0 + sidebar.frame.2, 1120);
}

/// A section row shows its section's glyph before its name and is as high as the table's
/// navigation row.
#[test]
fn a_section_row_shows_its_glyph_and_is_a_navigation_row_high() {
    let items = drawn_on(SectionId::Spacing);
    for section in SectionId::all().iter().copied() {
        let Some(row) = items.iter().find(|item| item.id == nav::item_id(section)) else {
            continue;
        };
        assert!(
            matches!(row.widget, Widget::Tab { .. }) && row.style.symbol.is_some(),
            "{section:?}: {:?}, {:?}",
            row.widget,
            row.style.symbol
        );
        assert!(
            row.frame.3 >= IcedTable.metric(Measure::NavRowHeight),
            "{section:?} at {:?}",
            row.frame
        );
    }
}

/// The caption of a group of sections is small, bold and muted, below the rows it names.
#[test]
fn the_group_captions_are_small_bold_and_muted() {
    let items = drawn_on(SectionId::Spacing);
    let captions: Vec<_> = items
        .iter()
        .filter(|item| item.id.is_child_of(&nav::list_id()))
        .filter(|item| matches!(item.widget, Widget::Label(_)))
        .collect();
    assert!(!captions.is_empty());
    for caption in captions {
        assert!(caption.style.bold, "{}", caption.id);
        assert_eq!(
            caption.style.ink,
            Some(tessera_ui::toolkit::names::Color::SecondaryText),
            "{}",
            caption.id
        );
        assert!(
            caption
                .style
                .size
                .is_some_and(|size| size < surface_draw::BODY),
            "{}: {:?}",
            caption.id,
            caption.style.size
        );
    }
}

/// The sidebar draws the core's navigation rows: each titled group's caption above its
/// sections, and a line above the untitled last group.
#[test]
fn the_sidebar_draws_the_navigation_rows_of_the_core() {
    use tessera_ui::SectionId;
    use tessera_ui_test_support::conformance::{RealizedNavRow, assert_navigation_rows_match};
    let localizer = Localizer::with_locale("en");
    let model = PreferencesModel::new(&localizer);
    let offered: Vec<SectionId> = SectionId::all()
        .iter()
        .copied()
        .filter(|section| section.offered(&model))
        .collect();
    let items = drawn_on(SectionId::Spacing);
    let mut rows: Vec<_> = items
        .iter()
        .filter(|item| item.id.is_child_of(&nav::list_id()))
        .collect();
    rows.sort_by_key(|item| item.frame.1);
    let realized: Vec<RealizedNavRow> = rows
        .into_iter()
        .filter_map(|item| match &item.widget {
            Widget::Label(text) => Some(RealizedNavRow::Caption(text.clone())),
            Widget::Rule => Some(RealizedNavRow::Separator),
            Widget::Tab { .. } => SectionId::all()
                .iter()
                .copied()
                .find(|section| item.id == nav::item_id(*section))
                .map(RealizedNavRow::Item),
            _ => None,
        })
        .collect();
    assert_navigation_rows_match(&offered, &localizer, &realized);
}

/// The search field shows the magnifier and its placeholder, and its shortcut as a key cap.
#[test]
fn the_search_shows_its_magnifier_placeholder_and_key_cap() {
    use tessera_ui::preferences::navigation::search_node;
    let items = drawn_on(SectionId::Spacing);
    let search = items
        .iter()
        .find(|item| item.id == search_node())
        .expect("the search is drawn");
    assert!(
        matches!(search.widget, Widget::Entry { .. }) && search.style.symbol.is_some(),
        "{:?}, {:?}",
        search.widget,
        search.style.symbol
    );
    assert!(
        search
            .style
            .placeholder
            .as_ref()
            .is_some_and(|hint| !hint.is_empty()),
        "{:?}",
        search.style
    );
    let hint = items
        .iter()
        .find(|item| item.id == search_node().child("hint"))
        .expect("the shortcut hint is drawn");
    assert!(hint.style.keycap.is_some(), "{:?}", hint.style);
}

/// A row's title stands at the start of its text column, on the line above its description:
/// not at the row's corner.
#[test]
fn a_row_title_stands_over_its_description() {
    use tessera_ui::toolkit::layout::describes_row;
    let items = drawn_on(SectionId::Spacing);
    let gap = IcedTable.spacing(Spacing::RowDescription);
    let mut rows = 0;
    for row in &items {
        let Widget::Group { title, at } = &row.widget else {
            continue;
        };
        if title.is_empty() {
            continue;
        }
        let Some(description) = items
            .iter()
            .find(|item| describes_row(&row.id, &item.id, NodeKind::Note))
        else {
            continue;
        };
        let (x, y, room) = at.unwrap_or_else(|| panic!("{} places its title", row.id));
        assert_eq!(room, description.frame.2, "{}", row.id);
        let line =
            super::measure::shaped(title, description.frame.2 as f32, surface_draw::BODY, false)
                .height
                .ceil() as u32;
        assert_eq!(row.frame.0 + x, description.frame.0, "{}", row.id);
        assert_eq!(
            row.frame.1 + y + line + gap,
            description.frame.1,
            "{}",
            row.id
        );
        rows += 1;
    }
    assert!(rows > 0, "the page has described rows");
}

/// The page title is set in the first heading size, the prototype's 28 px title.
#[test]
fn the_page_title_is_a_first_heading() {
    let items = drawn_on(SectionId::Spacing);
    let title = items
        .iter()
        .find(|item| item.id.to_string().ends_with("page-head/title"))
        .expect("the page title is drawn");
    assert_eq!(title.style.size, Some(28.0));
}

/// A button keeps iced's own padding, so its label never touches its frame.
#[test]
fn a_button_is_measured_with_iceds_padding() {
    let localizer = Localizer::with_locale("en");
    let button = TreeNode::new(window_id().child("b"), NodeKind::Button)
        .with_text(TextRef::verbatim("Apply"));
    let text = super::measure::shaped("Apply", 1000.0, surface_draw::BODY, false);
    let padding = iced::widget::button::DEFAULT_PADDING;
    assert_eq!(
        measure(&button, 1000, &localizer).width,
        text.width.ceil() as u32 + (padding.left + padding.right) as u32
    );
}

/// A row with no description holds its title in the middle of its height, inside its padding,
/// wrapped before the row's controls.
#[test]
fn a_row_title_without_description_is_centred_in_the_row() {
    use tessera_ui::toolkit::layout::describes_row;
    let items = drawn_on(SectionId::Shortcuts);
    let mut rows = 0;
    for row in items.iter().filter(|item| item.id.name() == Some("row")) {
        let Widget::Group { title, at } = &row.widget else {
            continue;
        };
        if title.is_empty()
            || items
                .iter()
                .any(|item| describes_row(&row.id, &item.id, NodeKind::Note))
        {
            continue;
        }
        let (x, y, room) = at.unwrap_or_else(|| panic!("{} places its title", row.id));
        let line = super::measure::shaped(title, room as f32, surface_draw::BODY, false)
            .height
            .ceil() as u32;
        assert!(x > 0, "{} keeps its padding", row.id);
        assert!(
            (row.frame.3 - line) / 2 - y <= 1,
            "{} at {y} in {}",
            row.id,
            row.frame.3
        );
        let controls = items
            .iter()
            .filter(|item| item.id.is_child_of(&row.id))
            .map(|item| item.frame.0)
            .min()
            .expect("the row holds its controls");
        assert!(
            row.frame.0 + x + room < controls,
            "{} runs into {controls}",
            row.id
        );
        rows += 1;
    }
    assert!(rows > 0, "the page has rows without a description");
}

/// A page whose content fits the window is no taller than the window, so it never scrolls.
#[test]
fn a_page_that_fits_is_no_taller_than_the_window() {
    let section = SectionId::Mouse;
    let items = drawn_on(section);
    assert!(
        surface_draw::content_height(&items) <= 780,
        "{section:?}: {:?}",
        items
            .iter()
            .max_by_key(|item| item.frame.1 + item.frame.3)
            .map(|item| (&item.id, item.frame))
    );
}

use tessera_ui_test_support::adapters::FakeSystemAppearance;
use tessera_ui_test_support::conformance::{RealizedAccent, assert_accent_refresh_conforms};

fn pro_host(sink: Rc<RefCell<Vec<Item>>>, paints: Rc<std::cell::Cell<u32>>, gate: bool) -> Host {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.features = gate
        .then_some(tessera_ui::extension::Feature::CUSTOM_LAYOUTS)
        .into_iter()
        .collect();
    let windows = tessera_ui::preferences::OpenWindows::Listed(Vec::new());
    let session = WindowSession::new(
        Rc::new(localizer),
        Rc::new(|_| Ok(())),
        Rc::new(move || model.clone()),
        NoticesState::new(window_id(), content_id(), true, false),
    )
    .with_open_windows(Rc::new(move || windows.clone()));
    painted_host(session, sink, paints)
}

fn painted_host(
    session: WindowSession,
    sink: Rc<RefCell<Vec<Item>>>,
    paints: Rc<Cell<u32>>,
) -> Host {
    Host::new(
        session,
        DrawnValues::DEFAULT,
        Box::new(move |items, _, _| {
            paints.set(paints.get() + 1);
            *sink.borrow_mut() = items;
        }),
        Box::new(|| {}),
        services(),
    )
}

#[test]
fn the_painted_pane_receives_the_selected_sidebar_row() {
    let items = Rc::new(RefCell::new(Vec::new()));
    let mut host = pro_host(items.clone(), Rc::default(), false);
    let target = Rc::new(RefCell::new(None));
    let heard = target.clone();
    host.services.focus = Box::new(move |node| *heard.borrow_mut() = Some(node));
    host.open(SectionId::Layouts);
    let row = host.controller.shell().selected_nav_row();
    assert_eq!(target.borrow().as_ref(), Some(&row));
    assert!(
        items
            .borrow()
            .iter()
            .any(|item| item.id == row && crate::a11y::focusable(item))
    );
}

#[test]
fn a_system_accent_change_repaints_the_open_page() {
    type PositionedThumbnail = ((u32, u32, u32, u32), tessera_ui::thumbnail::Thumbnail);
    struct OpenPage {
        host: Rc<RefCell<Host>>,
        sink: Rc<RefCell<Vec<Item>>>,
        expected: RefCell<std::collections::BTreeMap<[u8; 3], Vec<PositionedThumbnail>>>,
    }
    impl OpenPage {
        /// Whether the rendered page paints `rgb`, give or take antialiasing, inside the frame of
        /// an item whose widget `keep` picks.
        fn paints_in(
            &self,
            keep: impl Fn(&crate::surface_draw::Widget) -> bool,
            rgb: [u8; 3],
        ) -> bool {
            let items = self.sink.borrow();
            let frames: Vec<_> = items
                .iter()
                .filter(|item| keep(&item.widget))
                .map(|item| item.frame)
                .collect();
            let rgba = super::snapshot::render(&items, (430, 900), false);
            frames.iter().any(|&(x, y, w, h)| {
                (y..y.saturating_add(h).min(900)).any(|yy| {
                    (x..x.saturating_add(w).min(430)).any(|xx| {
                        let i = ((yy * 430 + xx) * 4) as usize;
                        rgba[i].abs_diff(rgb[0]) <= 6
                            && rgba[i + 1].abs_diff(rgb[1]) <= 6
                            && rgba[i + 2].abs_diff(rgb[2]) <= 6
                    })
                })
            })
        }
    }
    impl RealizedAccent for OpenPage {
        fn open(&mut self) {
            let mut host = self.host.borrow_mut();
            host.resized(430, 900);
            host.open(SectionId::Layouts);
        }
        fn settle(&mut self) {
            self.host.borrow_mut().settle();
            let raw = tessera_ui::accent::raw_accent_in_force(true).expect("reported accent");
            crate::shell::guide::assert_next_panel_accent(raw);
            crate::shell::assert_next_card_accent(tessera_ui::accent::layout_card_fill(raw));
        }
        fn dark(&self) -> bool {
            false
        }
        /// The accent in force, when a checked switch the page realizes paints it; the other
        /// parts are left to the system accent and not read back.
        fn part_accent(&self, part: tessera_ui::accent::AccentPart) -> Option<[u8; 3]> {
            if part != tessera_ui::accent::AccentPart::Switch {
                return None;
            }
            let accent = tessera_ui::accent::accent_in_force(self.dark())?;
            self.paints_in(
                |widget| matches!(widget, crate::surface_draw::Widget::Switch(true)),
                accent,
            )
            .then_some(accent)
        }

        fn preview_paints(&self, rgb: [u8; 3]) -> bool {
            let current = tessera_ui::accent::raw_accent_in_force(false)
                .map(|accent| tessera_ui::accent::accent_fill(accent).0);
            let items = self.sink.borrow();
            if current == Some(rgb) {
                let [r, g, b] = tessera_ui::accent::raw_accent_in_force(false).unwrap();
                let palette = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT
                    .with_accent(tessera_ui::preview::PreviewColor(r, g, b))
                    .light
                    .preview;
                let tessera_ui::preview::PreviewColor(r, g, b) = palette.accent.fill;
                let tessera_ui::preview::PreviewColor(pr, pg, pb) = palette.canvas;
                let paper = [pr, pg, pb];
                let scheme = tessera_ui::toolkit::appearance::classify_color_scheme(
                    None,
                    Some(paper.map(|c| f32::from(c) / 255.0)),
                );
                let primary = tessera_ui::accent::legible_text([r, g, b], &[paper], scheme);
                let stop = primary.map(|c| (255.0 * 0.15 + f64::from(c) * 0.85).round() as u8);
                assert!(
                    self.paints_in(
                        |widget| matches!(widget, crate::surface_draw::Widget::Picture(..)),
                        stop,
                    ),
                    "the main pane must paint the requested accent {stop:?}"
                );
            }
            if current == Some(rgb) {
                let pictures = items
                    .iter()
                    .filter_map(|item| {
                        let crate::surface_draw::Widget::Picture(picture) = &item.widget else {
                            return None;
                        };
                        let (x, y, w, h) = item.frame;
                        if x + w > 430 || y + h > 900 || w == 0 || h == 0 {
                            return None;
                        }
                        picture
                            .source
                            .artwork(tessera_ui::preview::artwork::PictureContext {
                                dark: false,
                                high_contrast: false,
                                size: (f64::from(w), f64::from(h)),
                                playback: tessera_ui::preview::artwork::Playback::Still,
                            })
                            .and_then(|frame| frame.raster(w.checked_mul(2)?, h.checked_mul(2)?))
                            .map(|image| (item.frame, image))
                    })
                    .collect();
                self.expected.borrow_mut().insert(rgb, pictures);
            }
            let expected = self.expected.borrow();
            let Some(pictures) = expected.get(&rgb) else {
                return false;
            };
            let rgba = super::snapshot::render(&items, (430, 900), false);
            let mut matched = 0usize;
            let mut total = 0usize;
            for &((x, y, w, h), ref image) in pictures {
                for yy in (2..h.saturating_sub(2)).step_by(4) {
                    for xx in (2..w.saturating_sub(2)).step_by(4) {
                        let i = ((yy * 2) as usize * image.width + (xx * 2) as usize) * 4;
                        let pixel = &image.rgba[i..i + 4];
                        if pixel[3] != 255
                            || pixel[..3].iter().max().unwrap() - pixel[..3].iter().min().unwrap()
                                < 20
                        {
                            continue;
                        }
                        let actual = &rgba[(((y + yy) * 430 + x + xx) * 4) as usize..][..3];
                        total += 1;
                        matched += usize::from(
                            pixel[..3]
                                .iter()
                                .zip(actual)
                                .all(|(a, b)| a.abs_diff(*b) <= 12),
                        );
                    }
                }
            }
            total >= 10 && matched * 10 >= total * 8
        }
        fn close(&mut self) {}
    }
    let sink = Rc::new(RefCell::new(Vec::new()));
    let paints = Rc::new(std::cell::Cell::new(0u32));
    let host = pro_host(Rc::clone(&sink), paints, true);
    let host = Rc::new(RefCell::new(host));
    listen_for_accent_changes(&host);
    let source = FakeSystemAppearance::watching(Some([0x35, 0x84, 0xe4]));
    assert_accent_refresh_conforms::<crate::IcedProfile>(
        &mut OpenPage {
            host,
            sink,
            expected: RefCell::default(),
        },
        source,
    );
}

/// The mark of the card the user is on and a name longer than its line move nothing: the names,
/// the captions and the selectors of both cards start at one height, the long name ends in an
/// ellipsis before the end of its card, and a reader still hears it whole.
#[test]
fn the_cards_of_a_portrait_and_a_landscape_monitor_line_up() {
    let sink = Rc::new(RefCell::new(Vec::new()));
    let mut host = host_of(monitors(), Rc::clone(&sink));
    host.handle_input(WindowInput::Open { page: None });
    host.open(SectionId::Session);
    host.resized(1120, 780);
    let items = sink.take();
    let part = |card: u32, part: &str| {
        let end = format!("/board/card:{card}/{part}");
        items
            .iter()
            .find(|item| item.id.to_string().ends_with(&end))
            .unwrap_or_else(|| panic!("no {end}"))
    };
    part(1, "head/here");
    for name in ["thumbnail", "head", "caption", "layout"] {
        assert_eq!(part(1, name).frame.1, part(2, name).frame.1, "{name}");
    }
    let name = part(2, "head");
    let Widget::Group { title, .. } = &name.widget else {
        panic!("{:?}", name.widget);
    };
    assert!(title.ends_with('…') && title.len() < LONG.len(), "{title}");
    let shown = super::measure::shaped(title, f32::INFINITY, surface_draw::HEADING_TWO, true);
    assert!(
        shown.width <= name.frame.2 as f32,
        "{title} runs past its card"
    );
    assert_eq!(name.semantics.name, LONG);
}

/// A captioned check box is as wide as its box, the gap and its caption, and a caption wider than
/// the room wraps beside the box.
#[test]
fn a_captioned_checkbox_is_measured_with_its_caption() {
    let localizer = Localizer::with_locale("en");
    let caption = "Only windows whose title matches the text above";
    let check = TreeNode::new(window_id().child("check"), NodeKind::Switch)
        .with_look(Look::CaptionedCheckbox)
        .with_text(TextRef::verbatim(caption));
    let text = |room| super::measure::shaped(caption, room, surface_draw::BODY, false);
    let chrome = surface_draw::CHECK_SIDE + surface_draw::CHECK_GAP;
    let wide = measure(&check, 1000, &localizer);
    assert_eq!(wide.width, text(1000.0).width.ceil() as u32 + chrome);
    let narrow = measure(&check, 200, &localizer);
    assert!(narrow.width <= 200, "{narrow:?}");
    assert_eq!(
        narrow.height,
        text((200 - chrome) as f32).height.ceil() as u32
    );
    assert!(narrow.height > wide.height, "the caption wraps: {narrow:?}");
}

/// A radio button and a pop-up have the room of their text and of the parts iced draws with it.
#[test]
fn a_radio_and_a_pop_up_are_measured_with_their_own_parts() {
    let localizer = Localizer::with_locale("en");
    let text = "All windows from this application";
    let width = |kind| {
        let node =
            TreeNode::new(window_id().child("control"), kind).with_text(TextRef::verbatim(text));
        measure(&node, 1000, &localizer).width
    };
    let bare = super::measure::shaped(text, 1000.0, surface_draw::BODY, false).width;
    // The circle and its gap; the two paddings, the arrow and the gap before it.
    assert_eq!(width(NodeKind::Radio), bare.ceil() as u32 + 24);
    assert_eq!(width(NodeKind::Choice), bare.ceil() as u32 + 46);
}

/// Each section draws its own page: the ids of a page hang under the content column of the shell.
#[test]
fn every_section_draws_its_page() {
    let sink = Rc::new(RefCell::new(Vec::new()));
    let mut host = host(Rc::clone(&sink));
    for section in host.sections() {
        host.open(section);
        let page = content_id().keyed("page", section.id());
        assert!(
            sink.borrow().iter().any(|item| item.id == page),
            "{section:?} is not drawn"
        );
    }
}

#[test]
fn quit_is_queued_for_the_window_controller() {
    let mut host = host(Rc::default());
    host.apply(WindowCommand::About(AboutAction::Quit));
    assert!(matches!(
        host.inbox.borrow_mut().pop_front(),
        Some(WindowInput::Submit(PreferencesChange::Quit))
    ));
}

/// The window after the session answered a change with `failure`, so the failure band is on the
/// page. The session takes the next change. Every change sent and every timer armed is recorded.
struct FailureBand {
    host: Host,
    sink: Rc<RefCell<Vec<Item>>>,
    sent: Rc<RefCell<Vec<PreferencesChange>>>,
    timers: Rc<RefCell<Vec<std::time::Duration>>>,
}

impl FailureBand {
    const CHANGE: PreferencesChange = PreferencesChange::SetTilingEnabled(false);

    fn after(failure: tessera_ui::ChangeFailure) -> Self {
        Self::with_answers(vec![failure])
    }

    fn with_answers(failures: Vec<tessera_ui::ChangeFailure>) -> Self {
        let sink = Rc::new(RefCell::new(Vec::new()));
        let sent = Rc::new(RefCell::new(Vec::new()));
        let timers = Rc::new(RefCell::new(Vec::new()));
        let localizer = Localizer::with_locale("en");
        let model = PreferencesModel::new(&localizer);
        let answers = RefCell::new(failures);
        let session = WindowSession::new(
            Rc::new(localizer),
            {
                let sent = Rc::clone(&sent);
                Rc::new(move |change| {
                    sent.borrow_mut().push(change);
                    answers.borrow_mut().pop().map_or(Ok(()), Err)
                })
            },
            Rc::new(move || model.clone()),
            NoticesState::new(window_id(), content_id(), true, true),
        );
        let mut host = Host::new(
            session,
            DrawnValues::DEFAULT,
            {
                let sink = Rc::clone(&sink);
                Box::new(move |items, _, _| *sink.borrow_mut() = items)
            },
            Box::new(|| {}),
            Services {
                after: {
                    let timers = Rc::clone(&timers);
                    Box::new(move |after, _| timers.borrow_mut().push(after))
                },
                ..services()
            },
        );
        host.controller.set_permission_listed(true);
        host.handle_input(WindowInput::Open { page: None });
        host.open(SectionId::Spacing);
        host.handle_input(WindowInput::Submit(Self::CHANGE));
        timers.borrow_mut().clear();
        Self {
            host,
            sink,
            sent,
            timers,
        }
    }

    /// The band's only button, as the window paints it.
    fn button(&self) -> Option<NodeId> {
        let items = self.sink.borrow();
        items
            .iter()
            .find(|item| {
                item.id.key("banner") == Some("save-failed")
                    && matches!(item.widget, Widget::Button { .. })
            })
            .map(|item| item.id.clone())
    }

    fn press(&mut self) {
        let node = self.button().expect("the band paints its button");
        self.host.event(UiEvent::Control {
            node,
            input: Edit::Press,
        });
    }
}

/// Feed the accessibility adapter the items of the real preferences host.
#[cfg(target_os = "linux")]
pub(crate) fn failure_updates(mut check: impl FnMut(&[Item], Option<&str>)) {
    let reasons = ["Disk full", "Disk full", "Volume read only"];
    let answers = reasons
        .iter()
        .rev()
        .map(|reason| tessera_ui::ChangeFailure::NotSaved {
            message: (*reason).into(),
            detail: String::new(),
        })
        .collect();
    let mut band = FailureBand::with_answers(answers);
    for (index, reason) in reasons.into_iter().enumerate() {
        if index != 0 {
            band.host
                .handle_input(WindowInput::Submit(FailureBand::CHANGE));
        }
        check(&band.sink.borrow(), Some(reason));
        band.host.session_changed();
        band.host.redraw();
        check(&band.sink.borrow(), None);
    }
}

#[test]
fn failure_band_try_again_sends_the_change_and_waits_for_its_answer() {
    use tessera_ui::preferences::change_port::ANSWER_TIMEOUT;
    let mut band = FailureBand::after(tessera_ui::ChangeFailure::NotSaved {
        message: "The file is read-only".into(),
        detail: String::new(),
    });
    band.press();
    assert_eq!(
        *band.sent.borrow(),
        [FailureBand::CHANGE, FailureBand::CHANGE]
    );
    assert!(
        band.timers.borrow().contains(&ANSWER_TIMEOUT),
        "the wait is not timed: {:?}",
        band.timers.borrow()
    );
    assert_eq!(band.button(), None, "the saved change takes the band away");
}

#[test]
fn failure_band_permission_button_keeps_the_page_and_sends_nothing() {
    let mut band = FailureBand::after(tessera_ui::ChangeFailure::NeedsPermission(
        "Tessera has no access".into(),
    ));
    assert_eq!(band.host.state.section(), Some(SectionId::Spacing));
    band.press();
    assert_eq!(band.host.state.section(), Some(SectionId::Spacing));
    assert_eq!(*band.sent.borrow(), [FailureBand::CHANGE]);
}

#[test]
fn pro_pages_follow_the_license_in_an_open_window() {
    use tessera_ui_test_support::test_support::extension::navigation_fixture::{register, update};
    let pages = register();
    let items = Rc::default();
    let words = Rc::new(Localizer::with_locale("en"));
    let snapshot = Rc::new(RefCell::new(PreferencesModel::new(&words)));
    let current = snapshot.clone();
    let session = WindowSession::new(
        words,
        Rc::new(|_| Ok(())),
        Rc::new(move || current.borrow().clone()),
        NoticesState::new(window_id(), content_id(), true, false),
    )
    .with_sections(pages);
    let mut host = painted_host(session, Rc::clone(&items), Rc::default());
    host.open(SectionId::Session);
    for active in [false, true, false, true] {
        let expected = update(&mut snapshot.borrow_mut(), active);
        host.handle_input(WindowInput::ModelChanged);
        for (section, visible) in expected {
            assert_eq!(host.sections().contains(&section), visible);
            host.handle_input(WindowInput::Search(section.title(&host.session.spoken())));
            assert_eq!(
                host.shell_tree().nodes().any(|node| node.kind
                    == tessera_ui::toolkit::component::NodeKind::ListRow
                    && node.opens == Some(section)),
                visible
            );
        }
    }
    host.handle_input(WindowInput::Search(String::new()));
    let pages = update(&mut snapshot.borrow_mut(), true);
    let (activate, sync) = (pages[0].0, pages[1].0);
    host.handle_input(WindowInput::SectionPicked(sync));
    assert_eq!(host.controller.shown(), sync);
    let target = Rc::new(RefCell::new(None));
    let heard = target.clone();
    host.services.focus = Box::new(move |node| *heard.borrow_mut() = Some(node));
    update(&mut snapshot.borrow_mut(), false);
    let mut commands = Vec::new();
    host.controller
        .handle(WindowInput::ModelChanged, &mut commands);
    for command in commands {
        assert!(!matches!(command, WindowCommand::Present));
        host.apply(command);
    }
    host.settle();
    let row = nav::item_id(activate);
    assert_eq!(host.controller.shown(), activate);
    assert_eq!(target.borrow().as_ref(), Some(&row));
    assert!(
        items
            .borrow()
            .iter()
            .any(|item| item.id == row && crate::a11y::focusable(item))
    );
}
#[test]
fn undo_on_the_painted_notice_reaches_the_controller_and_the_session() {
    let l = Rc::new(Localizer::with_locale("en"));
    let model = Rc::new(RefCell::new(PreferencesModel::new(&l)));
    let before = model.borrow().main_pane_ratio_percent;
    let read = model.clone();
    let write = model.clone();
    let session = WindowSession::new(
        l,
        Rc::new(move |change| {
            let PreferencesChange::SetMainPaneRatio(value) = change else {
                panic!("unexpected edit")
            };
            write.borrow_mut().main_pane_ratio_percent = value;
            Ok(())
        }),
        Rc::new(move || read.borrow().clone()),
        NoticesState::new(window_id(), content_id(), true, false),
    );
    let sink = Rc::new(RefCell::new(Vec::new()));
    let paint = sink.clone();
    let mut host = Host::new(
        session,
        DrawnValues::DEFAULT,
        Box::new(move |items, _, _| *paint.borrow_mut() = items),
        Box::new(|| {}),
        services(),
    );
    host.open(SectionId::Layouts);
    host.handle_input(WindowInput::Submit(PreferencesChange::SetMainPaneRatio(
        before + 1,
    )));
    assert_eq!(model.borrow().main_pane_ratio_percent, before + 1);
    let undo = Localizer::with_locale("en").text("ui-toast-undo");
    let action = sink
        .borrow()
        .iter()
        .find(|item| matches!(&item.widget, Widget::Button(label) if *label == undo))
        .expect("the painted notice has an action")
        .id
        .clone();
    host.event(UiEvent::Control {
        node: action,
        input: Edit::Press,
    });
    assert_eq!(model.borrow().main_pane_ratio_percent, before);
    assert!(!host.controller.can_undo());
}

/// A window with the open consent of an integration change, over `services`.
fn asking_host(services: Services) -> Host {
    use tessera_ui_test_support::test_support::FakeIntegration;
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    tessera_ui::preferences::capture::missing_integration(&mut model);
    model.debug.integration = Some(tessera_ui::IntegrationHandle::new(FakeIntegration::new(
        tessera_ui::IntegrationState::Absent,
    )));
    let mut host = host_served(model, Rc::default(), Vec::new(), services);
    host.handle_input(WindowInput::Open {
        page: Some(SectionId::Session.id().to_owned()),
    });
    host.handle_input(WindowInput::AskIntegrationInstall);
    assert!(host.controller.question().is_some(), "the consent is open");
    host
}

/// The worker of an integration change reports to nobody, so the loop comes back to look, on one
/// timer at a time, and stops when the change ended.
#[test]
fn a_running_integration_change_is_looked_at_until_it_ends() {
    use tessera_ui::integration::INTEGRATION_POLL_INTERVAL;
    use tessera_ui::preferences::pages::dialogs::confirm_button_id;
    let timers = Rc::new(RefCell::new(Vec::new()));
    let armed = Rc::clone(&timers);
    let mut host = asking_host(Services {
        after: Box::new(move |after, run| {
            if after == INTEGRATION_POLL_INTERVAL {
                armed.borrow_mut().push(run);
            }
        }),
        ..services()
    });
    let question = host.controller.question().expect("the consent");
    let yes = confirm_button_id(&question.root().id);
    host.event(UiEvent::Control {
        node: yes,
        input: Edit::Press,
    });
    assert!(host.job.is_some(), "the change runs");
    let limit = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while host.job.is_some() {
        assert!(std::time::Instant::now() < limit, "the change never ends");
        host.tick();
        host.tick();
        let runs = std::mem::take(&mut *timers.borrow_mut());
        assert!(runs.len() <= 1, "one timer at a time");
        assert!(
            host.job.is_none() || runs.len() == 1,
            "nothing looks at the running change"
        );
        runs.into_iter().for_each(|run| run());
        std::thread::yield_now();
    }
    host.tick();
    assert!(timers.borrow().is_empty(), "the change ended");
}

/// A folder sheet and a page's callback answer outside the loop.
#[test]
fn an_answer_from_outside_starts_the_turn_that_reads_it() {
    let wakes = Rc::new(Cell::new(0));
    let woken = Rc::clone(&wakes);
    let mut host = host_served(
        PreferencesModel::new(&Localizer::with_locale("en")),
        Rc::default(),
        Vec::new(),
        Services {
            wake: Rc::new(move || woken.set(woken.get() + 1)),
            ..services()
        },
    );
    host.open(SectionId::Layouts);
    let before = wakes.get();
    (host.post)(WindowInput::Escape);
    assert_eq!(wakes.get(), before + 1);
    host.tick();
    assert!(host.inbox.borrow().is_empty());
}

/// A paint asks for a turn, so a turn that paints for no reason would never let the loop sleep.
/// An accent change still reaches the open question.
#[test]
fn an_open_question_is_painted_again_only_for_a_change() {
    let paints = Rc::new(Cell::new(0));
    let painted = Rc::clone(&paints);
    let host = Rc::new(RefCell::new(asking_host(Services {
        paint_dialog: Rc::new(move |dialog, _| {
            painted.set(painted.get() + usize::from(dialog.is_some()));
        }),
        ..services()
    })));
    listen_for_accent_changes(&host);
    let before = paints.get();
    assert!(before > 0, "the question is on the screen");
    host.borrow_mut().tick();
    assert_eq!(paints.get(), before, "nothing changed");
    tessera_ui::plugin::notify_accent(Some([200, 30, 90]));
    assert!(paints.get() > before, "the question takes the new accent");
    tessera_ui::plugin::notify_accent(None);
}
