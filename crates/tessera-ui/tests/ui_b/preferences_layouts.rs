// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout suggestions on the Layouts page: one row per output with its shape and width,
//! the opt-out switch and the two width settings, the notice that offers a pending suggestion
//! with Apply and Dismiss, and the one-time HUD hint.

use std::rc::Rc;

use rstest::rstest;
use tessera_core::layout::{LayoutId, OutputClass};
use tessera_i18n::{Localizer, Message, ids};
use tessera_ui::HudMessage;
use tessera_ui::preferences::edit::{ControlId, Edit, change_for};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
use tessera_ui::preferences::pages::notices::state::{NoticesRequest, NoticesState};
use tessera_ui::preferences::pages::notices::with_band;
use tessera_ui::preferences::{LayoutSuggestionRow, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::{NodeKind, TextArg, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, UiModel};
use tessera_ui_test_support::assert_eq;

struct Plain;

impl Profile for Plain {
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

fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn english() -> Localizer {
    Localizer::with_locale("en")
}

fn row(
    output: &str,
    class: OutputClass,
    measured: bool,
    layout: Option<LayoutId>,
) -> LayoutSuggestionRow {
    LayoutSuggestionRow {
        output: output.to_owned(),
        name: output.to_owned(),
        class,
        width_mm: 800,
        measured,
        layout,
    }
}

fn model_with(rows: Vec<LayoutSuggestionRow>) -> PreferencesModel {
    let mut model = PreferencesModel::new(&english());
    model.layout_suggestions = rows;
    model
}

fn layouts_tree(model: PreferencesModel) -> Tree {
    let draft = move || {
        let mut ui = UiModel::for_locale("en");
        ui.preferences = model.clone();
        PreferencesDraft::from_model(ui)
    };
    LayoutsPageState::<Plain>::new(
        window().child("content"),
        Rc::new(english()),
        Box::new(draft),
    )
    .expect("the Layouts page is built")
    .tree()
    .clone()
}

fn texts_under(tree: &Tree, parent: &TreeNode) -> Vec<TextRef> {
    tree.nodes()
        .filter(|node| node.id.is_under(&parent.id))
        .filter_map(|node| node.text.clone())
        .collect()
}

/// Each output gets one row naming its shape and its width, measured or estimated.
#[rstest]
#[case::portrait_measured(
    OutputClass::Portrait,
    true,
    Some(ids::UI_LAYOUTS_SUGGESTION_CLASS_PORTRAIT),
    ids::UI_LAYOUTS_WIDTH_MEASURED
)]
#[case::ultrawide_estimated(
    OutputClass::Ultrawide,
    false,
    Some(ids::UI_LAYOUTS_SUGGESTION_CLASS_ULTRAWIDE),
    ids::UI_LAYOUTS_WIDTH_ESTIMATED
)]
#[case::super_ultrawide(
    OutputClass::SuperUltrawide,
    true,
    Some(ids::UI_LAYOUTS_SUGGESTION_CLASS_SUPER_ULTRAWIDE),
    ids::UI_LAYOUTS_WIDTH_MEASURED
)]
#[case::large(
    OutputClass::Large,
    true,
    Some(ids::UI_LAYOUTS_SUGGESTION_CLASS_LARGE),
    ids::UI_LAYOUTS_WIDTH_MEASURED
)]
#[case::standard(OutputClass::Standard, false, None, ids::UI_LAYOUTS_WIDTH_ESTIMATED)]
fn every_output_row_names_its_shape_and_width(
    #[case] class: OutputClass,
    #[case] measured: bool,
    #[case] class_id: Option<Message>,
    #[case] width_id: Message,
) {
    let tree = layouts_tree(model_with(vec![row("DP-1", class, measured, None)]));
    let card = tree
        .node_of_anchor("layouts.suggestion")
        .expect("the suggestion rows are anchored")
        .clone();
    let texts = texts_under(&tree, &card);
    let width = TextRef::new(width_id).arg("mm", TextArg::Count(800));
    assert!(texts.contains(&width), "{texts:?}");
    assert!(texts.contains(&TextRef::verbatim("DP-1")), "{texts:?}");
    let shape = class_id.map(TextRef::new);
    assert_eq!(
        shape.is_some_and(|shape| texts.contains(&shape)),
        class_id.is_some()
    );
}

/// Without a connected output there is no row to show.
#[test]
fn no_output_no_suggestion_rows() {
    let tree = layouts_tree(model_with(Vec::new()));
    assert!(tree.node_of_anchor("layouts.suggestion").is_none());
}

/// The switch and the two widths stand on the page under their anchors.
#[rstest]
#[case::switch(ControlId::LayoutSuggestions, "layouts.suggestions-switch")]
#[case::centered(ControlId::CenteredMaxWidth, "layouts.centered-max-width")]
#[case::adaptive(ControlId::AdaptiveMinColumn, "layouts.adaptive-min-column")]
fn the_suggestion_controls_are_on_the_page(#[case] control: ControlId, #[case] anchor: &str) {
    assert_eq!(control.id(), anchor);
    let tree = layouts_tree(model_with(Vec::new()));
    assert!(tree.node_of_anchor(anchor).is_some(), "{anchor} is drawn");
}

/// Each control edit maps to its change.
#[rstest]
#[case::switch_off(
    ControlId::LayoutSuggestions,
    Edit::Toggle(false),
    PreferencesChange::SetLayoutSuggestions(false)
)]
#[case::centered(
    ControlId::CenteredMaxWidth,
    Edit::Number(70),
    PreferencesChange::SetCenteredMaxWidth(70)
)]
#[case::adaptive(
    ControlId::AdaptiveMinColumn,
    Edit::Number(120),
    PreferencesChange::SetAdaptiveColumnMinWidth(120)
)]
fn a_control_edit_maps_to_its_change(
    #[case] control: ControlId,
    #[case] edit: Edit,
    #[case] change: PreferencesChange,
) {
    let model = model_with(Vec::new());
    assert_eq!(
        change_for(control.id(), edit, &model, &english()),
        Some(Ok(change))
    );
}

fn notices() -> NoticesState {
    NoticesState::new(window(), window().child("content"), true, false)
}

fn suggestion_banner(tree: &Tree) -> Option<TreeNode> {
    tree.nodes()
        .find(|node| {
            node.id.key("banner") == Some("layout-suggestion") && node.kind == NodeKind::Banner
        })
        .cloned()
}

/// Only a pending suggestion shows the notice; its buttons apply or dismiss that output's
/// suggestion and take the notice away.
#[rstest]
#[case::apply("action", ids::UI_LAYOUTS_SUGGESTION_APPLY, PreferencesChange::ApplyLayoutSuggestion { output: "DP-2".to_owned() })]
#[case::dismiss("dismiss", ids::UI_LAYOUTS_SUGGESTION_DISMISS, PreferencesChange::DismissLayoutSuggestion { output: "DP-2".to_owned() })]
fn a_pending_suggestion_is_offered_with_apply_and_dismiss(
    #[case] button: &str,
    #[case] label: Message,
    #[case] change: PreferencesChange,
) {
    let rows = vec![
        row("DP-1", OutputClass::Standard, true, None),
        row("DP-2", OutputClass::Portrait, true, Some(LayoutId::Row)),
    ];
    let model = model_with(rows.clone());
    let mut notices = notices();
    notices.offer_layout_suggestion(&rows);
    let tree = with_band(&layouts_tree(model.clone()), &notices);
    let banner = suggestion_banner(&tree).expect("the notice shows");
    let line = TextRef::new(ids::UI_LAYOUTS_SUGGESTION)
        .arg("output", TextArg::Data("DP-2".to_owned()))
        .arg("layout", TextArg::Text(TextRef::new(ids::UI_LAYOUT_ROW)));
    assert!(texts_under(&tree, &banner).contains(&line));
    let pressed = tree
        .nodes()
        .find(|node| node.id.is_under(&banner.id) && node.id.name() == Some(button))
        .expect("the button is drawn")
        .clone();
    assert_eq!(
        pressed.accessible_name.or(pressed.text),
        Some(TextRef::new(label))
    );
    assert_eq!(
        notices.on_event(&pressed.id, Edit::Press),
        Some(NoticesRequest::Resend(vec![change]))
    );
    assert!(suggestion_banner(&with_band(&layouts_tree(model), &notices)).is_none());
}

/// The notice and the output's row name the output by its display name; Apply and Dismiss act
/// on its storage key, which on Windows and macOS is not a name.
#[rstest]
#[case::windows(r"\\.\DISPLAY2", "DELL U2720Q")]
#[case::macos("37D8832A-2D66-02CA-B9F7-8F30A301B230", "LG HDR 4K")]
#[case::linux("DP-2", "DP-2")]
fn a_suggestion_names_the_output_and_acts_on_its_storage_key(
    #[case] key: &str,
    #[case] name: &str,
) {
    let rows = vec![LayoutSuggestionRow {
        name: name.to_owned(),
        ..row(key, OutputClass::Portrait, true, Some(LayoutId::Row))
    }];
    let model = model_with(rows.clone());
    let mut notices = notices();
    notices.offer_layout_suggestion(&rows);
    let tree = with_band(&layouts_tree(model.clone()), &notices);
    let banner = suggestion_banner(&tree).expect("the notice shows");
    let line = TextRef::new(ids::UI_LAYOUTS_SUGGESTION)
        .arg("output", TextArg::Data(name.to_owned()))
        .arg("layout", TextArg::Text(TextRef::new(ids::UI_LAYOUT_ROW)));
    assert!(texts_under(&tree, &banner).contains(&line));
    let card = tree
        .node_of_anchor("layouts.suggestion")
        .expect("the suggestion rows are anchored")
        .clone();
    assert!(texts_under(&tree, &card).contains(&TextRef::verbatim(name)));
    if key != name {
        assert!(!texts_under(&tree, &card).contains(&TextRef::verbatim(key)));
    }
    let apply = tree
        .nodes()
        .find(|node| node.id.is_under(&banner.id) && node.id.name() == Some("action"))
        .expect("the Apply button is drawn")
        .clone();
    assert_eq!(
        notices.on_event(&apply.id, Edit::Press),
        Some(NoticesRequest::Resend(vec![
            PreferencesChange::ApplyLayoutSuggestion {
                output: key.to_owned()
            }
        ]))
    );
}

#[test]
fn no_pending_suggestion_no_notice() {
    let rows = vec![row("DP-1", OutputClass::Portrait, true, None)];
    let mut notices = notices();
    notices.offer_layout_suggestion(&rows);
    assert!(suggestion_banner(&with_band(&layouts_tree(model_with(rows)), &notices)).is_none());
}

/// The prototype draws the notice in the Layouts page only.
#[test]
fn a_pending_suggestion_stays_off_the_other_pages() {
    use tessera_ui::preferences::pages::shell::headed;

    let rows = vec![row(
        "DP-2",
        OutputClass::Large,
        true,
        Some(LayoutId::Centered),
    )];
    let mut notices = notices();
    notices.offer_layout_suggestion(&rows);
    let page = NodeId::root(Surface::Preferences).keyed("page", SectionId::Rules.id());
    let plain = Tree::new(headed(
        TreeNode::new(page, NodeKind::Group),
        SectionId::Rules,
        &model_with(rows),
        None,
    ))
    .expect("the head is nested under the page");
    assert_eq!(with_band(&plain, &notices), plain);
}

/// The HUD hint names the output and draws the suggested layout.
#[test]
fn the_hud_hint_names_the_output_and_shows_the_layout() {
    let hint = HudMessage::LayoutSuggestion {
        output: "DP-2",
        layout: LayoutId::Centered,
    };
    assert_eq!(hint.message(), ids::HUD_LAYOUT_SUGGESTION);
    assert_eq!(hint.layout(), Some(LayoutId::Centered));
    let text = tessera_ui::hud_text(hint, &english());
    assert!(text.contains("DP-2"), "{text}");
}

/// A refused swap and the swap before it stand on the page as two bands. Only a press on one of
/// their buttons answers, and a button of an offer that was replaced answers nothing.
#[test]
fn a_swap_offer_and_the_undo_before_it_stand_on_the_page_and_answer() {
    use tessera_ui::preferences::{SwapAnswer, SwapOfferRow, SwapUndoRow};

    const RECEIPT: &str = "Music and Messages swapped places.";
    let offer = |id: &str| {
        Some(SwapOfferRow {
            id: id.to_owned(),
            layout: "Wide".to_owned(),
            conflict: "Music needs more room.".to_owned(),
            outside_cycle: false,
        })
    };
    let undo = Some(SwapUndoRow {
        id: "before".to_owned(),
        receipt: RECEIPT.to_owned(),
    });
    let mut notices = notices();
    notices.offer_swap(&offer("first"), &undo);
    let tree = with_band(&layouts_tree(model_with(Vec::new())), &notices);
    let bands: Vec<_> = tree
        .nodes()
        .filter(|node| node.kind == NodeKind::Banner)
        .collect();
    assert_eq!(bands.len(), 2, "the offer and the Undo: {bands:?}");
    let title = TextRef::new(Message::from_bundle("ui-swap-offer-title"));
    assert!(texts_under(&tree, bands[0]).contains(&title));
    assert!(texts_under(&tree, bands[1]).contains(&TextRef::verbatim(RECEIPT)));

    let button = |band: &TreeNode, label| {
        let label = TextRef::new(Message::from_bundle(label));
        band.children
            .iter()
            .find(|node| node.kind == NodeKind::Button && node.text.as_ref() == Some(&label))
            .unwrap_or_else(|| panic!("no button {label:?} in {band:?}"))
            .id
            .clone()
    };
    let apply = button(bands[0], "ui-swap-offer-apply");
    let dismiss = button(bands[0], "ui-swap-offer-dismiss");
    let undo_button = button(bands[1], "ui-swap-offer-undo");
    for (node, id, answer) in [
        (&apply, "first", SwapAnswer::Apply),
        (&dismiss, "first", SwapAnswer::Dismiss),
        (&undo_button, "before", SwapAnswer::Undo),
    ] {
        assert_eq!(
            notices.on_event(node, Edit::Press),
            Some(NoticesRequest::Resend(vec![
                PreferencesChange::AnswerSwap {
                    id: id.to_owned(),
                    answer,
                }
            ])),
            "{node}"
        );
    }

    notices.offer_swap(&offer("second"), &undo);
    for stale in [&apply, &dismiss] {
        assert_eq!(notices.on_event(stale, Edit::Press), None, "{stale}");
    }
}
