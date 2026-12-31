// SPDX-License-Identifier: GPL-3.0-or-later
//! The notices of the Preferences window: a toast that floats over the window and a
//! banner that sits in a page. Each declares its [`Level`], its text as catalog ids and an
//! optional action; the failure band of a failed save is a banner.
//!
//! The colours are not declared here: a provider reads them from the drawn values the node
//! carries, in the scheme it draws for — [`SchemeValues::toast_fill`] with the node's
//! [`Level`] for the fill, and `toast.text` for the ink.
//!
//! [`SchemeValues::toast_fill`]: crate::toolkit::drawn::SchemeValues::toast_fill

use std::time::Duration;

use crate::toolkit::component::{
    HeadingLevel, Level, Live, Look, NodeKind, Symbol, TextRef, Tree, TreeNode,
};
use crate::toolkit::id::NodeId;

use super::shell::page_head_id;
use crate::toolkit::layout::{Align, Axis, Compact, LayoutSpec, SizeRule, Weight};
use crate::toolkit::names::{Spacing, Text};
use state::NoticesState;

pub mod state;
mod voice;

pub use crate::preferences::model::{TOAST_ACTION_LIFETIME, TOAST_LIFETIME};

/// How long the library keeps `toast` on the window before it asks the state to expire it.
pub fn lifetime(toast: &TreeNode) -> Duration {
    if toast
        .children
        .iter()
        .any(|child| child.kind == NodeKind::Button)
    {
        TOAST_ACTION_LIFETIME
    } else {
        TOAST_LIFETIME
    }
}

fn action_button(notice: &NodeId, text: TextRef) -> TreeNode {
    TreeNode::new(notice.child("action"), NodeKind::Button).with_text(text)
}

/// A toast `key` under `parent`: the `text`, and a button for `action` when there is one.
pub fn toast(
    parent: &NodeId,
    key: &str,
    level: Level,
    text: TextRef,
    action: Option<TextRef>,
) -> TreeNode {
    let id = parent.keyed("toast", key);
    let action = action.map(|action| action_button(&id, action));
    TreeNode::new(id, NodeKind::Toast)
        .with_level(level)
        .with_live(Live::Polite)
        .with_text(text)
        .with_children(action)
}

/// A page notice or a quiet state with an optional action.
pub fn banner(
    parent: &NodeId,
    key: &str,
    level: Level,
    lines: impl IntoIterator<Item = TextRef>,
    action: Option<TextRef>,
) -> TreeNode {
    banner_row(parent.keyed("banner", key), level, lines, action)
}

/// The row of a banner `id` (`.banner`): the glyph of `level`, a column of `lines` that fills
/// the row, then a button for `action` when there is one.
pub(super) fn banner_row(
    id: NodeId,
    level: Level,
    lines: impl IntoIterator<Item = TextRef>,
    action: Option<TextRef>,
) -> TreeNode {
    let text = id.child("text");
    let lines: Vec<TextRef> = lines.into_iter().collect();
    let spoken = TextRef::lines(lines.iter().cloned());
    let rows = lines.into_iter().enumerate().map(|(place, line)| {
        TreeNode::new(text.keyed("line", place.to_string()), NodeKind::Note).with_text(line)
    });
    let text = TreeNode::new(text.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Tight),
            size: SizeRule::Fill,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(rows);
    let boxed = matches!(level, Level::Failure | Level::Warning)
        || (level == Level::Info && action.is_some());
    let action = action.map(|action| action_button(&id, action));
    // A failure is an alert (`.banner.error[role=alert]`); any other banner is not told.
    let mut banner = TreeNode::new(id, NodeKind::Banner)
        .with_level(level)
        .with_look(if boxed {
            Look::StatusBanner
        } else {
            Look::StatusLine
        });
    if !boxed {
        banner.role = crate::toolkit::component::Role::Status;
    }
    banner.live = (level == Level::Failure).then_some(Live::Assertive);
    banner
        .with_symbol(Symbol::Level(level))
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Related),
            pad: boxed.then_some(Spacing::Related),
            text: None,
            ..LayoutSpec::of(NodeKind::Banner)
        })
        .with_child(text)
        .with_children(action)
        .with_accessible_name(spoken)
}

/// What a failed save tells the user: its title when the configuration could not write the
/// change, the lines that say what happened and the text of the button that tries again.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Failure {
    pub title: Option<TextRef>,
    pub lines: Vec<TextRef>,
    pub retry: TextRef,
}

/// The weight of the title of a band over its details (`.banner strong`).
pub const TITLE_WEIGHT: Weight = Weight::Semibold;

/// The band `band` with its first line as the title of the lines under it; a band of one line
/// has no title.
#[must_use]
pub fn titled(mut band: TreeNode) -> TreeNode {
    if let [title, _, ..] = band.children[0].children.as_mut_slice() {
        title.layout.weight = TITLE_WEIGHT;
    }
    band
}

/// Stack actions on narrow pages and distinguish a title from its details.
pub(super) fn band_shape(band: &mut TreeNode, title: bool) {
    band.layout.lead = Some(Spacing::BAND_LEAD);
    band.layout.compact = Compact::Stack;
    if title && let Some((title, details)) = band.children[0].children.split_first_mut() {
        title.heading = Some(HeadingLevel::Three);
        title.layout.text = Some(Text::Body);
        title.layout.weight = TITLE_WEIGHT;
        title.look = Look::BannerTitle;
        for detail in details {
            detail.layout.text = Some(Text::Caption);
            detail.layout.size = SizeRule::Fill;
            detail.look = Look::BannerDetail;
        }
    }
}

/// The band that reports a failed save, a banner under `parent`: the failure mark, then the
/// text with the button that tries again at the end of the row; in the compact form the button
/// goes under the text. With a title the first line is the title and the lines after it say
/// what happened and are smaller.
pub fn failure_band(parent: &NodeId, failure: &Failure) -> TreeNode {
    let mut band = banner_row(
        parent.keyed("banner", "save-failed"),
        Level::Failure,
        failure.title.iter().chain(&failure.lines).cloned(),
        Some(failure.retry.clone()),
    );
    band_shape(&mut band, failure.title.is_some());
    band
}

/// A decorative preview, monitor-specific explanation and two actions.
pub(super) fn layout_suggestion_band(
    parent: &NodeId,
    row: &crate::preferences::LayoutSuggestionRow,
    layout: tessera_core::layout::LayoutId,
) -> TreeNode {
    use crate::toolkit::component::TextArg;
    let id = parent.keyed("banner", "layout-suggestion");
    let line = TextRef::new(tessera_i18n::ids::UI_LAYOUTS_SUGGESTION)
        .arg("output", TextArg::Data(row.name.clone()))
        .arg(
            "layout",
            TextArg::Text(TextRef::new(crate::preferences::labels::layout_message(
                layout,
            ))),
        );
    use tessera_core::layout::OutputClass;
    use tessera_i18n::ids::*;
    let reason = match row.class {
        OutputClass::Portrait => TextRef::new(UI_LAYOUTS_REASON_PORTRAIT),
        OutputClass::Ultrawide => TextRef::new(UI_LAYOUTS_REASON_ULTRAWIDE),
        OutputClass::SuperUltrawide => TextRef::new(UI_LAYOUTS_REASON_SUPER_ULTRAWIDE),
        OutputClass::Large => TextRef::new(if row.measured {
            UI_LAYOUTS_REASON_LARGE
        } else {
            UI_LAYOUTS_REASON_ESTIMATED
        })
        .arg("width", TextArg::Count(i64::from(row.width_mm))),
        OutputClass::Standard => unreachable!("standard monitors have no suggestion"),
    };
    let mut band = banner_row(
        id.clone(),
        Level::Info,
        [line, reason],
        Some(TextRef::new(UI_LAYOUTS_SUGGESTION_APPLY)),
    );
    band.children.push(
        TreeNode::new(id.child("dismiss"), NodeKind::Button)
            .with_text(TextRef::verbatim("×"))
            .with_accessible_name(TextRef::new(UI_LAYOUTS_SUGGESTION_DISMISS)),
    );
    band.role = crate::toolkit::component::Role::Status;
    band.live = Some(Live::Polite);
    band_shape(&mut band, true);
    band.symbol = None;
    let drawn = &crate::toolkit::drawn::DrawnValues::DEFAULT;
    let portrait = row.class == OutputClass::Portrait;
    let width = if portrait { 40.0 } else { 72.0 };
    let mut picture = super::previews::thumbnail_preview(&id, layout.key(), layout, drawn, width)
        .with_decorative(true);
    if portrait && let Some(frame) = &mut picture.preview {
        frame.aspect = drawn.areas.tall_aspect;
    }
    band.children.insert(0, picture);
    band
}

#[test]
fn swap_offer_bands_keep_undo_and_reject_stale_buttons() {
    use crate::preferences::edit::Edit;
    use crate::preferences::pages::notices::state::NoticesRequest;
    use crate::preferences::{PreferencesChange, SwapAnswer, SwapOfferRow, SwapUndoRow};
    let parent = NodeId::root(crate::toolkit::id::Surface::Tray);
    let mut notices = NoticesState::new(parent.clone(), parent.clone(), false, false);
    notices.offer_layout_suggestion(&[crate::preferences::LayoutSuggestionRow {
        output: "A".into(),
        name: "A".into(),
        class: tessera_core::layout::OutputClass::Portrait,
        width_mm: 300,
        measured: true,
        layout: Some(tessera_core::layout::LayoutId::Column),
    }]);
    assert!(notices.layout_suggestion_band_under(&parent).is_some());
    let offer = |id: &str| {
        Some(SwapOfferRow {
            id: id.into(),
            layout: "Wide".into(),
            conflict: "Conflict".into(),
            outside_cycle: false,
        })
    };
    let undo = Some(SwapUndoRow {
        id: "prior".into(),
        receipt: "Swapped".into(),
    });
    notices.offer_swap(&offer("old"), &undo);
    assert!(
        notices.layout_suggestion_band_under(&parent).is_none(),
        "the shape hint stays inactive while swap actions are available"
    );
    assert_eq!(notices.swap_bands_under(&parent).len(), 2);
    let old = parent.keyed("swap-offer", "old").child("action");
    assert_eq!(
        notices.on_event(&old, Edit::Press),
        Some(NoticesRequest::Resend(vec![
            PreferencesChange::AnswerSwap {
                id: "old".into(),
                answer: SwapAnswer::Apply
            }
        ]))
    );
    notices.offer_swap(&offer("new"), &undo);
    assert_eq!(notices.on_event(&old, Edit::Press), None);
    let dismiss = parent.keyed("swap-offer", "new").child("dismiss");
    assert_eq!(
        notices.on_event(&dismiss, Edit::Press),
        Some(NoticesRequest::Resend(vec![
            PreferencesChange::AnswerSwap {
                id: "new".into(),
                answer: SwapAnswer::Dismiss
            }
        ]))
    );
    notices.say(Level::Info, TextRef::verbatim("delivered notice"));
    assert!(notices.toast().is_some());
    notices.expire();
    assert!(
        notices.toast().is_none(),
        "expiry retires the delivered notice only"
    );
    assert_eq!(
        notices.swap_bands_under(&parent).len(),
        2,
        "expiry keeps the current offer and its Undo in the Layouts band"
    );
    assert_eq!(notices.on_event(&old, Edit::Press), None);
    assert_eq!(
        notices.on_event(&dismiss, Edit::Press),
        Some(NoticesRequest::Resend(vec![
            PreferencesChange::AnswerSwap {
                id: "new".into(),
                answer: SwapAnswer::Dismiss
            }
        ]))
    );
    let undo_button = parent.keyed("swap-undo", "prior").child("action");
    assert_eq!(
        notices.on_event(&undo_button, Edit::Press),
        Some(NoticesRequest::Resend(vec![
            PreferencesChange::AnswerSwap {
                id: "prior".into(),
                answer: SwapAnswer::Undo
            }
        ]))
    );
    notices.offer_swap(&None, &None);
    assert!(
        notices.layout_suggestion_band_under(&parent).is_some(),
        "the shape hint returns after swap actions go away"
    );
}
fn swap_offer_band(parent: &NodeId, row: &crate::preferences::SwapOfferRow) -> TreeNode {
    use crate::toolkit::component::TextArg;
    let text = |key| TextRef::new(tessera_i18n::Message::from_bundle(key));
    let id = parent.keyed("swap-offer", &row.id);
    let suggested = text("ui-swap-offer-description-suggested")
        .arg("layout", TextArg::Data(row.layout.clone()));
    let mut band = banner_row(
        id.clone(),
        Level::Info,
        std::iter::once(text("ui-swap-offer-title"))
            .chain([
                TextRef::verbatim(&row.conflict),
                suggested,
                text("ui-swap-offer-fits"),
            ])
            .chain(row.outside_cycle.then(|| text("ui-swap-offer-outside"))),
        Some(text("ui-swap-offer-apply")),
    );
    band.children.push(
        TreeNode::new(id.child("dismiss"), NodeKind::Button)
            .with_text(text("ui-swap-offer-dismiss")),
    );
    band.role = crate::toolkit::component::Role::Status;
    band.live = Some(Live::Polite);
    band_shape(&mut band, true);
    band
}

fn swap_undo_band(parent: &NodeId, row: &crate::preferences::SwapUndoRow) -> TreeNode {
    let id = parent.keyed("swap-undo", &row.id);
    let mut band = banner_row(
        id,
        Level::Info,
        [TextRef::verbatim(&row.receipt)],
        Some(TextRef::new(tessera_i18n::Message::from_bundle(
            "ui-swap-offer-undo",
        ))),
    );
    band.role = crate::toolkit::component::Role::Status;
    band.live = Some(Live::Polite);
    band_shape(&mut band, false);
    band
}
/// The configuration fault follows the title. Other bands follow the description.
/// The layout suggestion joins them on the Layouts page only.
/// The rest of the page stands a banner gap under the band (`.banner`'s
/// `margin-bottom`), where it stands a page-head gap under a head with no band. The library
/// builds the page shown with it and every other page with the plain tree, so the window has
/// each band once.
pub fn with_band(page: &Tree, notices: &NoticesState) -> Tree {
    fn place(node: &mut TreeNode, notices: &NoticesState) -> bool {
        let head = page_head_id(&node.id);
        if let Some(at) = node.children.iter().position(|child| child.id == head) {
            let layouts = node.id.key("page")
                == Some(crate::preferences::navigation::SectionId::Layouts.id());
            let suggestion = layouts
                .then(|| notices.layout_suggestion_band_under(&node.children[at].id))
                .flatten();
            let mut bands = notices.bands_under(&node.children[at].id);
            bands.extend(suggestion);
            if layouts {
                bands.extend(notices.swap_bands_under(&node.children[at].id));
            }
            if !bands.is_empty()
                && let Some(next) = node.children.get_mut(at + 1)
            {
                next.layout.lead = Some(Spacing::Banner);
            }
            let description = super::shell::page_head_line(&node.id);
            let head = &mut node.children[at];
            for band in bands {
                if band.id.key("banner") == Some("configuration")
                    && let Some(line) = head
                        .children
                        .iter()
                        .position(|child| child.id == description)
                {
                    head.children.insert(line, band);
                } else {
                    head.children.push(band);
                }
            }
            return true;
        }
        node.children.iter_mut().any(|child| place(child, notices))
    }
    let mut root = page.root().clone();
    place(&mut root, notices);
    Tree::of(root)
}

#[test]
fn broken_configuration_has_a_code_row_and_two_actions() {
    let id = NodeId::root(crate::toolkit::id::Surface::Tray);
    let mut notices = NoticesState::new(id.clone(), id.clone(), false, false);
    notices.fault = Some(crate::preferences::ConfigurationFault {
        title: "Line 14".into(),
        code: Some("14  x: ]".into()),
        reason: "bad value".into(),
    });
    let band = notices.bands_under(&id).remove(0);
    assert_eq!(band.children[0].children[3].look, Look::Command);
    assert_eq!(band.children.len(), 3);
    for width in [430, 1120] {
        let viewport = crate::toolkit::layout::WindowSpec::PREFERENCES
            .viewport(crate::toolkit::layout::Size { width, height: 800 });
        let form = crate::toolkit::layout::container_hints(
            &band,
            viewport.compact,
            &crate::toolkit::drawn::DrawnValues::DEFAULT,
        );
        assert_eq!(form.axis, Axis::Vertical);
        assert_eq!(form.buttons, None);
        assert!(!crate::toolkit::layout::stretches_across(
            form.align,
            form.axis,
            NodeKind::Button,
            band.children[1].layout.span,
        ));
    }
    for node in &band.children[1..] {
        assert!(
            notices
                .on_event(&node.id, crate::preferences::edit::Edit::Press)
                .is_some()
        );
    }
}

fn configuration_band(parent: &NodeId, fault: &crate::preferences::ConfigurationFault) -> TreeNode {
    use tessera_i18n::ids::*;
    let id = parent.keyed("banner", "configuration");
    let lines = [
        TextRef::verbatim(&fault.title),
        TextRef::new(UI_CONFIG_PAUSED_DETAIL),
        TextRef::new(UI_CONFIG_UNCHANGED),
    ]
    .into_iter()
    .chain(fault.code.iter().map(TextRef::verbatim))
    .chain([
        TextRef::verbatim(&fault.reason),
        TextRef::new(ERROR_CONFIG_PAUSED),
    ]);
    let mut band = banner_row(
        id.clone(),
        Level::Failure,
        lines,
        Some(TextRef::new(UI_CONFIG_OPEN)),
    );
    band.children.push(
        TreeNode::new(id.child("retry"), NodeKind::Button)
            .with_text(TextRef::new(UI_FEEDBACK_RETRY)),
    );
    band_shape(&mut band, true);
    band.layout.axis = Axis::Vertical;
    band.layout.align = Align::Start;
    band.layout.buttons = None;
    band.layout.buttons_beside = false;
    band.children[1].prominent = true;
    if fault.code.is_some() {
        let code = &mut band.children[0].children[3];
        code.kind = NodeKind::Info;
        code.look = Look::Command;
        code.layout.wrap = true;
    }
    band
}

/// Prevent editing the temporary defaults. Navigation and every control marked as
/// [read-only](TreeNode::read_only) stay available.
pub fn lock_while_broken(node: &mut TreeNode) {
    use NodeKind::*;
    if !node.read_only
        && matches!(
            node.kind,
            Switch
                | Choice
                | Radio
                | Entry
                | Number
                | Color
                | FieldButton
                | ShortcutRecorder
                | AreaBoard
                | TextField
                | Button
                | MenuButton
        )
    {
        node.enabled = false;
        node.disabled_reason = Some(TextRef::new(tessera_i18n::ids::ERROR_CONFIG_PAUSED));
    }
    for child in &mut node.children {
        lock_while_broken(child);
    }
}
