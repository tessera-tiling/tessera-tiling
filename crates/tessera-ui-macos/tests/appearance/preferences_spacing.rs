// SPDX-License-Identifier: GPL-3.0-or-later
//! Spacing of the preference pages measured on the live AppKit views.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("preferences_spacing_support.rs");

    fn present(adapter: &AppKitRuntimeAdapter, section: SectionId) -> Retained<NSWindow> {
        adapter.activate_action(&preferences_page_action(section));
        let app = NSApplication::sharedApplication(MainThreadMarker::new().expect("main"));
        let window = app
            .windows()
            .into_iter()
            .find(|window| window.isVisible())
            .expect("the preferences window is on screen");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        let minimum = window.contentMinSize();
        window.setContentSize(NSSize::new(minimum.width, 800.0_f64.max(minimum.height)));
        window
    }

    fn page_items(window: &NSWindow) -> (CGSize, Vec<Item>) {
        let content = window.contentView().expect("content");
        fn scrolls_of(view: &NSView, found: &mut Vec<Retained<NSScrollView>>) {
            if view.isHidden() {
                return;
            }
            if let Some(scroll) = view.downcast_ref::<NSScrollView>()
                && let Some(doc) = scroll.documentView()
                && class_of(&doc) == "TesseraPrefsPageView"
            {
                found.push(scroll.retain());
            }
            for child in view.subviews() {
                scrolls_of(&child, found);
            }
        }
        let mut scrolls = Vec::new();
        scrolls_of(&content, &mut scrolls);
        let doc = scrolls
            .first()
            .and_then(|scroll| scroll.documentView())
            .expect("a page");
        let mut items = Vec::new();
        collect(&doc, &doc, false, false, &mut items);
        (doc.frame().size, items)
    }

    /// The space the core declares before each titled group of `section` that names its own
    /// `lead`, by the group's title: the About page sets the group after its identity card
    /// closer than the groups stand to one another.
    fn declared_leads(section: SectionId) -> Vec<(String, Spacing)> {
        use tessera_ui::preferences::AboutState;
        use tessera_ui::preferences::pages::about;
        use tessera_ui::toolkit::component::Tree;
        use tessera_ui::toolkit::id::{NodeId, Surface};
        if section != SectionId::About {
            return Vec::new();
        }
        let localizer = Rc::new(Localizer::with_locale("en"));
        let state = AboutState::new(model(), Rc::clone(&localizer));
        let content = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content");
        Tree::new(about::page(&content, &state, &model()))
            .expect("the page is a tree")
            .nodes()
            .filter_map(|node| {
                // A group headed apart from its card names its title on its first child.
                let title = node
                    .text
                    .as_ref()
                    .or_else(|| node.children.first()?.text.as_ref())?;
                Some((title.resolve(&localizer), node.layout.lead?))
            })
            .collect()
    }

    /// The core's complete space before a titled group's first child, including the child's
    /// placed lead and outer margin.
    fn declared_titled_child_gaps(section: SectionId) -> Vec<(String, u32)> {
        use tessera_ui::preferences::AboutState;
        use tessera_ui::preferences::pages::about;
        use tessera_ui::toolkit::component::Tree;
        use tessera_ui::toolkit::id::{NodeId, Surface};
        use tessera_ui::toolkit::layout::space_before;

        if section != SectionId::About {
            return Vec::new();
        }
        let localizer = Rc::new(Localizer::with_locale("en"));
        let state = AboutState::new(model(), Rc::clone(&localizer));
        let values = model();
        let content = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content");
        Tree::new(about::page(&content, &state, &values))
            .expect("the page is a tree")
            .nodes()
            .filter_map(|node| {
                let title = node.text.as_ref()?;
                node.children.first()?;
                Some((
                    title.resolve(&localizer),
                    space_before(node, 0, &AppKitTable, &values.drawn, false),
                ))
            })
            .collect()
    }
    /// The margins of the cards, the gaps around the group headings and their size. A group
    /// that names its own lead in `leads` stands that far from the card above it.
    fn page_rhythm(
        items: &[Item],
        page: CGSize,
        scope: &str,
        leads: &[(String, Spacing)],
        core_gaps: &[(String, u32)],
        findings: &mut Vec<String>,
    ) {
        // The room items take in the column: the cards of the page and its boards (the cards
        // of a board keep their natural width, so the board is what reaches the edges).
        let cards: Vec<&Item> = items
            .iter()
            .filter(|i| (i.is_card() || i.is_board()) && !i.in_card && !i.in_board)
            .collect();
        // `.page { max-width: 760px; margin: 0 auto; padding: 22px 28px }`: the column of the
        // page is centred, so each side is the page margin or half of what the column leaves.
        let side = space(Spacing::Page)
            .max((page.width - f64::from(AppKitTable.metric(Measure::PageColumnMaxWidth))) / 2.0);
        if let Some(left) = cards.iter().map(|c| c.column_edges().0).reduce(f64::min) {
            near(&format!("{scope}: left margin"), left, side, findings);
        }
        if let Some(right) = cards.iter().map(|c| c.column_edges().1).reduce(f64::max) {
            near(
                &format!("{scope}: right margin"),
                page.width - right,
                side,
                findings,
            );
        }
        let overlaps = |a: &Item, b: &Item| {
            a.rect.origin.x < b.right() - 1.0 && b.rect.origin.x < a.right() - 1.0
        };
        for heading in items.iter().filter(|i| i.is_heading() && !i.in_card) {
            let name = format!("{scope}: heading \"{}\"", heading.text);
            near(
                &format!("{name} size"),
                heading.size,
                heading_size(),
                findings,
            );
            // A control on the heading's own line (the search field, the order buttons) is
            // taller than the heading: the gaps are measured from the line, not the text box.
            let beside = |i: &&Item| {
                !i.in_card
                    && !i.is_card()
                    && !overlaps(heading, i)
                    && i.rect.size.width < 400.0
                    && i.rect.size.height > 1.0
                    && i.rect.origin.y < heading.bottom()
                    && i.bottom() > heading.rect.origin.y
            };
            let line_top = items
                .iter()
                .filter(beside)
                .map(|i| i.rect.origin.y)
                .fold(heading.rect.origin.y, f64::min);
            let line_bottom = items
                .iter()
                .filter(beside)
                .map(|i| i.bottom())
                .fold(heading.bottom(), f64::max);
            let below = items
                .iter()
                .filter(|i| !i.in_card && i.rect.origin.y >= line_bottom - 0.5)
                .filter(|i| i.is_card() || !i.text.is_empty())
                .filter(|i| overlaps(heading, i))
                .min_by(|a, b| a.rect.origin.y.total_cmp(&b.rect.origin.y));
            if let Some(card) = below.filter(|i| i.is_card()) {
                // A button or a line between the heading and its card (`.actions`, `.hint`)
                // stands the heading gap from each: the heading's gap is measured to the first.
                let between: Vec<&Item> = items
                    .iter()
                    .filter(|i| {
                        !i.in_card
                            && !i.is_card()
                            && i.rect.size.height > 1.0
                            && i.rect.origin.y >= line_bottom - 0.5
                            && i.bottom() <= card.rect.origin.y + 0.5
                    })
                    .collect();
                let first = between.iter().map(|i| i.rect.origin.y).reduce(f64::min);
                let last = between.iter().map(|i| i.bottom()).reduce(f64::max);
                let expected_gap = core_gaps
                    .iter()
                    .find(|(title, _)| title == &heading.text)
                    .map_or_else(|| space(Spacing::Heading), |(_, gap)| f64::from(*gap));
                near(
                    &format!("{name} to its card"),
                    first.unwrap_or(card.rect.origin.y) - line_bottom,
                    expected_gap,
                    findings,
                );
                if let Some(last) = last {
                    near(
                        &format!("{name} line to its card"),
                        card.rect.origin.y - last,
                        space(Spacing::Heading),
                        findings,
                    );
                }
            }
            let above = items
                .iter()
                .filter(|i| !i.in_card && !i.in_board && i.bottom() <= line_top + 0.5)
                .filter(|i| i.is_card() || i.is_board() || !i.text.is_empty())
                .filter(|i| overlaps(heading, i))
                .max_by(|a, b| a.bottom().total_cmp(&b.bottom()));
            // A board of cards is what stands above the heading, not the cards inside it.
            if let Some(card) = above.filter(|i| i.is_card() || i.is_board()) {
                let declared = leads
                    .iter()
                    .find(|(title, _)| *title == heading.text)
                    .map(|(_, lead)| *lead);
                let owed = if let Some(lead) = declared {
                    space(lead)
                } else if card.class == "TesseraPrefsBannerView" {
                    space(Spacing::Banner)
                } else {
                    space(Spacing::Group)
                };
                near(
                    &format!("{name} from the card above"),
                    line_top - card.bottom(),
                    owed,
                    findings,
                );
            }
        }
    }
    /// The rows of the cards the shared row builder makes.
    fn row_padding(items: &[Item], scope: &str, findings: &mut Vec<String>) {
        for (at, card) in items.iter().enumerate().filter(|(_, i)| i.is_card()) {
            // The rows are the views of the card with nothing but the card above them.
            let inside: Vec<&Item> = items[at + 1..]
                .iter()
                .take_while(|i| i.in_card)
                .filter(|i| {
                    i.rect.origin.x >= card.rect.origin.x - 0.5
                        && i.right() <= card.right() + 0.5
                        && i.rect.origin.y >= card.rect.origin.y - 0.5
                        && i.bottom() <= card.bottom() + 0.5
                })
                .collect();
            let rows: Vec<&&Item> = inside
                .iter()
                .filter(|i| {
                    i.class == "NSView"
                        && (i.rect.size.width - card.rect.size.width).abs() < 0.5
                        && i.rect.size.height > 1.5
                })
                .collect();
            for row in rows {
                let name = format!("{scope}: row at y {:.0}", row.rect.origin.y);
                if row.rect.size.height + 0.5 < row_min_height() {
                    findings.push(format!(
                        "{name}: {:.1} pt tall, at least {} pt",
                        row.rect.size.height,
                        row_min_height()
                    ));
                }
                let within: Vec<&&Item> = inside
                    .iter()
                    .filter(|i| {
                        i.rect.origin.y >= row.rect.origin.y - 0.5
                            && i.bottom() <= row.bottom() + 0.5
                            && !(i.class == "NSView"
                                && (i.rect.size.width - row.rect.size.width).abs() < 0.5)
                            && i.rect.size.width > 1.0
                            && i.rect.size.height > 1.0
                    })
                    .collect();
                // The text column and the picture, not the labels: a label draws its text a few
                // points in from its frame, the views that hold it are placed by the row.
                let leading = within
                    .iter()
                    // A control at the trailing end (a fold's disclosure) is not the picture.
                    .filter(|i| i.rect.origin.x < row.rect.origin.x + row.rect.size.width / 2.0)
                    .filter(|i| i.class != "NSTextField" && !i.class.contains("SimpleLabel"))
                    .map(|i| i.rect.origin.x)
                    .reduce(f64::min);
                if let Some(first) = leading {
                    near(
                        &format!("{name}: padding before the text"),
                        first - row.rect.origin.x,
                        space(Spacing::RowPadH),
                        findings,
                    );
                }
                // Controls at the trailing end; the round buttons of a radio group lead the row.
                let middle = row.rect.origin.x + row.rect.size.width / 2.0;
                let controls = within.iter().filter(|i| {
                    i.rect.origin.x > middle
                        && ["Switch", "PopUp", "NSButton"]
                            .iter()
                            .any(|kind| i.class.contains(kind))
                });
                if let Some(last) = controls.map(|i| i.right()).reduce(f64::max) {
                    near(
                        &format!("{name}: padding after the control"),
                        row.right() - last,
                        space(Spacing::RowPadH),
                        findings,
                    );
                }
                let help = within
                    .iter()
                    .find(|i| i.text.len() > 1 && (i.size - help_size()).abs() < 0.2);
                let title = within
                    .iter()
                    .filter(|i| i.text.len() > 1 && i.size > help_size() + 0.5)
                    .min_by(|a, b| a.rect.origin.y.total_cmp(&b.rect.origin.y));
                // A radio's help stands under the radio text, and a picture sets the height of its
                // row: neither is a title with a help line under it.
                let radio = within.iter().any(|i| {
                    i.class == "NSButton" && i.rect.size.width > 40.0 && i.rect.origin.x < middle
                });
                let picture = within.iter().any(|i| i.class.contains("Diagram"));
                if let (Some(help), Some(title), false, false) = (help, title, radio, picture) {
                    near(
                        &format!("{name}: help indent against its title"),
                        help.rect.origin.x - title.rect.origin.x,
                        0.0,
                        findings,
                    );
                    if row.rect.size.height > row_min_height() + 0.5 {
                        near(
                            &format!("{name}: padding above the title"),
                            title.rect.origin.y - row.rect.origin.y,
                            space(Spacing::RowPadV),
                            findings,
                        );
                    }
                }
            }
        }
    }

    /// The options of a radio row span the row: their lines of help break at the card, not at the
    /// narrowest option.
    fn radio_help_spans_the_row(items: &[Item], scope: &str, findings: &mut Vec<String>) {
        use tessera_ui::preferences::pages::settings_state::SettingsState;
        use tessera_ui::toolkit::component::NodeKind;
        use tessera_ui::toolkit::id::{NodeId, Surface};
        use tessera_ui::view_model::{PreferencesDraft, UiModel};
        use tessera_ui_macos::AppKitProfile;

        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut ui = UiModel::for_locale("en");
        ui.preferences = model();
        let draft = PreferencesDraft::from_model(ui);
        let state = SettingsState::<AppKitProfile>::new(
            NodeId::root(Surface::Preferences)
                .child("window")
                .child("content"),
            SectionId::Application,
            Rc::clone(&localizer),
            Box::new(move || draft.clone()),
        )
        .expect("application page builds");
        let helps: Vec<String> = state
            .tree()
            .nodes()
            .filter(|node| {
                node.children
                    .iter()
                    .any(|child| child.kind == NodeKind::Radio)
            })
            .flat_map(|node| node.children.iter())
            .filter(|node| node.kind == NodeKind::Note)
            .map(|node| {
                node.text
                    .as_ref()
                    .expect("radio help has text")
                    .resolve(&localizer)
            })
            .collect();
        assert!(
            !helps.is_empty(),
            "the application page declares radio help"
        );
        let mut found = 0;
        for (at, card) in items.iter().enumerate().filter(|(_, i)| i.is_card()) {
            let helps = items[at + 1..]
                .iter()
                .take_while(|i| i.in_card)
                .filter(|i| helps.contains(&i.text));
            for help in helps {
                found += 1;
                near(
                    &format!("{scope}: radio help \"{}\" right edge", help.text),
                    card.right() - help.right(),
                    space(Spacing::RowPadH),
                    findings,
                );
            }
        }
        assert_eq!(found, helps.len(), "every declared radio help has a view");
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let adapter = adapter();

        let mut findings = Vec::new();
        for section in SectionId::all().iter().copied() {
            let window = present(&adapter, section);
            settle(&window);
            let (page, items) = page_items(&window);
            let scope = format!("{section:?}");
            page_rhythm(
                &items,
                page,
                &scope,
                &declared_leads(section),
                &declared_titled_child_gaps(section),
                &mut findings,
            );
            if matches!(
                section,
                SectionId::Spacing | SectionId::Application | SectionId::Mouse
            ) {
                row_padding(&items, &scope, &mut findings);
            }
            if section == SectionId::Application {
                radio_help_spans_the_row(&items, &scope, &mut findings);
            }
            window.close();
        }
        assert!(
            findings.is_empty(),
            "{} spacing findings:\n{}",
            findings.len(),
            findings.join("\n")
        );
        println!("test preferences_spacing ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
