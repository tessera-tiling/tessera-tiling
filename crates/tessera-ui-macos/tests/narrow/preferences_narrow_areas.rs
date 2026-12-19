// SPDX-License-Identifier: GPL-3.0-or-later
//! The Areas page breaks for the width and the layout table is one column led by the monitor name.
//!
//! The preferences window on a work area at or under `COMPACT_WIDTH`, measured on the live
//! AppKit views. No Mac offers such a
//! screen, so the adapter is told a narrower work area (`set_work_area_width_for_test`).
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through before the run loop can draw it. Needs a macOS
//! session with a window server. Each case builds its own adapter; a name on the command line
//! runs only the cases it matches.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {

    use crate::narrow_form::*;
    use objc2::rc::Retained;

    use objc2_app_kit::{
        NSAccessibility, NSButton, NSPopUpButton, NSStackView, NSTextField,
        NSUserInterfaceLayoutOrientation, NSView, NSWindow,
    };
    use objc2_foundation::NSRect;

    use tessera_ui::preferences::navigation::SectionId;

    use tessera_i18n::Localizer;
    use tessera_ui_macos::AppKitRuntimeAdapter;

    /// The labels (`NSTextField`) among `view`'s direct children, in order, with their frames.
    fn child_labels(view: &NSView) -> Vec<(String, NSRect)> {
        view.subviews()
            .iter()
            .filter_map(|child| {
                let field = child.downcast_ref::<NSTextField>()?;
                Some((field.stringValue().to_string(), rect(&child)))
            })
            .collect()
    }

    /// The monitor name of a cell line and the frame of what carries it: a label directly in
    /// the line, or one in the head (icon and name) the stacked matrix puts there. The frame
    /// is the name column, which `.cell::before{min-width:64px}` sizes.
    fn named_head(line: &NSView) -> Option<(String, NSRect)> {
        line.subviews().iter().find_map(|child| {
            if let Some(field) = child.downcast_ref::<NSTextField>() {
                return Some((field.stringValue().to_string(), rect(&child)));
            }
            let (text, _) = child_labels(&child).into_iter().next()?;
            Some((text, rect(&child)))
        })
    }

    /// The area and the monitor a cell sets, read from its accessibility label: "Active layout in {area}
    /// on {monitor}", or "Active layout in {area}" when one monitor makes the
    /// monitor go without saying. `None` for a label of another kind.
    fn area_and_monitor(label: &str) -> Option<(String, Option<String>)> {
        let localizer = Localizer::with_locale("en");
        let named = localizer.text_with(
            "ui-areas-layout-in-use-for-on",
            &tessera_i18n::FluentArgs::from_iter([("area", "{area}"), ("monitor", "{monitor}")]),
        );
        let (lead, rest) = named.split_once("{area}")?;
        let (between, tail) = rest.split_once("{monitor}")?;
        let rest = label.strip_prefix(lead.trim_end())?.trim_start();
        if let Some((area, monitor)) = rest
            .strip_suffix(tail)
            .and_then(|rest| rest.rsplit_once(between))
        {
            return Some((area.trim().to_owned(), Some(monitor.trim().to_owned())));
        }
        Some((rest.trim().to_owned(), None))
    }

    /// The cell pop-ups of the Layouts page, in the order of the page, each with the area and
    /// the monitor it sets.
    fn cell_popups(window: &NSWindow) -> Vec<(Retained<NSView>, String, Option<String>)> {
        found(window, "NSPopUpButton")
            .into_iter()
            .filter(|view| !view.isHiddenOrHasHiddenAncestor())
            .filter_map(|view| {
                let label = view.accessibilityLabel()?.to_string();
                let (area, monitor) = area_and_monitor(&label)?;
                Some((view, area, monitor))
            })
            .collect()
    }

    /// The cards stand as many a line as the core's rule says, including in compact form.
    fn the_areas_board_holds_the_cards_the_core_says_a_line(
        adapter: &AppKitRuntimeAdapter,
    ) -> Vec<String> {
        use tessera_ui::preferences::pages::areas::board_layout;
        use tessera_ui::toolkit::layout::{Size, Viewport};
        let localizer = Localizer::with_locale("en");
        let mut broken = Vec::new();
        for width in [TIGHT, COMPACT] {
            let window = open(adapter, width, SectionId::Session);
            let content = rect(&window.contentView().expect("content"));
            // The board is the view the page names "Areas"; the cards are what it holds.
            let board = found(&window, "NSView").into_iter().find(|view| {
                view.accessibilityLabel()
                    .is_some_and(|label| label.to_string() == localizer.text("ui-areas-area"))
            });
            let Some(board) = board else {
                broken.push(format!("width {width}: no board of area cards"));
                close(&window);
                continue;
            };
            let frame = rect(&board);
            if frame.origin.x < -0.5 || frame.origin.x + frame.size.width > content.size.width + 0.5
            {
                broken.push(format!("width {width}: the board leaves the page"));
            }
            let cards: Vec<Retained<NSView>> = board.subviews().iter().collect();
            if cards.len() < 2 {
                broken.push(format!(
                    "width {width}: {} card, none to compare",
                    cards.len()
                ));
                close(&window);
                continue;
            }
            let expected = board_layout(
                Viewport {
                    size: Size {
                        width: frame.size.width as u32,
                        height: 0,
                    },
                    compact: width <= COMPACT,
                },
                cards.len(),
            )
            .columns;
            let rects: Vec<NSRect> = cards.iter().map(|card| rect(card)).collect();
            let right = frame.origin.x + frame.size.width;
            let first = rects[0];
            let mut on_first_line = 0;
            for (index, card) in rects.iter().enumerate() {
                if card.origin.x < frame.origin.x - 0.5
                    || card.origin.x + card.size.width > right + 0.5
                {
                    broken.push(format!(
                        "width {width}: card {index} does not fit the board"
                    ));
                }
                // A card is on the first card's line when their heights overlap.
                if card.origin.y < first.origin.y + first.size.height
                    && first.origin.y < card.origin.y + card.size.height
                {
                    on_first_line += 1;
                }
            }
            // A card the line makes taller keeps its parts one under the other, as the core
            // stands them: the room is left under the last, not spread between them.
            for (index, card) in cards.iter().enumerate() {
                let Some(stack) = card
                    .subviews()
                    .iter()
                    .find_map(|view| view.downcast::<NSStackView>().ok())
                else {
                    continue;
                };
                let mut parts: Vec<NSRect> = stack
                    .arrangedSubviews()
                    .iter()
                    .filter(|part| !part.isHidden())
                    .map(|part| part.frame())
                    .collect();
                parts.sort_by(|a, b| b.max_y().total_cmp(&a.max_y()));
                for pair in parts.windows(2) {
                    let gap = pair[0].origin.y - pair[1].max_y();
                    if gap > 12.0 {
                        broken.push(format!(
                            "width {width}: card {index} spreads its parts ({gap} pt between two)"
                        ));
                    }
                }
            }
            if on_first_line != expected {
                broken.push(format!(
                    "width {width}: {on_first_line} cards on the first line, the core says {expected}"
                ));
            }
            close(&window);
        }
        broken
    }

    /// The filter stands under the title of the list, as wide as it. The controls of a window
    /// row stand under its name.
    fn the_areas_head_and_window_rows_stack(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let localizer = Localizer::with_locale("en");
        let mut broken = Vec::new();
        let window = open(adapter, TIGHT, SectionId::Session);
        let spoken = localizer.text("ui-areas-search");
        let search = found(&window, "NSTextField")
            .into_iter()
            .find(|field| {
                field
                    .accessibilityLabel()
                    .is_some_and(|label| label.to_string() == spoken)
                    && !field.isHiddenOrHasHiddenAncestor()
            })
            .filter(|search| {
                superview(search).is_some_and(|head| {
                    head.downcast_ref::<NSStackView>().is_some_and(|head| {
                        head.orientation() == NSUserInterfaceLayoutOrientation::Vertical
                            && head.arrangedSubviews().count() == 2
                    })
                })
            });
        match search.as_ref() {
            None => broken.push("the filter is not under the title of the list".to_owned()),
            Some(search) => {
                let head = superview(search).expect("a head");
                if (rect(search).size.width - rect(&head).size.width).abs() > 1.0 {
                    broken.push("the filter is not as wide as its line".to_owned());
                }
                let title = head.subviews().iter().next().expect("the title");
                if rect(search).origin.y >= rect(&title).origin.y {
                    broken.push("the filter is not under the title".to_owned());
                }
            }
        }
        // Each window row: the check box that selects the window, then the "Move to…" pop-up
        // under it. (A row with no other area to move to has no pop-up.)
        let select = localizer.text("ui-areas-select-hint");
        let switches: Vec<_> = found(&window, "NSButton")
            .into_iter()
            .filter(|switch| {
                switch.downcast_ref::<NSPopUpButton>().is_none()
                    && !switch.isHiddenOrHasHiddenAncestor()
                    && switch
                        .accessibilityLabel()
                        .is_some_and(|label| label.to_string() == select)
            })
            .collect();
        if switches.is_empty() {
            broken.push("no window row".to_owned());
        }
        let mut placed = 0;
        for switch in &switches {
            // The row holds two groups: what it says (the check box stands in it) and its
            // controls.
            let Some(row) = superview(switch).and_then(|says| superview(&says)) else {
                continue;
            };
            let mut popups = Vec::new();
            all_of_class(&row, "NSPopUpButton", &mut popups);
            for popup in popups.iter().filter(|p| !p.isHiddenOrHasHiddenAncestor()) {
                placed += 1;
                if rect(popup).max_y() > rect(switch).origin.y + 0.5 {
                    broken.push("a window row's pop-up is not under its check box".to_owned());
                }
                if rect(popup).origin.x < rect(switch).origin.x {
                    broken.push("a window row's pop-up starts before its check box".to_owned());
                }
            }
        }
        if placed == 0 {
            broken.push("no window row has a pop-up to place".to_owned());
        }
        close(&window);
        broken
    }

    /// The where-to-use table stacks its lines in one column: every cell starts at one x, one
    /// line under the other, and each monitor name is at least `Measure::MonitorNameMinWidth` wide.
    fn the_where_to_use_table_stacks_in_one_column(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        let window = open(adapter, COMPACT, SectionId::Layouts);
        let cells = cell_popups(&window);
        if cells.len() < 2 {
            broken.push("fewer than two cells in the table".to_owned());
        }
        let first = cells.first().map(|(view, ..)| rect(view));
        let name_min = f64::from(tessera_ui::toolkit::layout::TranslationTable::metric(
            &tessera_ui_tables::macos::AppKitTable,
            tessera_ui::toolkit::names::Measure::MonitorNameMinWidth,
        ));
        for (view, area, _) in &cells {
            let frame = rect(view);
            if first.is_some_and(|first| (frame.origin.x - first.origin.x).abs() > 0.5) {
                broken.push(format!(
                    "a cell of area {area} does not start at the table's x"
                ));
            }
            let line = superview(view).expect("a cell pop-up sits in its line");
            match named_head(&line) {
                Some((name, frame)) if frame.size.width + 0.5 < name_min => {
                    broken.push(format!(
                        "the name {name} is {:.1} pt wide",
                        frame.size.width
                    ));
                }
                Some(_) => {}
                None => broken.push(format!("a cell of area {area} has no monitor name")),
            }
        }
        // One line each: no two cells share a height.
        for (index, (view, ..)) in cells.iter().enumerate() {
            for (other, ..) in &cells[index + 1..] {
                if (rect(view).origin.y - rect(other).origin.y).abs() < 1.0 {
                    broken.push("two cells share a line".to_owned());
                }
            }
        }
        close(&window);
        broken
    }

    /// No monitor header; each area is a column of one line per monitor, every pop-up
    /// inside the page.
    fn the_layout_table_is_one_column(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        let window = open(adapter, COMPACT, SectionId::Layouts);
        let content = rect(&window.contentView().expect("content"));
        let mut by_area: Vec<(String, Vec<NSRect>)> = Vec::new();
        for view in found(&window, "NSPopUpButton") {
            // The Areas page holds the same sentence on its cards: only the page on screen counts.
            if view.isHiddenOrHasHiddenAncestor() {
                continue;
            }
            let Some(popup) = view.downcast_ref::<NSPopUpButton>() else {
                continue;
            };
            let Some(label) = popup.accessibilityLabel().map(|label| label.to_string()) else {
                continue;
            };
            let Some((area, _)) = area_and_monitor(&label) else {
                continue;
            };
            let frame = rect(&view);
            if frame.origin.x + frame.size.width > content.origin.x + content.size.width + 0.5 {
                broken.push(format!("a pop-up of area {area} leaves the page"));
            }
            match by_area.iter_mut().find(|(name, _)| *name == area) {
                Some((_, frames)) => frames.push(frame),
                None => by_area.push((area, vec![frame])),
            }
        }
        if by_area.is_empty() {
            broken.push("no cell pop-up in the table".to_owned());
        }
        for (area, frames) in &by_area {
            if frames.len() < 2 {
                broken.push(format!("area {area} has one cell"));
                continue;
            }
            // One line per monitor: distinct heights.
            for pair in frames.windows(2) {
                if (pair[0].origin.y - pair[1].origin.y).abs() < 10.0 {
                    broken.push(format!("area {area}: two cells on one line"));
                }
            }
        }
        // No header names the monitors above the table.
        let heads: Vec<_> = found(&window, "NSImageView")
            .into_iter()
            .filter(|image| {
                image
                    .accessibilityLabel()
                    .is_some_and(|label| label.to_string() == "display")
            })
            .collect();
        if !heads.is_empty() {
            broken.push("the monitor header is still drawn".to_owned());
        }
        close(&window);
        broken
    }

    /// Every cell line starts with its monitor's name, before its pop-up; with one
    /// monitor no cell carries a name.
    fn each_cell_is_led_by_its_monitor_name(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        let window = open(adapter, COMPACT, SectionId::Layouts);
        let cells = cell_popups(&window);
        if cells.is_empty() {
            broken.push("no cell pop-up in the table".to_owned());
        }
        // `cell_popups` drops a pop-up with no label: a cell without a name would go unseen.
        let areas = model().workspace_layout_rows.len();
        let monitors = model().outputs;
        if cells.len() != areas * monitors.len() {
            broken.push(format!(
                "{} cells for {areas} areas on {} monitors ({} expected)",
                cells.len(),
                monitors.len(),
                areas * monitors.len()
            ));
        }
        // The cells of an area stand in the order of the monitors of the model.
        let mut seen: Vec<(String, usize)> = Vec::new();
        for (view, area, named) in &cells {
            let index = match seen.iter_mut().find(|(name, _)| name == area) {
                Some((_, count)) => {
                    *count += 1;
                    *count - 1
                }
                None => {
                    seen.push((area.clone(), 1));
                    0
                }
            };
            let Some(monitor) = monitors.get(index) else {
                broken.push(format!("area {area} has more cells than monitors"));
                continue;
            };
            if named.as_deref() != Some(monitor.as_str()) {
                broken.push(format!(
                    "the cell of {monitor} for area {area} is named for {named:?}"
                ));
            }
            let line = superview(view).expect("a cell pop-up sits in its line");
            let cell = rect(view);
            match named_head(&line).as_ref() {
                Some((text, frame)) => {
                    if text != monitor.as_str() {
                        broken.push(format!("the cell of {monitor} starts with {text:?}"));
                    }
                    if frame.origin.x + frame.size.width > cell.origin.x + 0.5 {
                        broken.push(format!("the name {monitor} is not before its pop-up"));
                    }
                }
                None => broken.push(format!("the cell of {monitor} has no name before it")),
            }
        }
        close(&window);
        // A single column: the area's name suffices.
        configure(adapter, single_monitor_model);
        let window = open(adapter, COMPACT, SectionId::Layouts);
        let cells = cell_popups(&window);
        if cells.is_empty() {
            broken.push("no cell pop-up with one monitor".to_owned());
        }
        if cells.len() != areas {
            broken.push(format!(
                "{} cells with one monitor for {areas} areas",
                cells.len()
            ));
        }
        for (view, ..) in &cells {
            let line = superview(view).expect("a cell pop-up sits in its line");
            if named_head(&line).is_some() {
                broken.push("a single monitor still names its cells".to_owned());
            }
        }
        close(&window);
        configure(adapter, model);
        broken
    }

    /// The cycle of the Layouts page and the card of the layout shown stand one under the other
    /// in the compact form (the core declares `Compact::Stack` on the split) and side by side in
    /// the wide one.
    fn the_layouts_cycle_stacks_over_the_card(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let localizer = Localizer::with_locale("en");
        let mut broken = Vec::new();
        for width in [
            COMPACT,
            tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width(),
        ] {
            let stacked = width == COMPACT;
            let window = open(adapter, width, SectionId::Layouts);
            // The cycle ends in the button that adds a layout, which stands in its column.
            let add = localizer.text("ui-layouts-add-layout");
            let add = add.trim_end_matches('…');
            let cycle = found(&window, "NSButton").into_iter().find(|view| {
                !view.isHiddenOrHasHiddenAncestor()
                    && view.downcast_ref::<NSButton>().is_some()
                    // The add row draws its words itself: the name of the button is its label.
                    && view
                        .accessibilityLabel()
                        .is_some_and(|name| name.to_string().starts_with(add))
            });
            // The card is what holds the stepper of the sample windows.
            let sample = found(&window, "NSTextField").into_iter().find(|view| {
                !view.isHiddenOrHasHiddenAncestor()
                    && view.downcast_ref::<NSTextField>().is_some_and(|label| {
                        label.stringValue().to_string()
                            == localizer.text("ui-layouts-sample-windows")
                    })
            });
            let (Some(cycle), Some(sample)) = (cycle.clone(), sample.clone()) else {
                broken.push(format!(
                    "width {width}: no cycle or no card of the layout (button {}, label {})",
                    cycle.is_some(),
                    sample.is_some()
                ));
                close(&window);
                continue;
            };
            let (cycle, sample) = (rect(&cycle), rect(&sample));
            // The origin is the bottom left: under the cycle is a top at or under its bottom.
            let under = sample.origin.y + sample.size.height <= cycle.origin.y + 0.5;
            let beside = sample.origin.x >= cycle.origin.x + cycle.size.width - 0.5;
            if stacked && !under {
                broken.push(format!(
                    "width {width}: the card ({sample:?}) is not under the cycle ({cycle:?}); \
                     the core declares one column, so the split must stack"
                ));
            }
            if !stacked && !beside {
                broken.push(format!(
                    "width {width}: the wide form puts the card ({sample:?}) beside the \
                     cycle ({cycle:?})"
                ));
            }
            close(&window);
        }
        broken
    }

    fn window_titles_stay_on_one_line(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let mut broken = Vec::new();
        for width in [430, 1000] {
            let window = open(adapter, width, SectionId::Session);
            let fields = found(&window, "NSTextField");
            let Some(title) = fields.iter().find(|view| {
                view.downcast_ref::<NSTextField>().is_some_and(|field| {
                    field.stringValue().to_string().starts_with("Firefox wind")
                }) && !view.isHiddenOrHasHiddenAncestor()
            }) else {
                broken.push(format!("width {width}: no Firefox window title"));
                close(&window);
                continue;
            };
            let field = title.downcast_ref::<NSTextField>().expect("title label");
            let shown = field.stringValue().to_string();
            if shown.chars().count() > 41 {
                broken.push(format!(
                    "width {width}: the title is longer than 40: {shown}"
                ));
            }
            if field.maximumNumberOfLines() != 1 || rect(title).size.height > 20.0 {
                broken.push(format!("width {width}: the title wraps: {:?}", rect(title)));
            }
            close(&window);
        }
        broken
    }

    pub fn main() {
        let cases: [Case; 7] = [
            (
                "window_titles_stay_on_one_line",
                window_titles_stay_on_one_line,
            ),
            (
                "the_areas_board_holds_the_cards_the_core_says_a_line",
                the_areas_board_holds_the_cards_the_core_says_a_line,
            ),
            (
                "the_areas_head_and_window_rows_stack",
                the_areas_head_and_window_rows_stack,
            ),
            (
                "the_layout_table_is_one_column",
                the_layout_table_is_one_column,
            ),
            (
                "the_where_to_use_table_stacks_in_one_column",
                the_where_to_use_table_stacks_in_one_column,
            ),
            (
                "each_cell_is_led_by_its_monitor_name",
                each_cell_is_led_by_its_monitor_name,
            ),
            (
                "the_layouts_cycle_stacks_over_the_card",
                the_layouts_cycle_stacks_over_the_card,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
