// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD: the thumbnail of the layout a notice names, then the lines that say it.
//! Every text is a catalog id with its arguments, so a language switch needs no new tree.
//!
//! One tree shape serves both kinds of notice. A layout card has a thumbnail, a title (the
//! layout name) and, when it has one, a detail line. A plain notice (an error, a warning) is a
//! finished string: its tree has no thumbnail and the string is its title. In both the root
//! carries the whole announcement on one line, the text a screen reader speaks.
//!
//! Neither a size nor a colour is declared here: the card, its padding, its type and the
//! thumbnail are [`DrawnValues::hud`], which a provider only converts to its unit. Every text on
//! the card names its type ([`DrawnText`]): one without it takes the ink of the desktop theme.
//!
//! [`DrawnValues::hud`]: crate::toolkit::drawn::DrawnValues::hud

use crate::hud::{HudMessage, HudNotice, HudPictureSource};
use crate::preferences::{layout_entry, layout_message};
use crate::preview::tiles::{HUD_SAMPLE_WINDOWS, thumbnail_miniature};
use crate::toolkit::component::{
    Level, Miniature, NodeKind, Symbol, TextArg, TextRef, Tree, TreeNode,
};
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::layout::{Align, Axis, LayoutSpec, Region};
use crate::toolkit::names::{DrawnText, Spacing};
use tessera_core::layout::LayoutId;

/// What the thumbnail of `layout` draws: the `thumb(layoutId, 4)`, four windows
/// whatever the count the second line says. The windows of a floating layout float: they are
/// the miniature's floating pieces and nothing is tiled.
fn miniature(layout: LayoutId) -> Miniature {
    thumbnail_miniature(layout, HUD_SAMPLE_WINDOWS)
}

/// One line of the card, in the drawn text `style`: the title and the detail differ in size,
/// weight and colour, which [`DrawnValues::text`] holds.
///
/// [`DrawnValues::text`]: crate::toolkit::drawn::DrawnValues::text
fn line(lines: &NodeId, name: &'static str, text: TextRef, style: DrawnText) -> TreeNode {
    TreeNode::new(lines.child(name), NodeKind::Info)
        .with_text(text)
        .with_drawn_text(style)
}

/// The ids of the card's lines under the `lines` group, shared by the tree and [`HudParts`].
const MARK: &str = "mark";
const LINES: &str = "lines";
const TITLE: &str = "title";
const DETAIL: &str = "detail";

/// The tree of the HUD `notice` announces. The thumbnail is keyed by the layout it draws and
/// carries its miniature, so a new layout is a new node; a notice that names no layout has no
/// thumbnail.
pub fn hud(notice: &HudNotice) -> Tree {
    build(notice, true, None)
}

/// What a screen reader hears: who speaks, how bad it is, then the announcement. The answer to a
/// shortcut comes with every press, so it is the announcement alone.
fn spoken(notice: &HudNotice) -> TextRef {
    let id = match notice.level {
        Level::Warning => "hud-spoken-warning",
        Level::Failure => "hud-spoken-error",
        Level::Info | Level::Success
            if (notice.unasked || notice.actions.is_some())
                && !notice.text.contains(crate::APP_NAME) =>
        {
            "hud-spoken"
        }
        Level::Info | Level::Success => return notice.refs.summary.clone(),
    };
    TextRef::new(tessera_i18n::Message::from_bundle(id))
        .arg("text", TextArg::Text(notice.refs.summary.clone()))
}

fn swap_comparison(
    root: &NodeId,
    current: &HudPictureSource,
    suggested: &HudPictureSource,
) -> TreeNode {
    let id = root.child("comparison");
    let picture =
        |key: &str, source: &HudPictureSource, caption: &'static str, description: &'static str| {
            let group = id.keyed("sample", key);
            let (mut sample, name) = match source {
                HudPictureSource::BuiltIn(layout) => (
                    thumbnail_miniature(*layout, HUD_SAMPLE_WINDOWS),
                    TextRef::new(layout_message(*layout)),
                ),
                HudPictureSource::Evaluated {
                    name,
                    area,
                    placements,
                } => {
                    let mut placements = placements.clone();
                    placements.sort_by_key(|placement| placement.window);
                    let bounds = crate::toolkit::drawn::PREVIEW_AREA;
                    let tiled = placements
                        .into_iter()
                        .map(|placement| {
                            let frame = placement.frame;
                            crate::toolkit::component::MiniaturePiece {
                                window: Some(placement.window),
                                rect: crate::preview::PreviewRect {
                                    x: (f64::from(frame.x()) - f64::from(area.x()))
                                        * f64::from(bounds.width())
                                        / f64::from(area.width()),
                                    y: (f64::from(frame.y()) - f64::from(area.y()))
                                        * f64::from(bounds.height())
                                        / f64::from(area.height()),
                                    width: f64::from(frame.width()) * f64::from(bounds.width())
                                        / f64::from(area.width()),
                                    height: f64::from(frame.height()) * f64::from(bounds.height())
                                        / f64::from(area.height()),
                                },
                                letter: String::new(),
                                main: false,
                            }
                        })
                        .collect();
                    (
                        Miniature {
                            layout: LayoutId::DEFAULT,
                            tiled,
                            floating: Vec::new(),
                            hidden: 0,
                            picture_aspect: None,
                        },
                        TextRef::verbatim(name.clone()),
                    )
                }
            };
            if matches!(source, HudPictureSource::BuiltIn(_)) {
                // The illustration tracks four identities even when a layout stacks them.
                let pieces = if sample.tiled.is_empty() {
                    &mut sample.floating
                } else {
                    &mut sample.tiled
                };
                if let Some(last) = pieces.last().cloned() {
                    pieces.resize(HUD_SAMPLE_WINDOWS as usize, last);
                }
                for (index, piece) in sample
                    .tiled
                    .iter_mut()
                    .chain(&mut sample.floating)
                    .enumerate()
                {
                    piece.window = Some(tessera_core::layout::WindowId::new(index as u64 + 1));
                }
            }
            let description = TextRef::new(tessera_i18n::Message::from_bundle(description))
                .arg("layout", TextArg::Text(name.clone()));
            TreeNode::new(group.clone(), NodeKind::Group)
                .with_child(
                    TreeNode::new(group.child("picture"), NodeKind::Preview)
                        .with_miniature(sample)
                        .with_accessible_name(description),
                )
                .with_child(
                    TreeNode::new(group.child("caption"), NodeKind::Info)
                        .with_text(TextRef::new(tessera_i18n::Message::from_bundle(caption)))
                        .with_drawn_text(DrawnText::HudDetail),
                )
                .with_child(
                    TreeNode::new(group.child("name"), NodeKind::Info)
                        .with_text(name)
                        .with_drawn_text(DrawnText::HudName),
                )
        };
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Related),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(picture(
            "now",
            current,
            "ui-swap-offer-now",
            "ui-swap-offer-description-now",
        ))
        .with_child(
            TreeNode::new(id.child("arrow"), NodeKind::Info)
                .with_text(TextRef::verbatim("→"))
                .with_drawn_text(DrawnText::HudDetail)
                .with_decorative(true),
        )
        .with_child(picture(
            "suggested",
            suggested,
            "ui-swap-offer-suggested",
            "ui-swap-offer-description-suggested",
        ))
}
pub(crate) fn build(notice: &HudNotice, speak: bool, progress: Option<Miniature>) -> Tree {
    let root = NodeId::root(Surface::Hud).child("hud");
    let lines_id = root.child(LINES);
    let refs = &notice.refs;

    let working = progress.is_some();
    let thumbnail = progress
        .map(|bar| TreeNode::new(root.child("progress"), NodeKind::Preview).with_miniature(bar))
        .or_else(|| {
            notice.layout.map(|layout| {
                TreeNode::new(
                    root.keyed("preview", layout_entry(layout).action),
                    NodeKind::Preview,
                )
                .with_text(TextRef::new(layout_message(layout)))
                .with_miniature(miniature(layout))
            })
        });
    // The badge stands on the card's edge, outside the flow of its content.
    let mark = TreeNode::new(root.child(MARK), NodeKind::Diagram)
        .with_symbol(Symbol::BrandMark)
        .with_layout(LayoutSpec {
            region: Region::Overlay,
            ..LayoutSpec::of(NodeKind::Diagram)
        });
    let mut title = line(
        &lines_id,
        TITLE,
        refs.title.clone().unwrap_or_else(|| refs.summary.clone()),
        DrawnText::HudTitle,
    );
    if matches!(notice.level, Level::Warning | Level::Failure) {
        title = title.with_symbol(Symbol::Level(notice.level));
    }
    // A card under its layout's name always has a second line: without a place or a count it
    // is the word "layout". The announcement stays as is.
    let detail = match (&refs.detail, &refs.title) {
        (None, Some(_)) => Some(TextRef::new(HudMessage::CardLayout.message())),
        (detail, _) => detail.clone(),
    };
    let buttons = notice
        .actions
        .iter()
        .flat_map(|(first, second)| std::iter::once(first).chain(second))
        .enumerate()
        .map(|(i, button)| {
            let mut node = TreeNode::new(
                lines_id.child(if i == 0 { "primary" } else { "secondary" }),
                NodeKind::Button,
            )
            .with_text(button.label.clone())
            .with_accessible_name(button.label.clone());
            node.action = Some(button.action.clone());
            node
        });
    let lines = TreeNode::new(lines_id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            align: Align::Start,
            gap: Some(crate::hud::LINES_GAP),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(title)
        .with_children(detail.map(|detail| line(&lines_id, DETAIL, detail, DrawnText::HudDetail)))
        .with_children(
            notice
                .comparison
                .as_ref()
                .map(|(current, suggested)| swap_comparison(&lines_id, current, suggested)),
        )
        .with_children(buttons);

    let card = TreeNode::new(root, NodeKind::Hud)
        // The card of a run answers a command, as the card of a shortcut does.
        .with_text(if working {
            refs.summary.clone()
        } else {
            spoken(notice)
        })
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            text: None,
            ..LayoutSpec::of(NodeKind::Hud)
        })
        .with_child(mark)
        .with_children(if notice.comparison.is_none() {
            thumbnail
        } else {
            None
        })
        .with_child(lines);
    let mut card = card;
    card.live = speak.then_some(super::component::Live::Polite);
    Tree::of(card)
}

/// The fixed sample pictures and labels of a swap offer.
#[derive(Clone, Copy, Debug)]
pub struct HudComparisonParts<'a> {
    pub now: &'a TreeNode,
    pub suggested: &'a TreeNode,
    pub now_caption: &'a TreeNode,
    pub suggested_caption: &'a TreeNode,
    pub now_name: &'a TreeNode,
    pub suggested_name: &'a TreeNode,
    pub arrow: &'a TreeNode,
}

/// The parts of a HUD card that a surface paints, including optional comparison samples.
#[derive(Clone, Copy, Debug)]
pub struct HudParts<'a> {
    pub title: &'a TreeNode,
    pub detail: Option<&'a TreeNode>,
    pub thumbnail: Option<&'a TreeNode>,
    pub comparison: Option<HudComparisonParts<'a>>,
    pub mark: Option<&'a TreeNode>,
    /// The space between two lines of the card, its buttons included.
    pub gap: Option<Spacing>,
}

impl HudParts<'_> {
    /// The level whose sign stands before the title: a warning or a failure.
    pub fn sign(&self) -> Option<Level> {
        match self.title.symbol {
            Some(Symbol::Level(level)) => Some(level),
            _ => None,
        }
    }
}

impl<'a> HudParts<'a> {
    /// The parts of `tree`, or `None` when it is no HUD tree ([`hud`] builds the ones that are).
    pub fn of(tree: &'a Tree) -> Option<Self> {
        let lines = NodeId::root(Surface::Hud).child("hud").child(LINES);
        let comparison_id = lines.child("comparison");
        let sample = |name| comparison_id.keyed("sample", name);
        let comparison = (|| {
            Some(HudComparisonParts {
                now: tree.get(&sample("now").child("picture"))?,
                suggested: tree.get(&sample("suggested").child("picture"))?,
                now_caption: tree.get(&sample("now").child("caption"))?,
                suggested_caption: tree.get(&sample("suggested").child("caption"))?,
                now_name: tree.get(&sample("now").child("name"))?,
                suggested_name: tree.get(&sample("suggested").child("name"))?,
                arrow: tree.get(&comparison_id.child("arrow"))?,
            })
        })();
        Some(Self {
            gap: tree.get(&lines)?.layout.gap,
            mark: tree.get(&NodeId::root(Surface::Hud).child("hud").child(MARK)),
            title: tree.get(&lines.child(TITLE))?,
            comparison,
            detail: tree.get(&lines.child(DETAIL)),
            thumbnail: tree
                .nodes()
                .find(|node| node.kind == NodeKind::Preview && node.miniature.is_some()),
        })
    }
}
