// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// A table with a different value for every name, so a name read for another one shows.
#[derive(Clone)]
pub(crate) struct TestTable {
    pub(crate) spacing: HashMap<Spacing, u32>,
    pub(crate) control_size: HashMap<ControlSize, u32>,
    pub(crate) text: HashMap<Text, u32>,
    pub(crate) metric: HashMap<Measure, u32>,
    /// The look whose group the table realizes as one control, if any.
    pub(crate) one_control: Option<Look>,
    pub(crate) row_cards: bool,
}

/// Exhaustive on purpose: a new name fails to compile here until the table gives it a value.
pub(crate) const fn spacing_value(name: Spacing) -> u32 {
    match name {
        Spacing::Page => 21,
        Spacing::Section => 15,
        Spacing::Related => 9,
        Spacing::Tight => 5,
        Spacing::Head => 41,
        Spacing::Banner => 42,
        Spacing::Group => 43,
        Spacing::Heading => 45,
        Spacing::Row => 46,
        Spacing::Help => 47,
        Spacing::HeadingIndent => 48,
        Spacing::RowPadH => 49,
        Spacing::RowPadV => 50,
        Spacing::RuleRowPadH => 51,
        Spacing::CompactIndent => 53,
        Spacing::ControlPadV => 180,
        Spacing::ControlPadH => 181,
        Spacing::Symbol => 331,
        Spacing::PanelInset => 332,
        Spacing::TextInset => 333,
        Spacing::Float => 334,
        Spacing::BelowPagePicture => 339,
        Spacing::NavBand => 335,
        Spacing::ListRowGap => 6,
        Spacing::Stacked => 9051,
        Spacing::InlineOption => 9004,
        Spacing::InlineOptionLine => 340,
        Spacing::Sheet => 337,
        Spacing::SheetHead => 338,
        Spacing::FilterRow => 14,
        Spacing::Caption => 9005,
        Spacing::OptionColumn => 9006,
        Spacing::RowDescription => 9007,
        Spacing::Keycap => 9050,
        Spacing::IconTileGap => 9052,
        Spacing::RowCompact => 336,
        Spacing::PageFoot => 9053,
    }
}

pub(crate) const fn control_size_value(name: ControlSize) -> u32 {
    match name {
        ControlSize::Regular => 32,
        ControlSize::Compact => 26,
    }
}

pub(crate) const fn text_value(name: Text) -> u32 {
    match name {
        Text::Title => 31,
        Text::Brand => 28,
        Text::Heading => 25,
        Text::CardTitle => 9001,
        Text::SheetTitle => 27,
        Text::Body => 19,
        Text::Caption => 16,
        Text::Hint => 10,
        Text::Note => 4,
        Text::Status => 3,
        Text::Subhead => 2,
        Text::Mono => 17,
    }
}

pub(crate) const fn metric_value(name: Measure) -> u32 {
    match name {
        Measure::HeaderGap => 11,
        Measure::MinRowHeight => 44,
        Measure::DescribedRowHeight => 23,
        Measure::SingleRowHeight => 39,
        Measure::AppTileSize => 9008,
        Measure::RuleRowMinHeight => 54,
        Measure::MinTextWidth => 121,
        Measure::RowTextCompressionResistance => 55,
        Measure::ButtonCompressionResistance => 57,
        Measure::SidebarWidth => 200,
        Measure::FooterHeight => 36,
        Measure::ValueWidth => 120,
        Measure::SwatchWidth => 131,
        Measure::NumberBoxWidth => 133,
        Measure::EntryMinWidth => 143,
        Measure::FilterFieldMinWidth => 9009,
        Measure::SelectorWidth => 20,
        Measure::AgentCommandMinWidth => 356,
        Measure::IntroChars => 7311,
        Measure::SliderWidth => 160,
        Measure::SliderPreferredWidth => 97,
        Measure::SliderNarrowWidth => 161,
        Measure::PopupMaxWidth => 320,
        Measure::FormDialogWidth => 520,
        Measure::FormDialogMinHeight => 648,
        Measure::WideDialogWidth => 640,
        Measure::GalleryDialogWidth => 641,
        Measure::CompactInset => 13,
        Measure::CardRadius => 7,
        Measure::CardBorder => 1,
        Measure::CardMinWidth => 122,
        Measure::GalleryCardMinWidth => 123,
        Measure::AreaCardMinWidth => 175,
        Measure::LevelMinWidth => 73,
        Measure::NavRowHeight => 37,
        Measure::NavIconSize => 18,
        Measure::BrandMarkSize => 88,
        Measure::SearchHeight => 35,
        Measure::SearchPopupExtra => 140,
        Measure::TitlebarHeight => 52,
        Measure::SearchResultRows => 8,
        Measure::NavLabelChars => 30,
        Measure::SearchLabelChars => 22,
        Measure::SearchPlaceChars => 1117,
        Measure::SearchEntryChars => 1118,
        Measure::DescriptionChars => 72,
        Measure::RowDescriptionChars => 64,
        Measure::StateTextChars => 24,
        Measure::PageFadeMillis => 171,
        Measure::HudFadeStepMillis => 172,
        Measure::RowHeight => 173,
        Measure::CharPx => 174,
        Measure::MonitorNameMinWidth => 176,
        Measure::MinTarget => 177,
        Measure::PageColumnMaxWidth => 178,
        Measure::Hairline => 179,
        Measure::ParagraphMaxWidth => 311,
        Measure::HealthBar => 341,
        Measure::DropLine => 353,
        Measure::IconSide => 342,
        Measure::StatusItemSide => 343,
        Measure::ToastMaxWidth => 344,
        Measure::ControlHeight => 345,
        Measure::SidebarMaxPercent => 346,
        Measure::FormLabelPercent => 347,
        Measure::HeadingTitleMaxPercent => 348,
        Measure::MarkRadiusPercent => 349,
        Measure::RadioTitleInset => 350,
        Measure::SidebarRowInset => 351,
        Measure::SidebarInset => 12,
        Measure::SidebarIconGap => 352,
        Measure::GroupTitleBand => 183,
        Measure::IdentityCardMinHeight => 9010,
        Measure::LicenseSummaryMinHeight => 9011,
        Measure::LicenseFeatureMinHeight => 9012,
        Measure::FootHelpMinWidth => 9013,
    }
}

pub(crate) fn values<N: Copy + Eq + Hash>(names: &[N], value: fn(N) -> u32) -> HashMap<N, u32> {
    names.iter().map(|name| (*name, value(*name))).collect()
}

impl TestTable {
    pub(crate) fn new() -> Self {
        Self {
            spacing: values(Spacing::ALL, spacing_value),
            control_size: values(ControlSize::ALL, control_size_value),
            text: values(Text::ALL, text_value),
            metric: values(Measure::ALL, metric_value),
            one_control: None,
            row_cards: false,
        }
    }

    /// This table, realizing a group of `look` as one control.
    pub(crate) fn with_one_control(mut self, look: Look) -> Self {
        self.one_control = Some(look);
        self
    }

    /// This table, drawing each form row of a group as a card of its own.
    pub(crate) fn with_row_cards(mut self) -> Self {
        self.row_cards = true;
        self
    }

    pub(crate) fn with_spacing(mut self, name: Spacing, value: u32) -> Self {
        self.spacing.insert(name, value);
        self
    }

    pub(crate) fn with_metric(mut self, name: Measure, value: u32) -> Self {
        self.metric.insert(name, value);
        self
    }

    pub(crate) fn every_value(&self) -> Vec<u32> {
        let spacing = self.spacing.values();
        let control_size = self.control_size.values();
        let text = self.text.values();
        let metric = self.metric.values();
        spacing
            .chain(control_size)
            .chain(text)
            .chain(metric)
            .copied()
            .collect()
    }
}

impl TranslationTable for TestTable {
    fn spacing(&self, name: Spacing) -> u32 {
        self.spacing[&name]
    }
    fn control_size(&self, name: ControlSize) -> u32 {
        self.control_size[&name]
    }
    fn text(&self, name: Text) -> u32 {
        self.text[&name]
    }
    fn metric(&self, name: Measure) -> u32 {
        self.metric[&name]
    }
    fn one_control(&self, look: Look) -> bool {
        self.one_control == Some(look)
    }
    fn row_cards(&self) -> bool {
        self.row_cards
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(tessera_ui::toolkit::names::Measure::RuleRowMinHeight)
            + self.metric(tessera_ui::toolkit::names::Measure::Hairline)
    }
    fn page_head_in_list(&self) -> bool {
        true
    }
    fn shell_frame(&self, role: tessera_ui::toolkit::layout::ShellFrame) -> u32 {
        match role {
            tessera_ui::toolkit::layout::ShellFrame::PageBlock => 22,
            tessera_ui::toolkit::layout::ShellFrame::TreeGap => {
                self.spacing(tessera_ui::toolkit::names::Spacing::Tight)
            }
            tessera_ui::toolkit::layout::ShellFrame::SelectorMargin
            | tessera_ui::toolkit::layout::ShellFrame::SelectorHeight => 0,
        }
    }
}

pub(crate) const fn size(width: u32, height: u32) -> Size {
    Size { width, height }
}

pub(crate) fn viewport(width: u32, height: u32, compact: bool) -> Viewport {
    Viewport {
        size: size(width, height),
        compact,
    }
}

/// The intrinsic size the system would measure for a control, scaled by the text scale and
/// wrapped onto lines when it does not fit the width it is given.
pub(crate) fn measure_at(scale_percent: u32) -> impl Fn(&TreeNode, u32) -> Size {
    move |node, limit| {
        let (width, height) = match node.kind {
            NodeKind::Switch | NodeKind::Radio => (44, 24),
            NodeKind::Button
            | NodeKind::FieldButton
            | NodeKind::Chip
            | NodeKind::Link
            | NodeKind::ShortcutRecorder => (96, 28),
            NodeKind::Entry | NodeKind::TextField | NodeKind::Number | NodeKind::Choice => {
                (180, 28)
            }
            NodeKind::Diagram | NodeKind::Preview | NodeKind::AreaBoard => (240, 160),
            _ => (160, 20),
        };
        let width = width * scale_percent / 100;
        let height = height * scale_percent / 100
            + if node.kind == NodeKind::ListRow {
                2 * spacing_value(Spacing::RowPadV)
            } else {
                0
            };
        let limit = limit.max(1);
        if node.kind == NodeKind::Preview {
            // A picture keeps its shape when it is capped: it shrinks, it does not wrap.
            let shown = width.min(limit);
            size(shown, height * shown / width)
        } else if width > limit {
            size(limit, height * width.div_ceil(limit))
        } else {
            size(width, height)
        }
    }
}

pub(crate) fn outline(frames: &[Frame]) -> String {
    frames
        .iter()
        .map(|frame| {
            let Rect {
                x,
                y,
                width,
                height,
            } = frame.rect;
            format!("{} {x},{y} {width}x{height}\n", frame.id)
        })
        .collect()
}

pub(crate) fn frame_of<'a>(frames: &'a [Frame], id: &NodeId) -> &'a Rect {
    &frames
        .iter()
        .find(|frame| &frame.id == id)
        .unwrap_or_else(|| panic!("no frame for {id}"))
        .rect
}

pub(crate) fn intersects(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

/// The properties every resolved tree has: a frame per laid-out node, all inside the
/// viewport, and no two siblings of the flow overlapping.
pub(crate) fn assert_properties(tree: &Tree, frames: &[Frame], viewport: Viewport) {
    for frame in frames {
        let rect = frame.rect;
        assert!(
            rect.x + rect.width <= viewport.size.width
                && rect.y + rect.height <= viewport.size.height,
            "{} leaves the viewport: {rect:?}",
            frame.id
        );
    }
    for parent in tree.nodes() {
        let in_flow: Vec<&Frame> = parent
            .children
            .iter()
            .filter(|child| child.layout.region != Region::Overlay)
            .filter_map(|child| frames.iter().find(|frame| frame.id == child.id))
            .collect();
        for (index, first) in in_flow.iter().enumerate() {
            for second in &in_flow[index + 1..] {
                assert!(
                    !intersects(&first.rect, &second.rect),
                    "{} overlaps {}",
                    first.id,
                    second.id
                );
            }
        }
    }
}

/// The preferences reference tree, which holds every kind of control a page has.
pub(crate) fn preferences_tree() -> Tree {
    reference_trees()
        .into_iter()
        .find(|tree| tree.root().id.surface() == Surface::Preferences)
        .expect("the reference trees hold the preferences surface")
}

/// A tall viewport: a page taller than the window scrolls, so height is not what the
/// reference cases check.
pub(crate) fn reference_viewport(compact: bool) -> Viewport {
    if compact {
        viewport(400, 3000, true)
    } else {
        viewport(1000, 3000, false)
    }
}

pub(crate) fn reference_frames(
    compact: bool,
    direction: Direction,
    scale_percent: u32,
) -> Vec<Frame> {
    solve(
        &preferences_tree(),
        &TestTable::new(),
        reference_viewport(compact),
        direction,
        &DrawnValues::DEFAULT,
        measure_at(scale_percent),
    )
}

pub(crate) fn spec(kind: NodeKind) -> LayoutSpec {
    LayoutSpec::of(kind)
}

pub(crate) fn leaf(parent: &NodeId, name: &'static str, layout: LayoutSpec) -> TreeNode {
    TreeNode::new(parent.child(name), NodeKind::Button).with_layout(layout)
}

pub(crate) fn fixed_measure(width: u32, height: u32) -> impl Fn(&TreeNode, u32) -> Size {
    move |_, _| size(width, height)
}

pub(crate) fn surface_root() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

/// Two groups under a window; `b` is last, so nothing is placed after it.
pub(crate) fn two_groups(b_gap: Spacing) -> (Tree, NodeId, NodeId) {
    let window = surface_root();
    let a = window.child("a");
    let b = window.child("b");
    let group = |id: &NodeId, gap: Spacing| {
        TreeNode::new(id.clone(), NodeKind::Group)
            .with_layout(LayoutSpec {
                gap: Some(gap),
                ..spec(NodeKind::Group)
            })
            .with_children([
                leaf(id, "first", spec(NodeKind::Button)),
                leaf(id, "second", spec(NodeKind::Button)),
            ])
    };
    let root = TreeNode::new(window, NodeKind::Window)
        .with_layout(LayoutSpec {
            gap: None,
            ..spec(NodeKind::Window)
        })
        .with_children([group(&a, Spacing::Related), group(&b, b_gap)]);
    (Tree::new(root).expect("ids nest"), a, b)
}

pub(crate) fn changed_ids(before: &[Frame], after: &[Frame]) -> Vec<String> {
    before
        .iter()
        .zip(after)
        .filter(|(old, new)| old.rect != new.rect)
        .map(|(old, _)| old.id.to_string())
        .collect()
}

/// A row of four children, one per way a size is given.
pub(crate) fn sizing_row() -> (Tree, [NodeId; 4]) {
    let row_id = surface_root();
    let ids = ["value", "rest", "quarter", "other"].map(|name| row_id.child(name));
    let sized = |index: usize, size: SizeRule| {
        TreeNode::new(ids[index].clone(), NodeKind::Button).with_layout(LayoutSpec {
            size,
            ..spec(NodeKind::Button)
        })
    };
    let root = TreeNode::new(row_id, NodeKind::Window)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Stretch,
            gap: None,
            pad: None,
            ..spec(NodeKind::Window)
        })
        .with_children([
            sized(0, SizeRule::Metric(Measure::ValueWidth)),
            sized(1, SizeRule::Fill),
            sized(
                2,
                SizeRule::Fraction(1, NonZeroU16::new(4).expect("four is not zero")),
            ),
            sized(3, SizeRule::Fill),
        ]);
    (Tree::new(root).expect("ids nest"), ids)
}

/// A row of a long label and a second node, solved at 300 wide inside the row pads.
pub(crate) fn label_row(second: TreeNode, row: &NodeId) -> (Vec<Frame>, NodeId) {
    let window = surface_root();
    let label = TreeNode::new(row.child("label"), NodeKind::Info).with_layout(spec(NodeKind::Info));
    let root = TreeNode::new(window, NodeKind::Window).with_child(
        TreeNode::new(row.clone(), NodeKind::ListRow)
            .with_layout(spec(NodeKind::ListRow))
            .with_children([label, second]),
    );
    let measure = |node: &TreeNode, limit: u32| {
        let width = if node.kind == NodeKind::Info {
            500
        } else {
            200
        };
        size(width.min(limit), 20 * width.div_ceil(limit.max(1)))
    };
    let frames = solve(
        &Tree::new(root).expect("ids nest"),
        &TestTable::new(),
        viewport(300 + row_pad_inline(), 300, false),
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        measure,
    );
    (frames, row.child("second"))
}

/// What a list row takes from its width on both sides: the side pad twice.
pub(crate) fn row_pad_inline() -> u32 {
    2 * DrawnValues::list_row().padding.inline
}

pub(crate) fn table_gap() -> u32 {
    TestTable::new().spacing(Spacing::Row)
}

// The outlines are regenerated by writing `outline(&reference_frames(..))` of each case.
pub(crate) const GOLDEN_LIGHT: &str = include_str!("golden/light.txt");

pub(crate) const GOLDEN_COMPACT: &str = include_str!("golden/compact.txt");

pub(crate) const GOLDEN_RTL: &str = include_str!("golden/rtl.txt");

pub(crate) const GOLDEN_TEXT_150: &str = include_str!("golden/text_150.txt");
