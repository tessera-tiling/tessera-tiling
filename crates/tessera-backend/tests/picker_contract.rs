// SPDX-License-Identifier: GPL-3.0-or-later
//! Picker facet contract: the facet is optional, and its
//! absence is an explicit unsupported result, never a pick that silently
//! never ends.

use std::sync::Mutex;

use tessera_backend::{
    Availability, BackendError, BackendEvent, BackendFactory, BackendOperation, BackendRegistry,
    BackendSession, BackendSlug, OperationSet, PickerFacet, Probe, SessionDriver, Snapshot,
    validate_required_operations,
};
use tessera_backend_test_support::contract::fakes::{FacetDriver, PRIMARY, required_operations};

/// Every request the adapter with the facet received, in order.
static REQUESTS: Mutex<Vec<&'static str>> = Mutex::new(Vec::new());

struct Driver {
    picker: bool,
    required: FacetDriver,
}

impl SessionDriver for Driver {
    fn session_operations(&self) -> OperationSet {
        self.required.session_operations()
    }
    fn wrapped(&self) -> Option<&dyn SessionDriver> {
        Some(&self.required)
    }

    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        Err(BackendError::malformed("snapshot", "not needed here"))
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(Vec::new())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn picker(&self) -> Option<&dyn PickerFacet> {
        self.picker.then_some(self as &dyn PickerFacet)
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }
}

impl PickerFacet for Driver {
    fn begin_pick(&self) -> Result<(), BackendError> {
        REQUESTS.lock().expect("request log").push("begin");
        Ok(())
    }

    fn cancel_pick(&self) -> Result<(), BackendError> {
        REQUESTS.lock().expect("request log").push("cancel");
        Ok(())
    }
}

/// A driver that keeps every trait default: it never mentions the picker.
/// It declares only what has no default, its screen space.
struct DefaultDriver;

impl SessionDriver for DefaultDriver {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        Err(BackendError::malformed("snapshot", "not needed here"))
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(Vec::new())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }
}

pub(crate) struct Factory {
    picker: bool,
}

impl BackendFactory for Factory {
    fn id(&self) -> BackendSlug {
        PRIMARY
    }

    fn probe(&self) -> Probe {
        let required = OperationSet::tiling_required();
        Probe::available(if self.picker {
            required.with(BackendOperation::WindowPick)
        } else {
            required
        })
    }

    fn open(&self, _probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(Driver {
            picker: self.picker,
            required: required_operations(),
        }))
    }
}

pub(crate) static FACTORY_WITH: Factory = Factory { picker: true };
pub(crate) static FACTORY_WITHOUT: Factory = Factory { picker: false };

fn session(picker: bool) -> BackendSession {
    let registry = BackendRegistry::new().register(if picker {
        &FACTORY_WITH as &dyn BackendFactory
    } else {
        &FACTORY_WITHOUT as &dyn BackendFactory
    });
    registry.select(None).expect("selectable")
}

#[test]
fn a_backend_without_picker_reports_unsupported() {
    let without = session(false);
    match without
        .capabilities()
        .availability(BackendOperation::WindowPick)
    {
        Availability::Unavailable => {}
        other => panic!("expected an unsupported picker facet, got {other:?}"),
    }
    let error = without
        .picker()
        .err()
        .expect("a pick by click must not be offered without the facet");
    assert_eq!(error.operation(), Some(BackendOperation::WindowPick));
    assert!(
        matches!(
            error,
            BackendError::UnsupportedOperation {
                operation: BackendOperation::WindowPick,
                ..
            }
        ),
        "{error:?}"
    );

    // The trait default is what makes the facet absent.
    assert!(DefaultDriver.picker().is_none());

    // With the facet, both requests reach the adapter instead of a stub.
    let with_facet = session(true);
    assert!(
        with_facet
            .capabilities()
            .is_available(BackendOperation::WindowPick)
    );
    let facet = with_facet.picker().expect("picker facet present");
    facet.begin_pick().expect("the adapter starts the pick");
    facet.cancel_pick().expect("the adapter cancels the pick");
    assert_eq!(
        *REQUESTS.lock().expect("request log"),
        vec!["begin", "cancel"]
    );
}

#[test]
fn picker_is_optional_and_not_required() {
    assert!(BackendOperation::ALL.contains(&BackendOperation::WindowPick));
    assert!(!BackendOperation::TILING_REQUIRED.contains(&BackendOperation::WindowPick));
    assert!(!BackendOperation::TILING_REQUIRED.contains(&BackendOperation::WindowPick));
    assert_eq!(BackendOperation::WindowPick.as_str(), "window_pick");
    assert!(OperationSet::all().contains(BackendOperation::WindowPick));

    let required = OperationSet::tiling_required();
    assert_eq!(validate_required_operations(PRIMARY, required), Ok(()));

    // A session without the facet is still selected; the gap is reported.
    let session = session(false);
    assert!(
        session
            .capabilities()
            .unavailable()
            .contains(&BackendOperation::WindowPick)
    );
    assert!(
        session
            .capabilities()
            .describe()
            .contains("window_pick=unavailable")
    );
}

#[test]
fn a_pick_ends_with_one_of_two_events() {
    // The two outcomes are plain events, so a pick never needs a second
    // channel next to the event drain.
    let window = tessera_backend::WindowId::new(0x4a0_0001);
    let picked = BackendEvent::WindowPicked { window };
    assert!(matches!(picked, BackendEvent::WindowPicked { window: w } if w == window));
    assert!(matches!(
        BackendEvent::PickCancelled,
        BackendEvent::PickCancelled
    ));
}
mod machine {
    //! The decision every adapter that reads input shares. An adapter decodes its raw input
    //! into `PickInput` and acts on `PickStep`; this script is that contract.

    use std::time::Instant;

    use tessera_backend::facets::{CANCEL_GRACE, PickButton, PickInput, PickMachine, PickStep};

    const POINT: (i32, i32) = (120, -40);

    #[test]
    fn the_press_is_swallowed_and_the_release_of_the_same_click_ends_the_pick_there() {
        let mut pick = PickMachine::default();
        assert_eq!(
            pick.step(PickInput::ButtonDown(PickButton::Left)),
            PickStep::Swallow
        );
        assert_eq!(
            pick.step(PickInput::ButtonUp(PickButton::Left, POINT)),
            PickStep::Clicked(POINT)
        );
    }

    #[test]
    fn a_release_with_no_press_of_ours_passes_to_the_window_it_began_on() {
        let mut pick = PickMachine::default();
        for button in [PickButton::Left, PickButton::Other] {
            assert_eq!(
                pick.step(PickInput::ButtonUp(button, POINT)),
                PickStep::Pass
            );
        }
    }

    #[test]
    fn escape_with_no_button_down_gives_up_at_once() {
        assert_eq!(
            PickMachine::default().step(PickInput::Escape),
            PickStep::Cancelled
        );
    }

    /// Runs `inputs`: every one is swallowed and the pick ends once, on the last input.
    fn assert_one_swallowed_end(inputs: &[PickInput], end: PickStep) {
        let mut pick = PickMachine::default();
        let steps: Vec<PickStep> = inputs.iter().map(|input| pick.step(*input)).collect();
        let (last, before) = steps.split_last().unwrap();
        assert_eq!(*last, end, "{inputs:?}");
        assert!(
            before.iter().all(|step| *step == PickStep::Swallow),
            "{steps:?}"
        );
    }

    #[test]
    fn a_right_or_middle_click_swallows_the_press_and_gives_up_on_the_release() {
        assert_one_swallowed_end(
            &[
                PickInput::ButtonDown(PickButton::Other),
                PickInput::ButtonUp(PickButton::Other, POINT),
            ],
            PickStep::Cancelled,
        );
    }

    #[test]
    fn a_chord_gives_up_once_every_pressed_button_is_released() {
        assert_one_swallowed_end(
            &[
                PickInput::ButtonDown(PickButton::Other),
                PickInput::ButtonDown(PickButton::Other),
                PickInput::ButtonUp(PickButton::Other, POINT),
                PickInput::ButtonUp(PickButton::Other, POINT),
            ],
            PickStep::Cancelled,
        );
    }

    #[test]
    fn a_left_pressed_after_the_cancel_is_swallowed_to_its_release_too() {
        assert_one_swallowed_end(
            &[
                PickInput::ButtonDown(PickButton::Other),
                PickInput::ButtonDown(PickButton::Left),
                PickInput::ButtonUp(PickButton::Other, POINT),
                PickInput::ButtonUp(PickButton::Left, POINT),
            ],
            PickStep::Cancelled,
        );
    }

    #[test]
    fn a_press_then_escape_gives_up_on_the_release_instead_of_clicking() {
        for button in [PickButton::Left, PickButton::Other] {
            assert_one_swallowed_end(
                &[
                    PickInput::ButtonDown(button),
                    PickInput::Escape,
                    PickInput::ButtonUp(button, POINT),
                ],
                PickStep::Cancelled,
            );
        }
    }

    #[test]
    fn a_cancel_with_a_button_down_waits_for_the_release_and_never_clicks() {
        let start = Instant::now();
        for button in [PickButton::Left, PickButton::Other] {
            let mut pick = PickMachine::default();
            assert_eq!(pick.step(PickInput::ButtonDown(button)), PickStep::Swallow);
            assert_eq!(pick.cancel(start), PickStep::Swallow);
            assert_eq!(pick.cancel_deadline(), Some(start + CANCEL_GRACE));
            // A second cancel inside the grace (the deadline checks again) changes nothing.
            assert_eq!(pick.cancel(start + CANCEL_GRACE / 2), PickStep::Swallow);
            assert_eq!(
                pick.step(PickInput::ButtonUp(button, POINT)),
                PickStep::Cancelled,
                "{button:?}"
            );
        }
    }

    #[test]
    fn a_cancel_still_waiting_for_a_release_that_never_comes_ends_after_the_grace() {
        let start = Instant::now();
        for button in [PickButton::Left, PickButton::Other] {
            let mut pick = PickMachine::default();
            pick.step(PickInput::ButtonDown(button));
            assert_eq!(pick.cancel(start), PickStep::Swallow);
            assert_eq!(pick.cancel(start + CANCEL_GRACE), PickStep::Cancelled);
        }
    }

    #[test]
    fn a_cancel_with_no_button_down_ends_at_once() {
        let mut pick = PickMachine::default();
        assert_eq!(pick.cancel(Instant::now()), PickStep::Cancelled);
        assert_eq!(pick.cancel_deadline(), None);
    }
}
