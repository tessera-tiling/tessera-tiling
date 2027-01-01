// SPDX-License-Identifier: GPL-3.0-or-later
//! Every Preferences page, swept in each of its session states at both widths and in both
//! schemes, laid out by the resolver with each system's translation table, keeps the layout
//! invariants and the reading order.

use std::collections::HashMap;

use rstest::rstest;
use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::rows::LINE_ROW;
use tessera_ui::toolkit::component::{Look, NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Direction, LayoutSpec, Rect, Size, TranslationTable, Viewport, WindowSpec,
    solve_with_last_lines,
};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::{Design, Platform, SectionId};
use tessera_ui_tables::adwaita::Libadwaita;
use tessera_ui_tables::gtk::{GnomeHig, XfceGreybird};
use tessera_ui_tables::iced::IcedTable;
use tessera_ui_tables::macos::AppKitTable;
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::{
    PeerFacts, PeerInventory, layout_violations, order_violations, sweep,
};

struct Kinds;

impl Profile for Kinds {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = 3;
    fn role(kind: NodeKind) -> NodeKind {
        kind
    }
    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

/// The size a toolkit gives `node` in a room `limit` wide: the text it shows at 7 px per character
/// on 20 px lines, and for a control no less than the system's minimum target `least` square,
/// as every system sizes its native controls.
fn measure(node: &TreeNode, limit: u32, least: u32, localizer: &Localizer) -> Size {
    let limit = limit.max(1);
    let run = node
        .text
        .as_ref()
        .filter(|_| shows_text(node.kind))
        .map_or(0, |text| text.resolve(localizer).chars().count() as u32)
        * 7;
    // A toolkit ends text past the lines its node allows with an ellipsis.
    let lines = node
        .layout
        .lines
        .map_or(u32::MAX, |lines| u32::from(lines.get()));
    let text = Size {
        width: run.min(limit),
        height: 20 * run.div_ceil(limit).clamp(1, lines),
    };
    let control = matches!(
        node.kind,
        NodeKind::NavItem
            | NodeKind::Search
            | NodeKind::Chip
            | NodeKind::Button
            | NodeKind::FieldButton
            | NodeKind::MenuButton
            | NodeKind::ShortcutRecorder
            | NodeKind::Choice
            | NodeKind::Entry
            | NodeKind::TextField
            | NodeKind::Number
            | NodeKind::Switch
            | NodeKind::Radio
            | NodeKind::Color
            | NodeKind::Link
    );
    if control {
        Size {
            width: text.width.max(least),
            height: text.height.max(least),
        }
    } else {
        text
    }
}

/// Whether a node of `kind` draws its text; a picture or a swatch carries it for assistive
/// technologies only, and is as large as its system draws it.
fn shows_text(kind: NodeKind) -> bool {
    !matches!(
        kind,
        NodeKind::Diagram | NodeKind::Preview | NodeKind::Color | NodeKind::AreaBoard
    )
}

/// A library that realizes every node at the frame the resolver gives it.
pub(crate) struct Resolved<'a> {
    pub(crate) rects: HashMap<NodeId, Rect>,
    viewport: Viewport,
    drawn: &'a DrawnValues,
    least: u32,
    localizer: Localizer,
}

impl PeerInventory for Resolved<'_> {
    type Role = NodeKind;
    fn peer(&self, id: &NodeId) -> Option<PeerFacts<NodeKind>> {
        Some(PeerFacts {
            role: NodeKind::Group,
            accessible_name: String::new(),
            rect: *self.rects.get(id)?,
            state: tessera_ui::toolkit::component::NodeState::None,
            selected: None,
            enabled: true,
        })
    }
    fn viewport(&self) -> Viewport {
        self.viewport
    }
    fn drawn(&self) -> &DrawnValues {
        self.drawn
    }
    fn measure(&self, node: &TreeNode, width: u32) -> Size {
        measure(node, width, self.least, &self.localizer)
    }
    fn tolerance(&self) -> u32 {
        1
    }
    fn last_line(&self, node: &TreeNode, width: u32) -> Option<Size> {
        last_line(node, width, &self.localizer)
    }
    fn localizer(&self) -> Localizer {
        Localizer::with_locale("en")
    }
}

/// The last line of `node`'s text in a room `width` wide, as [`measure`] breaks it; `None` for a
/// node that shows no text.
fn last_line(node: &TreeNode, width: u32, localizer: &Localizer) -> Option<Size> {
    (measure(node, u32::MAX, 0, localizer).width > 0).then(|| Size {
        width: last_line_width(node, width, localizer),
        height: 20,
    })
}

pub(crate) fn resolved<'a>(
    tree: &Tree,
    table: &impl TranslationTable,
    viewport: Viewport,
    drawn: &'a DrawnValues,
    locale: &str,
) -> Resolved<'a> {
    let localizer = Localizer::with_locale(locale);
    let least = table.metric(Measure::MinTarget);
    let rects = solve_with_last_lines(
        tree,
        table,
        viewport,
        Direction::Ltr,
        drawn,
        |node, width| measure(node, width, least, &localizer),
        &|node, width| last_line(node, width, &localizer),
    )
    .into_iter()
    .map(|frame| (frame.id, frame.rect))
    .collect();
    Resolved {
        rects,
        viewport,
        drawn,
        least,
        localizer,
    }
}

/// Every layout invariant and reading-order violation of `tree` solved in `viewport`, each
/// prefixed with `place`.
pub(crate) fn judged(
    tree: &Tree,
    table: &impl TranslationTable,
    viewport: Viewport,
    drawn: &DrawnValues,
    place: &str,
) -> Vec<String> {
    let inventory = resolved(tree, table, viewport, drawn, "en");
    layout_violations::<Kinds>(tree, table, &inventory)
        .into_iter()
        .map(|violation| format!("{:?}: {}", violation.invariant, violation.message))
        .chain(order_violations(tree, &inventory))
        .map(|violation| format!("{place}: {violation}"))
        .collect()
}

fn violations(table: &impl TranslationTable, drawn: &DrawnValues) -> Vec<String> {
    [Platform::Linux, Platform::MacOs, Platform::Windows]
        .into_iter()
        .flat_map(|platform| sweep::<Kinds>(platform).map(move |page| (platform, page)))
        .flat_map(|(platform, page)| {
            let place = format!(
                "{platform:?} {:?} {:?} at {} ({:?})",
                page.section, page.state, page.viewport.size.width, page.scheme
            );
            judged(&page.tree, table, page.viewport, drawn, &place)
        })
        .collect()
}

#[rstest]
#[case::gnome_hig(|| violations(&GnomeHig, &DrawnValues::for_design(Design::Gnome)))]
#[case::libadwaita(|| violations(&Libadwaita, &DrawnValues::for_design(Design::Gnome)))]
#[case::xfce_greybird(|| violations(&XfceGreybird, &DrawnValues::for_design(Design::Xfce)))]
#[case::qt(|| violations(&tessera_ui_tables::qt::QtTable::REFERENCE, &DrawnValues::for_design(Design::Kde)))]
#[case::appkit(|| violations(&AppKitTable, &DrawnValues::for_design(Design::MacOs)))]
#[case::win32(|| violations(&Win32Translation, &DrawnValues::for_design(Design::Windows)))]
#[case::iced(|| violations(&IcedTable, &DrawnValues::DEFAULT))]
fn every_swept_page_keeps_the_layout_invariants(#[case] swept: fn() -> Vec<String>) {
    assert_eq!(swept(), Vec::<String>::new());
}

/// The headings of `node` and the content between them, in reading order: a node with a heading
/// names its level and id, a leaf without one is content.
fn reading(node: &TreeNode, out: &mut Vec<Option<(u8, NodeId)>>) {
    use tessera_ui::toolkit::component::HeadingLevel;
    if let Some(level) = node.heading {
        let rank = match level {
            HeadingLevel::One => 1,
            HeadingLevel::Two => 2,
            HeadingLevel::Three => 3,
        };
        out.push(Some((rank, node.id.clone())));
    } else if node.children.is_empty() {
        out.push(None);
    }
    for child in &node.children {
        reading(child, out);
    }
}

/// A heading heads content: no heading stands directly over another of its own level or a
/// higher one, with nothing of its own between them.
#[test]
fn no_heading_stands_directly_over_a_heading_of_its_rank() {
    let stacked: Vec<String> = [Platform::Linux, Platform::MacOs, Platform::Windows]
        .into_iter()
        .flat_map(|platform| sweep::<Kinds>(platform).map(move |page| (platform, page)))
        .flat_map(|(platform, page)| {
            let mut order = Vec::new();
            reading(page.tree.root(), &mut order);
            order
                .windows(2)
                .filter_map(|pair| match pair {
                    [Some((above, first)), Some((below, second))] if below <= above => Some(
                        format!("{platform:?} {:?}: {first} over {second}", page.section),
                    ),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    assert_eq!(stacked, Vec::<String>::new());
}

/// The width of the last line `node` wraps to in a room `width` wide, as [`measure`] breaks it.
fn last_line_width(node: &TreeNode, width: u32, localizer: &Localizer) -> u32 {
    let width = width.max(1);
    let run = measure(node, u32::MAX, 0, localizer).width;
    let lines = run.div_ceil(width).max(1);
    // Past the lines the node allows, the last one is full and ends with an ellipsis.
    match node.layout.lines {
        Some(cap) if lines > u32::from(cap.get()) => width,
        _ => run - (lines - 1) * width,
    }
}

/// The inline phrases that run on in the last line of the sentence before them, in every swept
/// page: how many were checked, and each one that stands elsewhere when it fits there.
fn run_ons(table: &impl TranslationTable, drawn: &DrawnValues) -> (usize, Vec<String>) {
    // In English the hint of the layout cycle fits one line of its column.
    let localizer = Localizer::with_locale("de");
    let mut checked = 0;
    let mut wrong = Vec::new();
    for platform in [Platform::Linux, Platform::MacOs, Platform::Windows] {
        for page in sweep::<Kinds>(platform) {
            let inventory = resolved(&page.tree, table, page.viewport, drawn, "de");
            for node in page.tree.nodes() {
                for pair in node.children.windows(2) {
                    let [text, phrase] = pair else { continue };
                    if !matches!(
                        (text.id.name(), phrase.id.name()),
                        (Some("before-alt"), Some("alt")) | (Some("sentence"), Some("more"))
                    ) {
                        continue;
                    }
                    let (Some(t), Some(p)) = (
                        inventory.rects.get(&text.id),
                        inventory.rects.get(&phrase.id),
                    ) else {
                        continue;
                    };
                    let last = last_line_width(text, t.width, &localizer);
                    if t.height <= 20 || last + p.width > t.width {
                        continue;
                    }
                    checked += 1;
                    let inside = p.x >= t.x + last
                        && p.x + p.width <= t.x + t.width
                        && p.y + 20 >= t.y + t.height
                        && p.y + p.height <= t.y + t.height;
                    if !inside {
                        wrong.push(format!(
                            "{platform:?} {:?} at {}: {} at {p:?} is not in the last line of {} at {t:?}",
                            page.section, page.viewport.size.width, phrase.id, text.id
                        ));
                    }
                }
            }
        }
    }
    (checked, wrong)
}

/// A phrase declared to run on in a wrapping sentence stands in the sentence's last line,
/// right of its text, whenever it fits there: it never takes a line of its own.
#[rstest]
#[case::libadwaita(|| run_ons(&Libadwaita, &DrawnValues::for_design(Design::Gnome)))]
#[case::xfce_greybird(|| run_ons(&XfceGreybird, &DrawnValues::for_design(Design::Xfce)))]
fn an_inline_phrase_runs_on_in_the_last_line_of_its_sentence(
    #[case] swept: fn() -> (usize, Vec<String>),
) {
    let (checked, wrong) = swept();
    assert_eq!(wrong, Vec::<String>::new());
    assert!(
        checked > 0,
        "no swept sentence wraps before a phrase that fits its last line"
    );
}

/// Every text and button of a row with a long name, a long description and a button that leaves
/// the row, touches the button or has no room, at each window width from 360 to 1200: in a row
/// that stacks in the narrow form and in one that keeps its line.
fn cut_row_texts(table: &impl TranslationTable, drawn: &DrawnValues) -> Vec<String> {
    let mut wrong = Vec::new();
    for (form, layout) in [
        ("stacks", LayoutSpec::of(NodeKind::ListRow)),
        ("keeps", LINE_ROW),
    ] {
        let id = NodeId::root(Surface::Preferences).child("row");
        let text = TreeNode::new(id.child("description"), NodeKind::Note).with_text(
            TextRef::verbatim("priority 10 · Changes window-margins, window-margin-size"),
        );
        let button = TreeNode::new(id.child("use"), NodeKind::Button)
            .with_text(TextRef::verbatim("Use now"));
        let row = TreeNode::new(id.clone(), NodeKind::ListRow)
            .with_layout(layout)
            .with_text(TextRef::verbatim("docked at the desk in the office"))
            .with_children([text.clone(), button.clone()]);
        let root = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Group);
        let tree = Tree::new(root.with_child(row)).expect("the row builds");
        for width in 360..=1200 {
            let size = Size { width, height: 800 };
            let viewport = Viewport {
                size,
                compact: WindowSpec::PREFERENCES.viewport(size).compact,
            };
            let solved = resolved(&tree, table, viewport, drawn, "en");
            let [row, text, button] = [&id, &text.id, &button.id].map(|id| solved.rects[id]);
            let stacked = button.y >= text.y + text.height;
            let holds = |part: Rect| {
                part.x >= row.x
                    && part.x + part.width <= row.x + row.width
                    && part.y + part.height <= row.y + row.height
            };
            // The name stands over the description, in the same column.
            let whole = button.width >= 49 && text.width >= 49 && text.y >= row.y + 20;
            let apart = stacked || text.x + text.width <= button.x;
            let turned = stacked == (viewport.compact && form == "stacks");
            if !(holds(text) && holds(button) && whole && apart && turned) {
                wrong.push(format!(
                    "{form} at {width}: row {row:?}, text {text:?}, button {button:?}"
                ));
            }
        }
    }
    wrong
}

/// A row that carries its description shows its name, its description and its whole button at
/// every width, and turns into a column in the narrow form unless it declares that it keeps its
/// line.
#[rstest]
#[case::gnome_hig(|| cut_row_texts(&GnomeHig, &DrawnValues::for_design(Design::Gnome)))]
#[case::libadwaita(|| cut_row_texts(&Libadwaita, &DrawnValues::for_design(Design::Gnome)))]
#[case::xfce_greybird(|| cut_row_texts(&XfceGreybird, &DrawnValues::for_design(Design::Xfce)))]
#[case::appkit(|| cut_row_texts(&AppKitTable, &DrawnValues::for_design(Design::MacOs)))]
#[case::win32(|| cut_row_texts(&Win32Translation, &DrawnValues::for_design(Design::Windows)))]
#[case::iced(|| cut_row_texts(&IcedTable, &DrawnValues::DEFAULT))]
fn a_row_shows_its_name_its_description_and_its_button_at_every_width(
    #[case] cut: fn() -> Vec<String>,
) {
    assert_eq!(cut(), Vec::<String>::new());
}

fn welcome_violations(table: &impl TranslationTable, drawn: &DrawnValues) -> Vec<String> {
    let mut problems = Vec::new();
    for platform in [Platform::Linux, Platform::MacOs, Platform::Windows] {
        for (tree, viewport, scheme) in
            tessera_ui_test_support::conformance::welcome_sweep(platform)
        {
            problems.extend(judged(
                &tree,
                table,
                viewport,
                drawn,
                &format!("{platform:?} {scheme:?} {}", viewport.size.width),
            ));
        }
    }
    problems
}
#[rstest]
#[case::gnome_hig(|| welcome_violations(&GnomeHig, &DrawnValues::for_design(Design::Gnome)))]
#[case::libadwaita(|| welcome_violations(&Libadwaita, &DrawnValues::for_design(Design::Gnome)))]
#[case::xfce_greybird(|| welcome_violations(&XfceGreybird, &DrawnValues::for_design(Design::Xfce)))]
#[case::appkit(|| welcome_violations(&AppKitTable, &DrawnValues::for_design(Design::MacOs)))]
#[case::win32(|| welcome_violations(&Win32Translation, &DrawnValues::for_design(Design::Windows)))]
#[case::iced(|| welcome_violations(&IcedTable, &DrawnValues::DEFAULT))]
fn welcome_window_keeps_the_layout_invariants(#[case] swept: fn() -> Vec<String>) {
    assert_eq!(swept(), Vec::<String>::new());
}

/// The pages whose texts may take a second line, in the languages with the longest ones: what
/// breaks a layout invariant, cuts the line under a layout or parts the keys of a chord, and how
/// many of these lines and chords were seen.
fn long_languages(table: &impl TranslationTable, drawn: &DrawnValues) -> (Vec<String>, [usize; 2]) {
    let mut wrong = Vec::new();
    let mut seen = [0, 0];
    for platform in [Platform::Linux, Platform::MacOs, Platform::Windows] {
        let pages = sweep::<Kinds>(platform)
            .filter(|page| matches!(page.section, SectionId::Layouts | SectionId::Mouse));
        for page in pages {
            for locale in ["de", "fr", "ru"] {
                let solved = resolved(&page.tree, table, page.viewport, drawn, locale);
                let width = page.viewport.size.width;
                let place = format!(
                    "{platform:?} {:?} {:?} {locale} at {width}",
                    page.section, page.state
                );
                // Each library makes its sidebar as wide as the names in it (`sidebar_width`).
                let broken = layout_violations::<Kinds>(&page.tree, table, &solved)
                    .into_iter()
                    .filter(|it| !it.message.contains("\"sidebar\""));
                wrong.extend(
                    broken.map(|it| format!("{place}: {:?}: {}", it.invariant, it.message)),
                );
                for node in page.tree.nodes() {
                    let Some(rect) = solved.rects.get(&node.id) else {
                        continue;
                    };
                    if node.id.name() == Some("in-use") {
                        seen[0] += 1;
                        let run = measure(node, u32::MAX, 0, &solved.localizer).width;
                        if rect.height < 20 * run.div_ceil(rect.width.max(1)) {
                            wrong.push(format!("{place}: {} is cut at {rect:?}", node.id));
                        }
                    }
                    if node.id.to_string().ends_with("drag-modifier/keys") {
                        let caps = node
                            .children
                            .iter()
                            .filter(|part| part.look == Look::Keycap);
                        let tops: Vec<u32> = caps.map(|cap| solved.rects[&cap.id].y).collect();
                        seen[1] += usize::from(tops.len() > 1);
                        if tops.windows(2).any(|pair| pair[0] != pair[1]) {
                            wrong.push(format!("{place}: a chord stands on lines {tops:?}"));
                        }
                    }
                }
            }
        }
    }
    (wrong, seen)
}

/// A layout says where it is in use in full, and a chord keeps its keys on one line, in every
/// system and in both forms, and no row or card around them breaks.
#[rstest]
#[case::gnome_hig(|| long_languages(&GnomeHig, &DrawnValues::for_design(Design::Gnome)))]
#[case::libadwaita(|| long_languages(&Libadwaita, &DrawnValues::for_design(Design::Gnome)))]
#[case::xfce_greybird(|| long_languages(&XfceGreybird, &DrawnValues::for_design(Design::Xfce)))]
#[case::qt(|| long_languages(&tessera_ui_tables::qt::QtTable::REFERENCE, &DrawnValues::for_design(Design::Kde)))]
#[case::appkit(|| long_languages(&AppKitTable, &DrawnValues::for_design(Design::MacOs)))]
#[case::win32(|| long_languages(&Win32Translation, &DrawnValues::for_design(Design::Windows)))]
#[case::iced(|| long_languages(&IcedTable, &DrawnValues::DEFAULT))]
fn long_languages_keep_layouts_and_mouse_whole(#[case] swept: fn() -> (Vec<String>, [usize; 2])) {
    let (wrong, seen) = swept();
    assert_eq!(wrong, Vec::<String>::new());
    assert!(
        seen.iter().all(|count| *count > 0),
        "lines in use and chords seen: {seen:?}"
    );
}
