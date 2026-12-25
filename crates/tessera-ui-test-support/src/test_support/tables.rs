// SPDX-License-Identifier: GPL-3.0-or-later
//! The translation tables and tree edits the probe runs a provider through: [`ProbeTable`],
//! [`TestTable`], [`FlatTable`], and the restructured and poisoned trees.

use std::fmt::Debug;

use crate::toolkit::component::{NodeKind, Tree};
use crate::toolkit::design_values::DesignValues;
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::id::NodeId;
use crate::toolkit::names::{ControlSize, Measure, Spacing, Text};

use super::DRAWN_PROBE;

/// A table that gives each name of the four enums of [`TranslationTable`] its own value (its
/// place in `ALL`, in a range of its own per enum), so a name that resolves to another
/// name's value, or to none, shows at run time.
///
/// [`TranslationTable`]: crate::toolkit::layout::TranslationTable
pub struct ProbeTable;

impl ProbeTable {
    fn value<T: PartialEq>(all: &[T], base: u32, name: &T) -> u32 {
        let index = all.iter().position(|n| n == name);
        base + u32::try_from(index.expect("the name is missing from its ALL list")).unwrap()
    }
}

impl crate::toolkit::layout::TranslationTable for ProbeTable {
    fn spacing(&self, name: Spacing) -> u32 {
        Self::value(Spacing::ALL, 1000, &name)
    }
    fn control_size(&self, name: ControlSize) -> u32 {
        Self::value(ControlSize::ALL, 2000, &name)
    }
    fn text(&self, name: Text) -> u32 {
        Self::value(Text::ALL, 3000, &name)
    }
    fn metric(&self, name: Measure) -> u32 {
        Self::value(Measure::ALL, 4000, &name)
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(crate::toolkit::names::Measure::RuleRowMinHeight)
            + self.metric(crate::toolkit::names::Measure::Hairline)
    }
    fn one_control(&self, _look: crate::toolkit::component::Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn page_head_in_list(&self) -> bool {
        true
    }
    fn shell_frame(&self, role: crate::toolkit::layout::ShellFrame) -> u32 {
        match role {
            crate::toolkit::layout::ShellFrame::PageBlock => 22,
            crate::toolkit::layout::ShellFrame::TreeGap => {
                self.spacing(crate::toolkit::names::Spacing::Tight)
            }
            crate::toolkit::layout::ShellFrame::SelectorMargin
            | crate::toolkit::layout::ShellFrame::SelectorHeight => 0,
        }
    }
}

/// Reference values shared by layout tests: the product design values, and for the metrics
/// only a native library measures (`DesignValues::metric` is `None`) the neutral values below.
/// A suite that needs another value wraps this table and overrides only that one.
pub struct TestTable;

impl crate::toolkit::layout::TranslationTable for TestTable {
    fn spacing(&self, name: Spacing) -> u32 {
        DesignValues::spacing(name)
    }

    fn control_size(&self, name: ControlSize) -> u32 {
        DesignValues::control_size(name)
    }

    fn text(&self, name: Text) -> u32 {
        DesignValues::text(name)
    }

    fn metric(&self, name: Measure) -> u32 {
        DesignValues::metric(name).unwrap_or_else(|| match name {
            Measure::HeaderGap => 0,
            Measure::SliderNarrowWidth => 96,
            Measure::GroupTitleBand => 22,
            Measure::NavRowHeight | Measure::SearchHeight => 34,
            Measure::NavIconSize => 16,
            Measure::TitlebarHeight => 47,
            Measure::SearchResultRows => 8,
            _ => unreachable!("DesignValues owns every other measure"),
        })
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(crate::toolkit::names::Measure::RuleRowMinHeight)
            + self.metric(crate::toolkit::names::Measure::Hairline)
    }
    fn one_control(&self, _look: crate::toolkit::component::Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn page_head_in_list(&self) -> bool {
        true
    }
    fn shell_frame(&self, role: crate::toolkit::layout::ShellFrame) -> u32 {
        match role {
            crate::toolkit::layout::ShellFrame::PageBlock => 22,
            crate::toolkit::layout::ShellFrame::TreeGap => {
                self.spacing(crate::toolkit::names::Spacing::Tight)
            }
            crate::toolkit::layout::ShellFrame::SelectorMargin
            | crate::toolkit::layout::ShellFrame::SelectorHeight => 0,
        }
    }
}

/// A table that gives every name of a kind one value, so a fixture's arithmetic stays readable;
/// a few names may stand out with `with_*`. For tests that isolate one rule from the product
/// scale of [`TestTable`].
#[derive(Clone, Debug)]
pub struct FlatTable {
    spacing: u32,
    control_size: u32,
    text: u32,
    metric: u32,
    spacings: Vec<(Spacing, u32)>,
    texts: Vec<(Text, u32)>,
    metrics: Vec<(Measure, u32)>,
}

impl FlatTable {
    /// One value per kind: spacing, control size, text line, metric.
    #[must_use]
    pub const fn new(spacing: u32, control_size: u32, text: u32, metric: u32) -> Self {
        Self {
            spacing,
            control_size,
            text,
            metric,
            spacings: Vec::new(),
            texts: Vec::new(),
            metrics: Vec::new(),
        }
    }

    /// The spacing of one name stands out.
    #[must_use]
    pub fn with_spacing(mut self, name: Spacing, value: u32) -> Self {
        self.spacings.push((name, value));
        self
    }

    /// The line of one text role stands out.
    #[must_use]
    pub fn with_text(mut self, name: Text, value: u32) -> Self {
        self.texts.push((name, value));
        self
    }

    /// One measure stands out.
    #[must_use]
    pub fn with_metric(mut self, name: Measure, value: u32) -> Self {
        self.metrics.push((name, value));
        self
    }
}

impl crate::toolkit::layout::TranslationTable for FlatTable {
    fn spacing(&self, name: Spacing) -> u32 {
        self.spacings
            .iter()
            .find_map(|(n, v)| (*n == name).then_some(*v))
            .unwrap_or(self.spacing)
    }

    fn control_size(&self, _: ControlSize) -> u32 {
        self.control_size
    }

    fn text(&self, name: Text) -> u32 {
        self.texts
            .iter()
            .find_map(|(n, v)| (*n == name).then_some(*v))
            .unwrap_or(self.text)
    }

    fn metric(&self, name: Measure) -> u32 {
        self.metrics
            .iter()
            .find_map(|(n, v)| (*n == name).then_some(*v))
            .unwrap_or(self.metric)
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(crate::toolkit::names::Measure::RuleRowMinHeight)
            + self.metric(crate::toolkit::names::Measure::Hairline)
    }
    fn one_control(&self, _look: crate::toolkit::component::Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn page_head_in_list(&self) -> bool {
        true
    }
    fn shell_frame(&self, role: crate::toolkit::layout::ShellFrame) -> u32 {
        match role {
            crate::toolkit::layout::ShellFrame::PageBlock => 22,
            crate::toolkit::layout::ShellFrame::TreeGap => {
                self.spacing(crate::toolkit::names::Spacing::Tight)
            }
            crate::toolkit::layout::ShellFrame::SelectorMargin
            | crate::toolkit::layout::ShellFrame::SelectorHeight => 0,
        }
    }
}

/// Every name `TranslationTable` resolves (all of [`all_names`](super::all_names) but `Color`, which a library
/// translates in its own language: CSS, QML) with the value `table` gives it.
pub fn resolve_names(
    table: &impl crate::toolkit::layout::TranslationTable,
) -> Vec<((&'static str, String), u32)> {
    fn of<T: Debug + Copy>(
        enum_name: &'static str,
        all: &[T],
        resolve: impl Fn(T) -> u32,
    ) -> Vec<((&'static str, String), u32)> {
        all.iter()
            .map(|&name| ((enum_name, format!("{name:?}")), resolve(name)))
            .collect()
    }
    [
        of("Spacing", Spacing::ALL, |n| table.spacing(n)),
        of("ControlSize", ControlSize::ALL, |n| table.control_size(n)),
        of("Text", Text::ALL, |n| table.text(n)),
        of("Measure", Measure::ALL, |n| table.metric(n)),
    ]
    .concat()
}

/// Every answer `table` gives: each name of [`resolve_names`], each [`ShellFrame`] role, whether
/// each [`Look`] is one control (1) or not (0), and the row cards, page head and rule row step.
///
/// [`ShellFrame`]: crate::toolkit::layout::ShellFrame
/// [`Look`]: crate::toolkit::component::Look
pub fn table_answers(
    table: &impl crate::toolkit::layout::TranslationTable,
) -> Vec<((&'static str, String), u32)> {
    use strum::IntoEnumIterator;

    let mut answers = resolve_names(table);
    answers.extend(
        crate::toolkit::layout::ShellFrame::iter()
            .map(|role| (("ShellFrame", format!("{role:?}")), table.shell_frame(role))),
    );
    answers.extend(crate::toolkit::component::Look::iter().map(|look| {
        (
            ("OneControl", format!("{look:?}")),
            u32::from(table.one_control(look)),
        )
    }));
    answers.extend([
        (("RowCards", String::new()), u32::from(table.row_cards())),
        (
            ("PageHeadInList", String::new()),
            u32::from(table.page_head_in_list()),
        ),
        (("RuleRowStep", String::new()), table.rule_row_step()),
    ]);
    answers
}

/// Asserts that `wrapper` gives every answer of the `inner` table it wraps (see
/// [`table_answers`]), except the `overrides` it declares: an override is a whole kind
/// (`"Text"`) or one name of it (`"Measure::AreaCardMinWidth"`).
pub fn assert_wrapper_forwards(
    wrapper: &impl crate::toolkit::layout::TranslationTable,
    inner: &impl crate::toolkit::layout::TranslationTable,
    overrides: &[&str],
) {
    let overridden = |(kind, name): &(&str, String)| {
        overrides
            .iter()
            .any(|o| *o == *kind || *o == format!("{kind}::{name}"))
    };
    let keep = |answers: Vec<((&'static str, String), u32)>| -> Vec<_> {
        answers
            .into_iter()
            .filter(|(key, _)| !overridden(key))
            .collect()
    };
    crate::assert_eq!(keep(table_answers(wrapper)), keep(table_answers(inner)));
}

/// The probe conformance tests use this helper to compare realized output under the default
/// and probe drawn values.
///
/// `realize(tree, values)` builds the library's realized output (the CSS, the QML properties,
/// the native frame values) of every node and returns it with the node's id, in tree order.
/// The probe then asserts that
///
/// 1. the output is deterministic,
/// 2. a different structure (`other`) gives a different output, and
/// 3. `DrawnValues::PROBE` changes the output of every node except `unchanged`, the nodes
///    that draw nothing from `DrawnValues` (each is named, and must in fact stay equal).
pub fn assert_probe_changes_output<R: PartialEq + Debug>(
    realize: impl Fn(&Tree, &DrawnValues) -> Vec<(crate::toolkit::id::NodeId, R)>,
    tree: &Tree,
    other: &Tree,
    unchanged: &[crate::toolkit::id::NodeId],
) {
    let base = realize(tree, &DrawnValues::DEFAULT);
    assert!(!base.is_empty(), "the realized tree has no node");
    assert!(
        base == realize(tree, &DrawnValues::DEFAULT),
        "realizing the same tree twice differs"
    );
    assert!(
        base != realize(other, &DrawnValues::DEFAULT),
        "a different structure gives the same realized output"
    );
    let probed = realize(tree, &DRAWN_PROBE);
    assert_eq!(
        base.len(),
        probed.len(),
        "DrawnValues changed the node count"
    );
    let mut changed = 0;
    for ((id, before), (probed_id, after)) in base.iter().zip(&probed) {
        assert_eq!(id, probed_id, "DrawnValues changed the node order");
        if unchanged.contains(id) {
            assert!(
                before == after,
                "{id:?} is listed as unchanged but changed: {before:?} -> {after:?}"
            );
        } else {
            assert!(before != after, "{id:?} ignores DrawnValues: {before:?}");
            changed += 1;
        }
    }
    assert!(changed > 0, "DrawnValues::PROBE changed no node");
}

/// The second reference tree: the nodes and ids of `tree`, with another structure.
/// Siblings run in reverse order, every axis flips, the alignment turns (Start, End, Center,
/// Stretch, Start), the span flips, and a node changes group: Content and Footer swap; Header,
/// Sidebar and Overlay join Content. Size rules change kind: Intrinsic and Control become Fill,
/// Fill and Fraction become Intrinsic, AtLeast becomes AtMost, and AtMost and Metric become
/// AtLeast. A node whose size comes only from its SizeRule (a dialog's AtMost) changes too.
/// A library that realizes the structure from the resolver moves nearly every node; one that
/// keeps a native layout does not. A layout preview and a diagram also carry the probe's
/// drawn values (aspect, cap, grid, strokes), so the drawing itself differs.
pub fn restructured(tree: &Tree) -> Tree {
    use crate::toolkit::component::TreeNode;
    use crate::toolkit::layout::{Align, Axis, Region, SizeRule, Span};

    fn turn(mut node: TreeNode) -> TreeNode {
        let layout = &mut node.layout;
        layout.axis = match layout.axis {
            Axis::Horizontal => Axis::Vertical,
            Axis::Vertical => Axis::Horizontal,
        };
        layout.align = match layout.align {
            Align::Start => Align::End,
            Align::End => Align::Center,
            Align::Center => Align::Stretch,
            Align::Stretch => Align::Start,
        };
        layout.span = match layout.span {
            Span::Content => Span::Full,
            Span::Full => Span::Content,
        };
        layout.region = match layout.region {
            Region::Content => Region::Footer,
            Region::Header | Region::Sidebar | Region::Footer | Region::Overlay => Region::Content,
        };
        layout.size = match layout.size {
            SizeRule::Intrinsic | SizeRule::Control(_) => SizeRule::Fill,
            SizeRule::Fill | SizeRule::Fraction(..) => SizeRule::Intrinsic,
            SizeRule::AtLeast(measure) => SizeRule::AtMost(measure),
            SizeRule::AtMost(measure) | SizeRule::Metric(measure) => SizeRule::AtLeast(measure),
        };
        // A text that ends at its own limit does not follow the width of its surface.
        layout.wrap_at = layout.wrap_at.map(|limit| match limit {
            Measure::IntroChars => Measure::DescriptionChars,
            _ => Measure::IntroChars,
        });
        // A drawing carries the values it was built with (the core builds it from
        // `DrawnValues::DEFAULT`), so the second tree carries the probe's: a library that
        // draws from the node then differs on the node itself.
        let probe = DRAWN_PROBE;
        if let Some(frame) = node.preview.as_mut() {
            if let Some(spacing) = frame.spacing {
                // The margins picture is as wide as the screen frame and as tall as it asks.
                let width = probe.screen.width;
                let height = crate::preview::screen_frame_height(width, spacing.menu_bar, &probe);
                frame.aspect = f64::from(height) / f64::from(width);
                frame.cap_width = Some(f64::from(width));
            } else {
                let area = probe.preview.area;
                frame.aspect = f64::from(area.height()) / f64::from(area.width());
                frame.cap_width = frame.cap_width.map(|_| f64::from(area.width()));
            }
        }
        if let Some(diagram) = node.diagram.as_mut() {
            diagram.width = probe.diagram.width;
            diagram.height = probe.diagram.height;
            diagram.frame_radius = probe.diagram.frame_radius;
            diagram.stroke = probe.diagram.stroke;
            diagram.dash = probe.diagram.dash;
        }
        node.children = node.children.into_iter().rev().map(turn).collect();
        node
    }
    Tree::new(turn(tree.root().clone())).expect("the ids and their nesting do not change")
}

/// `tree` with the domain key of every id and every text rewritten to a value that exists in no
/// catalog, id or table of a library. A library realizes this tree and reads the ids and texts
/// off it; one that repeats a name or an id it knows from elsewhere differs from it.
/// Pass the result to [`assert_names_follow_tree`](crate::conformance::assert_names_follow_tree).
pub fn poisoned(tree: &Tree) -> Tree {
    use crate::toolkit::component::{TextRef, TreeNode};

    fn key(key: &str) -> String {
        format!("poisoned-{key}")
    }

    fn poison(mut node: TreeNode) -> TreeNode {
        node.id = node.id.rekeyed(key);
        node.choices = node.choices.iter().map(|id| id.rekeyed(key)).collect();
        node.described_by = node.described_by.iter().map(|id| id.rekeyed(key)).collect();
        let label = node.id.to_string();
        let say = |field: &str| TextRef::verbatim(format!("{label} {field}"));
        for (field, slot) in [
            ("text", &mut node.text),
            ("name", &mut node.accessible_name),
            ("reason", &mut node.disabled_reason),
            ("summary", &mut node.summary),
            ("attention", &mut node.attention),
            ("subject", &mut node.subject),
            ("unit", &mut node.unit),
            ("value", &mut node.value_text),
        ] {
            if slot.is_some() {
                *slot = Some(say(field));
            }
        }
        for (index, option) in node.options.iter_mut().enumerate() {
            option.text = say(&format!("option {index}"));
            if option.accessible_name.is_some() {
                option.accessible_name = Some(say(&format!("option {index} name")));
            }
        }
        node.children = node.children.into_iter().map(poison).collect();
        node
    }
    Tree::new(poison(tree.root().clone())).expect("every id changes alike, so the nesting holds")
}

/// The readings of one probe (`before`: the reference tree with `DrawnValues::DEFAULT`, `after`:
/// [`restructured`] with `DrawnValues::PROBE`) without the nodes the probe cannot move, read
/// from the tree and the readings. No library lists these as exceptions; pass the result to
/// [`assert_probe_follows`](crate::conformance::assert_probe_follows).
///
/// - The root: the probe viewport is fixed, so its place and size never change and it draws
///   nothing from `DrawnValues`; there is nothing the probe could move.
/// - A node that is not presented: an empty rect in both readings, so there is nothing to
///   move and no pixels to read (a closed search list).
/// - A node the system places (a dialog, its question): only its position is left out, by
///   reading `after` at the place of `before`. Its size, its CSS and its drawn values are
///   still held, so a window that ignores the node's layout is still reported.
pub fn probe_scope<D: Clone>(
    tree: &Tree,
    before: &[crate::conformance::Realized<D>],
    after: &[crate::conformance::Realized<D>],
) -> (
    Vec<crate::conformance::Realized<D>>,
    Vec<crate::conformance::Realized<D>>,
) {
    use crate::conformance::Realized;

    let find = |reading: &'_ [Realized<D>], id: &NodeId| {
        reading.iter().find(|r| r.id == *id).map(|r| r.rect)
    };
    let empty = |rect: Option<crate::toolkit::layout::Rect>| {
        rect.is_some_and(|rect| rect.width == 0 || rect.height == 0)
    };
    let skipped =
        |id: &NodeId| *id == tree.root().id || (empty(find(before, id)) && empty(find(after, id)));
    let kept = |reading: &[Realized<D>]| -> Vec<Realized<D>> {
        reading
            .iter()
            .filter(|r| !skipped(&r.id))
            .cloned()
            .collect()
    };
    let before = kept(before);
    let mut after = kept(after);
    for now in &mut after {
        let placed_by_the_system = tree
            .get(&now.id)
            .is_some_and(|node| matches!(node.kind, NodeKind::Dialog | NodeKind::Question));
        if let (true, Some(then)) = (placed_by_the_system, find(&before, &now.id)) {
            now.rect.x = then.x;
            now.rect.y = then.y;
        }
    }
    (before, after)
}
