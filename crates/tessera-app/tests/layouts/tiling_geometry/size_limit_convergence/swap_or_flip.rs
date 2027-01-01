// SPDX-License-Identifier: GPL-3.0-or-later
//! Refusing infeasible swaps and flips keeps the selected arrangement and physical frames.

use rstest::rstest;
use tessera_backend::{BackendEvent, DropTarget};
use tessera_core::commands::Direction;
use tessera_core::geometry::CardinalDirection;

use super::readmission::{desk, edit};
use super::*;

const REFUSED: &str = "The windows of monitor A do not fit";
/// Window 1 needs a column of its own on a monitor 800 pixels high.
const TALL: [(u64, u32); 3] = [(1, 700), (2, 300), (3, 300)];

/// The windows of `heights`, with these minimum heights, on A in `layout`; window 4 on B; the
/// focus on window 2.
fn start(layout: &str, heights: &[(u64, u32)]) -> Fixture {
    let mut inventory = desk();
    let on_a: Vec<u64> = heights.iter().map(|(id, _)| *id).collect();
    inventory
        .windows
        .retain(|w| on_a.contains(&w.window.raw()) || w.window.raw() == 4);
    let config = format!(
        "per-workspace-layouts: false\nlayouts: [tall, bsp, row]\nindependent-layouts-per-output: true\ntessera-output-layouts: {{ A: {layout}, B: row }}\n"
    );
    let mut fx = fixture_with(&config, Some(inventory));
    for (id, height) in heights {
        fx.shared.metadata.lock().unwrap().insert(
            WindowId::new(*id),
            WindowMetadata {
                minimum_size: Some(MinimumClientSize {
                    width: 100,
                    height: *height,
                }),
                ..WindowMetadata::default()
            },
        );
    }
    fx.windows_went_back();
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    let focused = Some(WindowId::new(2));
    edit(&fx, |inventory| inventory.active_window = focused);
    fx.push_event(BackendEvent::ActiveWindowChanged(focused));
    settle(&mut fx);
    assert_eq!(fx.session.state().active_window(), focused, "the setup");
    fx.take_feedback();
    fx
}

fn tiled(fx: &Fixture) -> Vec<u64> {
    let a = output_id(&fx.session, "A");
    let ids = fx.session.state().tiled_window_ids(a);
    ids.into_iter().map(WindowId::raw).collect()
}

fn assert_refused_swap(fx: &mut Fixture, before: &[Rect]) {
    assert_eq!(tiled(fx), [1, 2, 3]);
    assert_eq!(frames(fx), before);
    let feedback = fx.take_feedback();
    assert_eq!(feedback.len(), 1);
    assert!(feedback[0].starts_with("This swap does not fit here"));
}

#[rstest]
#[case::with_the_main_window(Command::SwapMain)]
#[case::circular(Command::Swap(Direction::Left))]
#[case::by_direction(Command::SwapFocused { direction: Direction::Left })]
#[case::by_cardinal_direction(Command::SwapCardinal(CardinalDirection::Left))]
#[case::named(Command::SwapWindows { left: WindowId::new(1), right: WindowId::new(2) })]
fn a_swap_preserves_tall_when_its_new_order_cannot_fit(#[case] command: Command) {
    let mut fx = start("tall", &TALL);
    assert_eq!(tiled(&fx), [1, 2, 3], "the setup");
    let before = frames(&fx);
    assert!(fx.handle(Input::Command(command)).is_err());
    settle(&mut fx);
    assert!(
        matches!(
            fx.session
                .swap_search_outcome()
                .map(|outcome| &outcome.result),
            Some(tessera_core::layout::SwapSearchResult::Found(_))
        ),
        "the refused swap yields a layout alternative"
    );
    assert_refused_swap(&mut fx, &before);
}

#[test]
fn a_missing_swap_offer_button_says_no_suggestion_is_waiting() {
    use tessera_ui::preferences::SwapAnswer;
    use tessera_ui::tray::TrayAction;
    let mut fx = start("tall", &TALL);
    let before = frames(&fx);
    let answer = fx.session.handle(Input::Tray(TrayAction::AnswerSwap {
        id: "missing".into(),
        answer: SwapAnswer::Apply,
    }));
    answer.result.unwrap();
    assert!(
        answer
            .feedback
            .iter()
            .any(|notice| notice.text == "No layout suggestion is waiting for this monitor.")
    );
    assert_eq!(frames(&fx), before);
}

#[test]
fn swap_offer_duplicate_actions_leave_unrelated_layout_unchanged() {
    use tessera_core::layout::LayoutId;
    let mut fx = start("tall", &TALL);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2)
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
        .unwrap();
    settle(&mut fx);
    let accepted = frames(&fx);
    fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
        .unwrap();
    settle(&mut fx);
    assert_eq!(frames(&fx), accepted);
    let b = output_id(&fx.session, "B");
    fx.handle(Input::Command(Command::OnOutput {
        output: b,
        command: Box::new(Command::SelectLayout(LayoutId::Column)),
    }))
    .unwrap();
    settle(&mut fx);
    fx.handle(Input::Action(format!("swap-offer-undo:{id}")))
        .unwrap();
    settle(&mut fx);
    assert_eq!(tiled(&fx), [1, 2, 3]);
    assert_eq!(
        fx.session.state().effective(Some(b)).layout(),
        LayoutId::Column
    );
    let restored = frames(&fx);
    fx.handle(Input::Action(format!("swap-offer-undo:{id}")))
        .unwrap();
    settle(&mut fx);
    assert_eq!(frames(&fx), restored);
    assert_eq!(
        fx.session.state().effective(Some(b)).layout(),
        LayoutId::Column
    );
}
#[test]
fn swap_offer_unrelated_refusal_preserves_undo_and_undo_preserves_offer() {
    let mut inventory = desk();
    inventory.windows.retain(|window| window.window.raw() <= 6);
    let mut fx = fixture_with(
        "per-workspace-layouts: false\nlayouts: [tall, bsp, row]\nindependent-layouts-per-output: true\ntessera-output-layouts: { A: tall, B: tall }\n",
        Some(inventory),
    );
    for (id, height) in [(1, 700), (2, 300), (3, 300), (4, 700), (5, 300), (6, 300)] {
        fx.shared.metadata.lock().unwrap().insert(
            WindowId::new(id),
            WindowMetadata {
                minimum_size: Some(MinimumClientSize { width: 100, height }),
                ..WindowMetadata::default()
            },
        );
    }
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2)
        }))
        .is_err()
    );
    settle(&mut fx);
    let first = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    fx.handle(Input::Action(format!("swap-offer-accept:{first}")))
        .unwrap();
    settle(&mut fx);
    assert_eq!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_undo
            .unwrap()
            .id,
        first
    );
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(4),
            right: WindowId::new(5)
        }))
        .is_err()
    );
    settle(&mut fx);
    let model = tessera_app::wiring::preferences_model(&fx.session);
    let second = model.swap_offer.unwrap().id;
    assert_eq!(model.swap_undo.unwrap().id, first);
    fx.handle(Input::Action(format!("swap-offer-undo:{first}")))
        .unwrap();
    settle(&mut fx);
    let model = tessera_app::wiring::preferences_model(&fx.session);
    assert!(model.swap_undo.is_none());
    assert_eq!(model.swap_offer.unwrap().id, second);
}
/// No tick has shown the windows of the accepted swap to the session.
fn assert_unconfirmed(fx: &Fixture) {
    let model = tessera_app::wiring::preferences_model(&fx.session);
    assert!(model.swap_undo.is_none(), "the swap is confirmed already");
}
#[test]
fn swap_offer_unconfirmed_rollback_keeps_later_user_layout() {
    use tessera_core::layout::LayoutId;
    let mut fx = start("tall", &TALL);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2)
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
        .unwrap();
    assert_unconfirmed(&fx);
    let a = output_id(&fx.session, "A");
    let accepted = fx.session.state().effective(Some(a)).layout();
    let other = [LayoutId::Column, LayoutId::Wide, LayoutId::Row]
        .into_iter()
        .find(|layout| {
            if *layout == accepted || *layout == LayoutId::Tall {
                return false;
            }
            let mut candidate = fx.session.state().clone();
            candidate.set_output_layout(a, *layout);
            candidate.placements_for_output(a).is_ok()
        })
        .expect("a second fitting user layout");
    fx.handle(Input::Command(Command::SelectLayout(other)))
        .unwrap();
    settle(&mut fx);
    assert_eq!(fx.session.state().effective(Some(a)).layout(), other);
    assert_eq!(tiled(&fx), [1, 2, 3]);
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_undo
            .is_none()
    );
}
#[test]
fn swap_offer_unconfirmed_monitor_disconnect_restores_its_saved_layout() {
    let mut fx = start("tall", &TALL);
    let clock = fx.manual_clock();
    let original = fx.shared.inventory.lock().unwrap().clone().unwrap();
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2)
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
        .unwrap();
    assert_unconfirmed(&fx);
    edit(&fx, |inventory| {
        inventory.outputs.retain(|output| output.output != SCREEN_A);
        for window in &mut inventory.windows {
            window.output = Some(SCREEN_B);
        }
    });
    fx.push_event(BackendEvent::OutputsChanged);
    fx.handle(Input::Tick).unwrap();
    clock.advance(std::time::Duration::from_secs(3));
    settle(&mut fx);
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_undo
            .is_none()
    );
    *fx.shared.inventory.lock().unwrap() = Some(original);
    fx.push_event(BackendEvent::OutputsChanged);
    fx.handle(Input::Tick).unwrap();
    clock.advance(std::time::Duration::from_secs(3));
    settle(&mut fx);
    let a = output_id(&fx.session, "A");
    assert_eq!(
        fx.session.state().effective(Some(a)).layout(),
        tessera_core::layout::LayoutId::Tall
    );
    let mut reopened = tessera_app_test_support::harness::reopen(&fx.config, &fx.shared);
    reopened.handle(Input::Start).result.unwrap();
    let a = output_id(&reopened, "A");
    assert_eq!(
        reopened.state().effective(Some(a)).layout(),
        tessera_core::layout::LayoutId::Tall
    );
}
#[test]
fn swap_offer_unconfirmed_participant_move_keeps_user_destination_and_reverts_layout() {
    let mut fx = start("tall", &TALL);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2)
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    // Each window stays where it last was, so no later request takes window 1 back from B.
    *fx.shared.windows_go_back.lock().unwrap() = true;
    fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
        .unwrap();
    let frame = rect(1050, 50, 640, 700);
    edit(&fx, |inventory| {
        let window = inventory
            .windows
            .iter_mut()
            .find(|window| window.window == WindowId::new(1))
            .unwrap();
        window.output = Some(SCREEN_B);
        window.frame = frame;
        window.client = frame;
    });
    fx.push_event(BackendEvent::WindowFrameChanged {
        window: WindowId::new(1),
        frame,
    });
    settle(&mut fx);
    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .output(),
        b
    );
    assert_eq!(
        fx.session.state().effective(Some(a)).layout(),
        tessera_core::layout::LayoutId::Tall
    );
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_undo
            .is_none()
    );
    let mut reopened = tessera_app_test_support::harness::reopen(&fx.config, &fx.shared);
    reopened.handle(Input::Start).result.unwrap();
    assert_eq!(
        reopened
            .state()
            .effective(Some(output_id(&reopened, "A")))
            .layout(),
        tessera_core::layout::LayoutId::Tall
    );
}
#[test]
fn swap_offer_unconfirmed_participant_disappears_without_leaving_saved_layout() {
    let mut fx = start("tall", &TALL);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2)
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
        .unwrap();
    assert_unconfirmed(&fx);
    edit(&fx, |inventory| {
        inventory
            .windows
            .retain(|window| window.window != WindowId::new(1))
    });
    fx.push_event(BackendEvent::WindowDisappeared(WindowId::new(1)));
    settle(&mut fx);
    assert!(fx.session.state().window(WindowId::new(1)).is_none());
    assert_eq!(tiled(&fx), [2, 3]);
    assert_eq!(
        fx.session
            .state()
            .effective(Some(output_id(&fx.session, "A")))
            .layout(),
        tessera_core::layout::LayoutId::Tall
    );
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_undo
            .is_none()
    );
    let mut reopened = tessera_app_test_support::harness::reopen(&fx.config, &fx.shared);
    reopened.handle(Input::Start).result.unwrap();
    let a = output_id(&reopened, "A");
    assert_eq!(
        reopened.state().effective(Some(a)).layout(),
        tessera_core::layout::LayoutId::Tall
    );
}
#[test]
fn swap_offer_unconfirmed_swap_rolls_back_without_losing_new_window() {
    let mut fx = start("tall", &[(1, 700), (2, 100), (3, 101)]);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2)
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
        .unwrap();
    assert_unconfirmed(&fx);
    assert_eq!(tiled(&fx), [2, 1, 3]);
    edit(&fx, |inventory| {
        inventory
            .windows
            .push(window(5, SCREEN_A, rect(100, 100, 800, 700)))
    });
    fx.push_event(BackendEvent::WindowAppeared(WindowId::new(5)));
    settle(&mut fx);
    assert!(
        fx.session.state().window(WindowId::new(5)).is_some(),
        "window 5 must be observed"
    );
    assert_eq!(tiled(&fx), [2, 3, 5]);
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(1))
            .unwrap()
            .output(),
        output_id(&fx.session, "B")
    );
    assert_eq!(
        fx.session
            .state()
            .effective(Some(output_id(&fx.session, "A")))
            .layout(),
        tessera_core::layout::LayoutId::Tall
    );
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_undo
            .is_none()
    );
}
#[test]
fn swap_offer_undo_restores_saved_bsp_tree() {
    let mut fx = start("bsp", &[(1, 600), (2, 300), (3, 300)]);
    let before = frames(&fx);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2)
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
        .unwrap();
    settle(&mut fx);
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_undo
            .is_some()
    );
    fx.handle(Input::Action(format!("swap-offer-undo:{id}")))
        .unwrap();
    settle(&mut fx);
    assert_eq!(tiled(&fx), [1, 2, 3]);
    assert_eq!(
        fx.session
            .state()
            .effective(Some(output_id(&fx.session, "A")))
            .layout(),
        tessera_core::layout::LayoutId::Bsp
    );
    assert_eq!(frames(&fx), before);
}
#[test]
fn swap_offer_presentation_mode_suppresses_notice_but_keeps_layouts_action() {
    let mut fx = start("tall", &TALL);
    fx.handle(Input::Command(Command::TogglePresentationMode))
        .unwrap();
    fx.take_feedback();
    let before = frames(&fx);
    let result = fx.session.handle(Input::Command(Command::SwapWindows {
        left: WindowId::new(1),
        right: WindowId::new(2),
    }));
    assert!(result.result.is_err());
    assert!(result.feedback.is_empty());
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    assert_eq!(frames(&fx), before);
    fx.handle(Input::Preferences(
        tessera_ui::preferences::PreferencesChange::AnswerSwap {
            id,
            answer: tessera_ui::preferences::SwapAnswer::Apply,
        },
    ))
    .unwrap();
    settle(&mut fx);
    assert_eq!(tiled(&fx), [2, 1, 3]);
}
#[test]
fn swap_offer_no_fit_explains_count_without_an_action() {
    let mut fx = start("tall", &TALL);
    {
        let mut metadata = fx.shared.metadata.lock().unwrap();
        for (id, width) in [(1, 500), (2, 500), (3, 300)] {
            metadata.get_mut(&WindowId::new(id)).unwrap().minimum_size = Some(MinimumClientSize {
                width,
                height: if id == 1 { 700 } else { 300 },
            });
            fx.push_event(BackendEvent::WindowMetadataChanged(WindowId::new(id)));
        }
    }
    settle(&mut fx);
    let handled = fx.session.handle(Input::Command(Command::SwapWindows {
        left: WindowId::new(1),
        right: WindowId::new(2),
    }));
    assert!(handled.result.is_err());
    assert!(matches!(
        fx.session
            .swap_search_outcome()
            .map(|result| &result.result),
        Some(tessera_core::layout::SwapSearchResult::NoFit)
    ));
    let [notice] = handled.feedback.as_slice() else {
        panic!("one explanation expected");
    };
    assert!(notice.unasked);
    assert!(notice.actions.is_none());
    assert!(notice.text.contains("3 windows"), "{}", notice.text);
    let tree = tessera_ui::toolkit::tray::notification_of("Tessera", notice);
    assert!(tree.root().notice_picture.is_none());
}
#[test]
fn swap_offer_notice_requires_explicit_button_and_routes_its_callback() {
    use tessera_ui::preferences::SwapAnswer;
    use tessera_ui::tray::TrayAction;
    let mut fx = start("tall", &TALL);
    let before = frames(&fx);
    let result = fx.session.handle(Input::Command(Command::SwapWindows {
        left: WindowId::new(1),
        right: WindowId::new(2),
    }));
    assert!(result.result.is_err());
    let [notice] = result.feedback.as_slice() else {
        panic!("one interactive offer is expected");
    };
    assert!(notice.unasked);
    assert!(!notice.body_action);
    let tree = tessera_ui::hud::Hud::tree(notice);
    let lines = tree
        .root()
        .children
        .iter()
        .find(|node| {
            node.children
                .iter()
                .any(|child| child.kind == tessera_ui::toolkit::component::NodeKind::Button)
        })
        .unwrap();
    let kinds = lines
        .children
        .iter()
        .map(|node| node.kind)
        .collect::<Vec<_>>();
    let comparison_index = lines
        .children
        .iter()
        .position(|node| {
            node.children.iter().any(|child| {
                child.children.iter().any(|grandchild| {
                    grandchild.kind == tessera_ui::toolkit::component::NodeKind::Preview
                })
            })
        })
        .expect("comparison is in the content column");
    assert!(
        comparison_index > 0
            && kinds[comparison_index + 1] == tessera_ui::toolkit::component::NodeKind::Button
    );
    let previews: Vec<_> = tree
        .nodes()
        .filter(|node| node.kind == tessera_ui::toolkit::component::NodeKind::Preview)
        .collect();
    assert_eq!(
        previews.len(),
        2,
        "the actual offer contains both comparison pictures"
    );
    let parts = tessera_ui::toolkit::hud::HudParts::of(&tree).unwrap();
    let comparison = parts
        .comparison
        .expect("the HUD exposes its two comparison samples");
    assert_eq!(comparison.now.id, previews[0].id);
    assert_eq!(comparison.suggested.id, previews[1].id);
    for preview in &previews {
        assert!(preview.accessible_name.is_some());
        assert_eq!(preview.miniature.as_ref().unwrap().tiled.len(), 4);
    }
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let resolve = |node: &tessera_ui::toolkit::component::TreeNode| {
        tessera_ui::toolkit::factory::ResolvedNode::of(
            node,
            None,
            0,
            tessera_ui::toolkit::factory::Position::Frame(tessera_ui::toolkit::layout::Rect {
                x: 0,
                y: 0,
                width: 160,
                height: 100,
            }),
            &localizer,
            tessera_ui::toolkit::drawn::DrawnValues::DEFAULT.into(),
        )
    };
    let context = tessera_ui::preview::artwork::PictureContext {
        dark: false,
        high_contrast: false,
        size: (160., 100.),
        playback: tessera_ui::preview::artwork::Playback::At(0),
    };
    let prepared = resolve(previews[0])
        .prepared_swap(&resolve(previews[1]), context, (160, 100), false)
        .expect("actual nodes prepare a paired animation");
    let hud_frames = tessera_ui::preview::artwork::PreparedSwap::for_hud(
        previews[0].miniature.as_ref().unwrap(),
        previews[1].miniature.as_ref().unwrap(),
        &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        (160, 100),
        false,
        false,
    )
    .expect("actual offer prepares HUD-styled frames");
    assert_ne!(hud_frames.at(0)[0].pixels, hud_frames.at(600)[0].pixels);
    assert!(std::ptr::eq(hud_frames.at(600), hud_frames.at(3050)));
    assert!(std::ptr::eq(hud_frames.at(4900), hud_frames.at(8000)));
    let still = tessera_ui::preview::artwork::PreparedSwap::for_hud(
        previews[0].miniature.as_ref().unwrap(),
        previews[1].miniature.as_ref().unwrap(),
        &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        (160, 100),
        false,
        true,
    )
    .unwrap();
    assert_eq!(hud_frames.at(4900)[0].pixels, still.at(0)[0].pixels);
    assert_eq!(hud_frames.at(4900)[1].pixels, still.at(0)[1].pixels);
    assert!(std::ptr::eq(still.at(0), still.at(4900)));
    let resized = tessera_ui::preview::artwork::PreparedSwap::for_hud(
        previews[0].miniature.as_ref().unwrap(),
        previews[1].miniature.as_ref().unwrap(),
        &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        (80, 50),
        true,
        true,
    )
    .unwrap();
    assert_eq!(
        (
            resized.at(0)[0].pixels.width,
            resized.at(0)[0].pixels.height
        ),
        (80, 50)
    );
    assert_ne!(resized.at(0)[0].pixels, still.at(0)[0].pixels);
    let dark = tessera_ui::preview::artwork::PreparedSwap::for_hud(
        previews[0].miniature.as_ref().unwrap(),
        previews[1].miniature.as_ref().unwrap(),
        &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        (160, 100),
        true,
        true,
    )
    .unwrap();
    assert_ne!(dark.at(0)[0].pixels, still.at(0)[0].pixels);
    assert_ne!(prepared.at(0)[0].pixels, prepared.at(600)[0].pixels);
    let (apply, dismiss) = notice.actions.as_ref().unwrap();
    let TrayAction::AnswerSwap {
        id,
        answer: SwapAnswer::Apply,
    } = &apply.action
    else {
        panic!("expected Apply");
    };
    assert!(
        matches!(dismiss.as_ref().map(|action| &action.action), Some(TrayAction::AnswerSwap { id: other, answer: SwapAnswer::Dismiss }) if other == id)
    );
    assert_eq!(frames(&fx), before);
    fx.handle(Input::Tray(apply.action.clone())).unwrap();
    settle(&mut fx);
    assert_eq!(tiled(&fx), [2, 1, 3]);
}

#[test]
fn swap_picture_real_offer_and_receipt_have_native_stills() {
    use tessera_ui::notification::NoticePicture;
    let mut fx = start("tall", &TALL);
    let outcome = fx.session.handle(Input::Command(Command::SwapWindows {
        left: WindowId::new(1),
        right: WindowId::new(2),
    }));
    let offer = outcome
        .feedback
        .iter()
        .find(|notice| notice.comparison.is_some())
        .expect("offer");
    let tree = tessera_ui::toolkit::tray::notification_of("Tessera", offer);
    assert!(matches!(
        tree.root().notice_picture,
        Some(NoticePicture::Comparison { .. })
    ));
    let apply = offer.actions.as_ref().unwrap().0.action.clone();
    let mut notices = fx.session.handle(Input::Tray(apply)).feedback;
    for _ in 0..12 {
        let result = fx.session.handle(Input::Tick);
        result.result.unwrap();
        notices.extend(result.feedback);
    }
    let receipt = notices
        .iter()
        .find(|notice| {
            notice.actions.as_ref().is_some_and(|(action, _)| {
                matches!(
                    action.action,
                    tessera_ui::tray::TrayAction::AnswerSwap {
                        answer: tessera_ui::preferences::SwapAnswer::Undo,
                        ..
                    }
                )
            })
        })
        .expect("receipt");
    let tree = tessera_ui::toolkit::tray::notification_of("Tessera", receipt);
    assert!(matches!(
        tree.root().notice_picture,
        Some(NoticePicture::Applied { .. })
    ));
}
#[test]
fn swap_offer_accept_keeps_layout_cycle_after_reload() {
    let mut fx = start("tall", &TALL);
    let cycle = fx.session.state().configured_layouts().to_vec();
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2)
        }))
        .is_err()
    );
    settle(&mut fx);
    let offer = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap();
    assert!(offer.outside_cycle);
    fx.handle(Input::Action(format!("swap-offer-accept:{}", offer.id)))
        .unwrap();
    settle(&mut fx);
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_undo
            .is_some()
    );
    assert_eq!(fx.session.state().configured_layouts(), cycle);
    let mut reopened = tessera_app_test_support::harness::reopen(&fx.config, &fx.shared);
    reopened.handle(Input::Start).result.unwrap();
    assert_eq!(reopened.state().configured_layouts(), cycle);
}
#[test]
fn swap_offer_partial_backend_denial_restores_before_without_receipt() {
    let mut fx = start("tall", &TALL);
    let clock = fx.manual_clock();
    let before = frames(&fx);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2)
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    fx.shared.take();
    *fx.shared.faults.deny_geometry_window.lock().unwrap() = Some(WindowId::new(2));
    let _ = fx.handle(Input::Action(format!("swap-offer-accept:{id}")));
    assert!(
        fx.shared
            .take()
            .iter()
            .any(|entry| entry == "geometry-denied:2")
    );
    *fx.shared.faults.deny_geometry_window.lock().unwrap() = None;
    clock.advance(tessera_control::CONFIRM_DEADLINE + std::time::Duration::from_secs(1));
    settle(&mut fx);
    assert_eq!(tiled(&fx), [1, 2, 3]);
    assert_eq!(frames(&fx), before);
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_undo
            .is_none()
    );
}
#[rstest]
#[case::acceptance(false)]
#[case::undo(true)]
fn swap_offer_cross_output_does_not_resurrect_disconnected_monitor(#[case] during_undo: bool) {
    let mut fx = start("tall", &TALL);
    let clock = fx.manual_clock();
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(4),
        WindowMetadata {
            minimum_size: Some(MinimumClientSize {
                width: 100,
                height: 700,
            }),
            ..WindowMetadata::default()
        },
    );
    fx.push_event(BackendEvent::WindowMetadataChanged(WindowId::new(4)));
    settle(&mut fx);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(2),
            right: WindowId::new(4)
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    if during_undo {
        fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
            .unwrap();
        settle(&mut fx);
        assert!(
            tessera_app::wiring::preferences_model(&fx.session)
                .swap_undo
                .is_some()
        );
    }
    let operation = if during_undo { "undo" } else { "accept" };
    fx.handle(Input::Action(format!("swap-offer-{operation}:{id}")))
        .unwrap();
    if !during_undo {
        assert_unconfirmed(&fx);
    }
    let removed = if during_undo { SCREEN_B } else { SCREEN_A };
    let remaining = if during_undo { SCREEN_A } else { SCREEN_B };
    edit(&fx, |inventory| {
        inventory.outputs.retain(|output| output.output != removed);
        for window in &mut inventory.windows {
            window.output = Some(remaining);
        }
    });
    fx.push_event(BackendEvent::OutputsChanged);
    fx.handle(Input::Tick).unwrap();
    clock.advance(std::time::Duration::from_secs(3));
    settle(&mut fx);
    assert_eq!(fx.session.state().outputs.len(), 1);
    let surviving_output = fx.session.state().outputs[0].id;
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(2))
            .unwrap()
            .output(),
        surviving_output
    );
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_undo
            .is_none()
    );
}
#[rstest]
#[case::acceptance(false)]
#[case::undo(true)]
fn swap_offer_cross_output_user_move_is_preserved_while_other_participant_reverts(
    #[case] during_undo: bool,
) {
    let mut fx = start("tall", &TALL);
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(4),
        WindowMetadata {
            minimum_size: Some(MinimumClientSize {
                width: 100,
                height: 700,
            }),
            ..WindowMetadata::default()
        },
    );
    fx.push_event(BackendEvent::WindowMetadataChanged(WindowId::new(4)));
    settle(&mut fx);
    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");
    fx.handle(Input::Preferences(
        tessera_ui::preferences::PreferencesChange::SetMouseSwapsWindows(false),
    ))
    .unwrap();
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(2),
            right: WindowId::new(4)
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    if during_undo {
        fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
            .unwrap();
        settle(&mut fx);
        assert!(
            tessera_app::wiring::preferences_model(&fx.session)
                .swap_undo
                .is_some()
        );
    }
    let operation = if during_undo { "undo" } else { "accept" };
    fx.handle(Input::Action(format!("swap-offer-{operation}:{id}")))
        .unwrap();
    if !during_undo {
        assert_unconfirmed(&fx);
    }
    let target = if during_undo { SCREEN_B } else { SCREEN_A };
    let frame = if during_undo {
        rect(1400, 40, 400, 700)
    } else {
        rect(30, 40, 400, 700)
    };
    edit(&fx, |inventory| {
        let window = inventory
            .windows
            .iter_mut()
            .find(|window| window.window == WindowId::new(2))
            .unwrap();
        window.output = Some(target);
        window.frame = frame;
        window.client = frame;
    });
    fx.push_event(BackendEvent::WindowDragged {
        window: WindowId::new(2),
        frame,
    });
    fx.push_event(BackendEvent::WindowDropped {
        window: WindowId::new(2),
        target: DropTarget::Position {
            x: frame.x() + 50,
            y: frame.y() + 50,
        },
    });
    settle(&mut fx);
    let messages = fx.take_feedback();
    let log = fx.shared.take();
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(2))
            .unwrap()
            .output(),
        if during_undo { b } else { a }
    );
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(4))
            .unwrap()
            .output(),
        if during_undo { a } else { b },
        "feedback={messages:?} backend={log:?} areas={:?}",
        fx.session.state().areas
    );
    let output = if during_undo { a } else { b };
    let expected = fx
        .session
        .state()
        .placements_for_output(output)
        .unwrap()
        .into_iter()
        .find(|placement| placement.window == WindowId::new(4))
        .unwrap()
        .frame;
    let inventory = fx.shared.inventory.lock().unwrap();
    let actual = inventory
        .as_ref()
        .unwrap()
        .windows
        .iter()
        .find(|window| window.window == WindowId::new(4))
        .unwrap()
        .frame;
    assert_eq!(
        actual, expected,
        "the unaffected participant reaches its original slot"
    );
}
#[rstest]
#[case::acceptance(false)]
#[case::undo(true)]
fn swap_offer_cross_output_survivor_returns_when_partner_disappears(#[case] during_undo: bool) {
    let mut fx = start("tall", &TALL);
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(4),
        WindowMetadata {
            minimum_size: Some(MinimumClientSize {
                width: 100,
                height: 700,
            }),
            ..WindowMetadata::default()
        },
    );
    fx.push_event(BackendEvent::WindowMetadataChanged(WindowId::new(4)));
    settle(&mut fx);
    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(2),
            right: WindowId::new(4)
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    if during_undo {
        fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
            .unwrap();
        settle(&mut fx);
        assert!(
            tessera_app::wiring::preferences_model(&fx.session)
                .swap_undo
                .is_some()
        );
    }
    let operation = if during_undo { "undo" } else { "accept" };
    fx.handle(Input::Action(format!("swap-offer-{operation}:{id}")))
        .unwrap();
    if !during_undo {
        assert_unconfirmed(&fx);
    }
    edit(&fx, |inventory| {
        inventory
            .windows
            .retain(|window| window.window != WindowId::new(4))
    });
    fx.push_event(BackendEvent::WindowDisappeared(WindowId::new(4)));
    settle(&mut fx);
    assert!(fx.session.state().window(WindowId::new(4)).is_none());
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(2))
            .unwrap()
            .output(),
        if during_undo { b } else { a }
    );
    let output = if during_undo { b } else { a };
    let expected = fx
        .session
        .state()
        .placements_for_output(output)
        .unwrap()
        .into_iter()
        .find(|placement| placement.window == WindowId::new(2))
        .unwrap()
        .frame;
    let inventory = fx.shared.inventory.lock().unwrap();
    let actual = inventory
        .as_ref()
        .unwrap()
        .windows
        .iter()
        .find(|window| window.window == WindowId::new(2))
        .unwrap()
        .frame;
    assert_eq!(actual, expected, "the survivor reaches its reconciled slot");
}
#[test]
fn swap_offer_cross_output_accept_and_undo_restore_both_monitors() {
    let mut fx = start("tall", &TALL);
    fx.shared.metadata.lock().unwrap().insert(
        WindowId::new(4),
        WindowMetadata {
            minimum_size: Some(MinimumClientSize {
                width: 100,
                height: 700,
            }),
            ..WindowMetadata::default()
        },
    );
    fx.push_event(BackendEvent::WindowMetadataChanged(WindowId::new(4)));
    settle(&mut fx);
    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");
    let before = frames(&fx);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(2),
            right: WindowId::new(4)
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    assert_eq!(frames(&fx), before);
    fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
        .unwrap();
    settle(&mut fx);
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(4))
            .unwrap()
            .output(),
        a
    );
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(2))
            .unwrap()
            .output(),
        b
    );
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_undo
            .is_some()
    );
    fx.handle(Input::Action(format!("swap-offer-undo:{id}")))
        .unwrap();
    settle(&mut fx);
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(2))
            .unwrap()
            .output(),
        a
    );
    assert_eq!(
        fx.session
            .state()
            .window(WindowId::new(4))
            .unwrap()
            .output(),
        b
    );
    assert_eq!(frames(&fx), before);
}
#[test]
fn swap_offer_lifecycle_projects_a_real_offer_without_moving_windows() {
    let mut fx = start("tall", &TALL);
    let before = frames(&fx);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2),
        }))
        .is_err()
    );
    settle(&mut fx);
    let model = tessera_app::wiring::preferences_model(&fx.session);
    let offer = model
        .swap_offer
        .expect("a refused swap offers a fitting layout");
    assert!(!offer.id.is_empty());
    assert!(!offer.layout.is_empty());
    assert_eq!(frames(&fx), before);
}
#[test]
fn swap_offer_lifecycle_dismisses_only_the_current_offer() {
    let mut fx = start("tall", &TALL);
    let before = frames(&fx);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2),
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    fx.handle(Input::Action("swap-offer-dismiss:stale".into()))
        .unwrap();
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_offer
            .is_some()
    );
    fx.handle(Input::Action(format!("swap-offer-dismiss:{id}")))
        .unwrap();
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_offer
            .is_none()
    );
    assert_eq!(frames(&fx), before);
    assert_eq!(tiled(&fx), [1, 2, 3]);
}

#[test]
fn swap_offer_lifecycle_does_not_revive_after_layout_changes_back() {
    let mut fx = start("tall", &TALL);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2),
        }))
        .is_err()
    );
    assert!(fx.session.swap_search_outcome().is_some());
    fx.handle(Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Column,
    )))
    .unwrap();
    settle(&mut fx);
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_offer
            .is_none()
    );
    assert!(fx.session.swap_search_outcome().is_none());
    fx.handle(Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Tall,
    )))
    .unwrap();
    settle(&mut fx);
    assert!(fx.session.swap_search_outcome().is_none());
}
#[test]
fn swap_offer_copy_response_explains_an_anonymous_conflict_without_identifiers() {
    let mut fx = start("tall", &TALL);
    let error = fx
        .handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2),
        }))
        .unwrap_err();
    let text = error.render(&tessera_i18n::Localizer::with_locale("en"));
    assert!(
        text.contains("These windows do not fit together here."),
        "{text}"
    );
    assert!(!text.contains("window 1"), "{text}");
}
#[test]
fn swap_offer_copy_agent_receives_the_conflict_without_a_notice() {
    use tessera_app::control::{ControlJob, PendingOps};
    use tessera_control::{AgentRequest, CONFIRM_DEADLINE, Request, Response};
    use tessera_core::mcp::Outcome;
    let mut fx = start("tall", &TALL);
    let (reply, mut receiver) = tokio::sync::oneshot::channel();
    PendingOps::default().submit(
        &mut fx.session,
        &|_| true,
        ControlJob {
            number: None,
            request: Request::Agent(AgentRequest::Mutate {
                tool: "swap_windows",
                command: Command::SwapWindows {
                    left: WindowId::new(1),
                    right: WindowId::new(2),
                },
            }),
            deadline: CONFIRM_DEADLINE,
            reply,
        },
        std::time::Instant::now(),
    );
    let Response::Mutation(
        Outcome::Rejected {
            detail: Some(text), ..
        },
        _,
    ) = receiver.try_recv().unwrap()
    else {
        panic!("expected a refused swap");
    };
    assert_eq!(text, "These windows do not fit together here.");
    assert!(fx.take_feedback().is_empty());
}
#[test]
fn a_flip_that_does_not_fit_is_refused() {
    let mut fx = start("bsp", &[(1, 500), (2, 500)]);
    let before = (tiled(&fx), frames(&fx));
    assert_eq!(before.0, [1, 2], "the setup");

    assert!(fx.handle(Input::Command(Command::FlipBspSplit)).is_err());
    settle(&mut fx);

    assert_eq!((tiled(&fx), frames(&fx)), before);
    assert_eq!(fx.take_feedback(), [REFUSED]);
    assert!(
        fx.session.swap_search_outcome().is_none(),
        "a split flip is not a swap offer"
    );
}

/// A named swap uses the windows' output, even when focus is on another output.
#[test]
fn a_named_swap_is_refused_on_its_own_monitor_when_focus_is_elsewhere() {
    let mut fx = start("tall", &TALL);
    let on_b = Some(WindowId::new(4));
    edit(&fx, |inventory| inventory.active_window = on_b);
    fx.push_event(BackendEvent::ActiveWindowChanged(on_b));
    settle(&mut fx);
    fx.take_feedback();

    let swap = Command::SwapWindows {
        left: WindowId::new(1),
        right: WindowId::new(2),
    };
    let before = frames(&fx);
    assert!(fx.handle(Input::Command(swap)).is_err());
    settle(&mut fx);
    assert_refused_swap(&mut fx, &before);
}

/// An infeasible drop restores the pre-drag frames.
#[test]
fn a_drop_preserves_tall_when_its_new_order_cannot_fit() {
    let mut fx = start("tall", &TALL);
    let before = frames(&fx);
    edit(&fx, |inventory| {
        let dragged = &mut inventory.windows[1];
        dragged.frame = rect(40, 40, 640, 400);
        dragged.client = dragged.frame;
    });
    fx.push_event(BackendEvent::WindowDropped {
        window: WindowId::new(2),
        target: DropTarget::OverWindow(WindowId::new(1)),
    });
    settle(&mut fx);

    assert_refused_swap(&mut fx, &before);
}
#[rstest]
#[case(false)]
#[case(true)]
fn swap_offer_accept_applies_and_undo_restores_the_exchange(#[case] preferences: bool) {
    let mut fx = start("tall", &TALL);
    let before = frames(&fx);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2),
        }))
        .is_err()
    );
    settle(&mut fx);
    let offer = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .expect("offer");
    assert_eq!(tiled(&fx), [1, 2, 3]);
    assert_eq!(frames(&fx), before);
    let answer = |answer| {
        Input::Preferences(tessera_ui::preferences::PreferencesChange::AnswerSwap {
            id: offer.id.clone(),
            answer,
        })
    };
    let apply = if preferences {
        answer(tessera_ui::preferences::SwapAnswer::Apply)
    } else {
        Input::Action(format!("swap-offer-accept:{}", offer.id))
    };
    fx.handle(apply).unwrap();
    settle(&mut fx);
    assert_eq!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_undo
            .as_ref()
            .map(|row| row.id.as_str()),
        Some(offer.id.as_str())
    );
    assert_eq!(tiled(&fx), [2, 1, 3]);
    assert_ne!(
        fx.session
            .state()
            .effective(Some(output_id(&fx.session, "A")))
            .layout(),
        tessera_core::layout::LayoutId::Tall
    );
    let undo = if preferences {
        answer(tessera_ui::preferences::SwapAnswer::Undo)
    } else {
        Input::Action(format!("swap-offer-undo:{}", offer.id))
    };
    fx.handle(undo).unwrap();
    settle(&mut fx);
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_undo
            .is_none()
    );
    assert_eq!(tiled(&fx), [1, 2, 3]);
    assert_eq!(
        fx.session
            .state()
            .effective(Some(output_id(&fx.session, "A")))
            .layout(),
        tessera_core::layout::LayoutId::Tall
    );
}
#[test]
fn swap_offer_accept_failed_save_changes_no_windows() {
    let mut fx = start("tall", &TALL);
    let before = frames(&fx);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2)
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    std::fs::remove_file(&fx.config).unwrap();
    std::fs::create_dir(&fx.config).unwrap();
    assert!(
        fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
            .is_err()
    );
    assert_eq!(tiled(&fx), [1, 2, 3]);
    assert_eq!(frames(&fx), before);
    assert!(
        tessera_app::wiring::preferences_model(&fx.session)
            .swap_offer
            .is_some()
    );
}

#[test]
fn swap_offer_accept_ignores_a_stale_action() {
    let mut fx = start("tall", &TALL);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2)
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    fx.handle(Input::Command(Command::SelectLayout(
        tessera_core::layout::LayoutId::Column,
    )))
    .unwrap();
    settle(&mut fx);
    let before = frames(&fx);
    fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
        .unwrap();
    settle(&mut fx);
    assert_eq!(frames(&fx), before);
    assert_eq!(tiled(&fx), [1, 2, 3]);
}
#[test]
fn swap_offer_accept_unconfirmed_frames_restore_previous_arrangement() {
    let mut fx = start("tall", &TALL);
    let clock = fx.manual_clock();
    let before = frames(&fx);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2)
        }))
        .is_err()
    );
    settle(&mut fx);
    let id = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap()
        .id;
    // The windows return to their old frames, so the swap never shows on the desktop.
    *fx.shared.windows_go_back.lock().unwrap() = true;
    fx.handle(Input::Action(format!("swap-offer-accept:{id}")))
        .unwrap();
    settle(&mut fx);
    clock.advance(tessera_control::CONFIRM_DEADLINE + std::time::Duration::from_secs(1));
    settle(&mut fx);
    assert_eq!(tiled(&fx), [1, 2, 3]);
    assert_eq!(
        fx.session
            .state()
            .effective(Some(output_id(&fx.session, "A")))
            .layout(),
        tessera_core::layout::LayoutId::Tall
    );
    assert_eq!(frames(&fx), before);
}
#[rstest]
#[case::current(false, false, false, false)]
#[case::changed_script(true, false, false, false)]
#[case::licence_lost(false, true, false, false)]
#[case::lease_expired(false, false, true, false)]
#[case::lease_expired_and_projected(false, false, true, true)]
fn swap_offer_accept_rechecks_custom_script_and_undo_restores_native_layout(
    #[case] stale: bool,
    #[case] licence_lost: bool,
    #[case] lease_expired: bool,
    #[case] project_expiry: bool,
) {
    use std::sync::{Arc, Mutex};
    use tessera_app::{EvaluationOutcome, LayoutResult};
    use tessera_app_test_support::{FakeCustomLayouts, harness::pro};
    use tessera_core::layout::Placement;
    let mut fx = start("tall", &TALL);
    let expired = std::rc::Rc::new(std::cell::Cell::new(false));
    if lease_expired {
        use tessera_app::{
            AppError, Feature, FeatureGate, LicenseChange, LicensePort, LicenseState,
        };
        struct Expiring(std::rc::Rc<std::cell::Cell<bool>>);
        impl LicensePort for Expiring {
            fn access(&self, _: Option<tessera_ui::Platform>) -> Result<LicenseState, AppError> {
                Ok(pro())
            }
            fn gate(&self, _: &LicenseState, _: Feature) -> FeatureGate {
                FeatureGate::Available
            }
            fn require(&self, _: &LicenseState, _: Feature) -> Result<(), AppError> {
                if self.0.get() {
                    Err(AppError::new(tessera_i18n::ids::ERROR_PRO_REQUIRED))
                } else {
                    Ok(())
                }
            }
            fn change(
                &self,
                _: Option<tessera_ui::Platform>,
                _: LicenseChange<'_>,
            ) -> Result<(), AppError> {
                Err(AppError::new(tessera_i18n::ids::ERROR_PRO_REQUIRED))
            }
            fn report(&self, _: &LicenseState) -> Option<serde_json::Value> {
                None
            }
        }
        static FACTORY: std::sync::OnceLock<tessera_app_test_support::harness::Factory> =
            std::sync::OnceLock::new();
        let factory = FACTORY
            .get_or_init(|| tessera_app_test_support::harness::Factory(Arc::clone(&fx.shared)));
        let registry = tessera_backend::BackendRegistry::new().register(factory);
        let env = tessera_app::wiring::StartupEnv::hermetic();
        fx.session = tessera_app::wiring::App::load_with_registry_and_env(
            fx.config.clone(),
            "en",
            &registry,
            Box::new(tessera_app::wiring::SystemClock),
            tessera_app::wiring::StartupEnv {
                extensions: tessera_app::Extensions::none().with_license(Expiring(expired.clone())),
                ..env
            },
        )
        .unwrap()
        .0;
        fx.session.with_feature_access(pro());
        fx.handle(Input::Start).unwrap();
        settle(&mut fx);
    }
    fx.session.with_feature_access(pro());
    let answers = Arc::new(Mutex::new(Vec::new()));
    fx.session.install_custom_layouts(Box::new(
        FakeCustomLayouts::with_scripts(&[("custom-fit", "original script")])
            .trial_answered_by(&answers),
    ));
    {
        let mut metadata = fx.shared.metadata.lock().unwrap();
        for (id, width) in [(1, 500), (2, 500), (3, 300)] {
            let window = metadata.get_mut(&WindowId::new(id)).unwrap();
            window.minimum_size = Some(MinimumClientSize {
                width,
                height: if id == 1 { 700 } else { 300 },
            });
            fx.push_event(BackendEvent::WindowMetadataChanged(WindowId::new(id)));
        }
    }
    fx.handle(Input::Tick).unwrap();
    settle(&mut fx);
    let before = frames(&fx);
    assert!(
        fx.handle(Input::Command(Command::SwapWindows {
            left: WindowId::new(1),
            right: WindowId::new(2)
        }))
        .is_err()
    );
    assert_eq!(frames(&fx), before);
    let custom = vec![
        Placement {
            window: WindowId::new(1),
            frame: rect(5, 5, 600, 790),
        },
        Placement {
            window: WindowId::new(2),
            frame: rect(610, 5, 665, 380),
        },
        Placement {
            window: WindowId::new(3),
            frame: rect(610, 390, 665, 405),
        },
    ];
    let output = output_id(&fx.session, "A");
    answers.lock().unwrap().push((
        output,
        LayoutResult::Done(EvaluationOutcome {
            placements: custom.clone(),
            main_window: Some(WindowId::new(1)),
            state: None,
        }),
    ));
    let mut notices = Vec::new();
    for _ in 0..8 {
        let handled = fx.session.handle(Input::Tick);
        handled.result.unwrap();
        notices.extend(handled.feedback);
    }
    let notice = notices
        .iter()
        .find(|notice| notice.comparison.is_some())
        .expect("custom offer has comparison pictures");
    let tree = tessera_ui::hud::Hud::tree(notice);
    let pictures = tessera_ui::toolkit::hud::HudParts::of(&tree)
        .unwrap()
        .comparison
        .unwrap();
    let actual = pictures.suggested.miniature.as_ref().unwrap();
    assert_eq!(actual.tiled.len(), custom.len());
    assert_eq!(
        pictures
            .suggested_name
            .text
            .as_ref()
            .unwrap()
            .resolve(&tessera_i18n::Localizer::with_locale("en")),
        "custom-fit"
    );
    assert_eq!(actual.tiled[0].window, Some(WindowId::new(1)));
    let work = fx.session.state().work_areas()[&output];
    assert_eq!(
        actual.tiled[0].rect.width,
        f64::from(custom[0].frame.width()) * 160.0 / f64::from(work.width())
    );
    assert_eq!(
        actual.tiled[0].rect.height,
        f64::from(custom[0].frame.height()) * 100.0 / f64::from(work.height())
    );
    let mut offer = tessera_app::wiring::preferences_model(&fx.session)
        .swap_offer
        .unwrap();
    assert_eq!(
        fx.session.swap_search_outcome().unwrap().result,
        tessera_core::layout::SwapSearchResult::Found(tessera_core::layout::SwapChoice::Custom(
            "custom-fit".into()
        ))
    );
    if lease_expired {
        assert!(fx.session.state().policy.custom_layouts);
        expired.set(true);
        assert!(
            fx.session.state().policy.custom_layouts,
            "the policy was not projected again"
        );
        assert!(
            fx.session.swap_search_outcome().is_none(),
            "an expired custom offer stays visible"
        );
        assert!(
            tessera_app::wiring::preferences_model(&fx.session)
                .swap_offer
                .is_none()
        );
        let action = notice.actions.as_ref().unwrap().0.action.clone();
        if project_expiry {
            fx.session
                .with_feature_access(tessera_app_test_support::harness::free());
            settle(&mut fx);
        }
        let result = fx.session.handle(Input::Tray(action));
        result.result.unwrap();
        assert!(
            result
                .feedback
                .iter()
                .any(|notice| notice.text == "Tessera Pro is no longer active.")
        );
        assert_eq!(frames(&fx), before);
        assert_eq!(fx.session.pending_custom_layouts(), 0);
        return;
    }
    if licence_lost {
        fx.session
            .with_feature_access(tessera_app_test_support::harness::free());
        let before_accept = frames(&fx);
        fx.handle(Input::Action(format!("swap-offer-accept:{}", offer.id)))
            .unwrap();
        settle(&mut fx);
        assert_eq!(fx.session.pending_custom_layouts(), 0);
        assert_eq!(frames(&fx), before_accept);
        return;
    }
    if stale {
        fx.session.install_custom_layouts(Box::new(
            FakeCustomLayouts::with_scripts(&[("custom-fit", "changed script")])
                .trial_answered_by(&answers),
        ));
        fx.handle(Input::Action(format!("swap-offer-accept:{}", offer.id)))
            .unwrap();
        assert_eq!(frames(&fx), before);
        answers.lock().unwrap().push((
            output,
            LayoutResult::Done(EvaluationOutcome {
                placements: custom.clone(),
                main_window: Some(WindowId::new(1)),
                state: None,
            }),
        ));
        settle(&mut fx);
        let renewed = tessera_app::wiring::preferences_model(&fx.session)
            .swap_offer
            .unwrap();
        assert_ne!(renewed.id, offer.id);
        offer = renewed;
    }
    fx.handle(Input::Action(format!("swap-offer-accept:{}", offer.id)))
        .unwrap();
    assert_eq!(frames(&fx), before);
    answers.lock().unwrap().push((
        output,
        LayoutResult::Done(EvaluationOutcome {
            placements: custom,
            main_window: Some(WindowId::new(1)),
            state: None,
        }),
    ));
    settle(&mut fx);
    assert_eq!(tiled(&fx), [2, 1, 3]);
    assert_eq!(
        fx.session
            .state()
            .custom_layout_key(Some(output_id(&fx.session, "A"))),
        Some("custom-fit")
    );
    fx.handle(Input::Action(format!("swap-offer-undo:{}", offer.id)))
        .unwrap();
    settle(&mut fx);
    assert_eq!(tiled(&fx), [1, 2, 3]);
    assert_eq!(frames(&fx), before);
}
