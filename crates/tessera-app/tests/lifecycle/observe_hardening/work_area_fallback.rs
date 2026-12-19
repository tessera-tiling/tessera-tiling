// SPDX-License-Identifier: GPL-3.0-or-later
//! A work area the backend cannot read now: the last-known area of an output whose
//! coordinate space did not change keeps it tiled; any change withholds it.

use super::*;

use tessera_backend::WorkAreaSource;
use tessera_core::OutputProvenance;
use tessera_core::geometry::RationalScale;

/// Output A with a panel reserving its top 32 px.
const RESERVED_A: Rect = Rect::new(0, 32, 1000, 768).unwrap();

fn work_area(fx: &Fixture, name: &str) -> Option<Rect> {
    fx.session
        .state()
        .work_areas()
        .get(&output_id(&fx.session, name))
        .copied()
}

fn provenance(fx: &Fixture, name: &str) -> Option<OutputProvenance> {
    fx.session
        .state()
        .output(output_id(&fx.session, name))?
        .work_area_provenance
}

fn work_area_failure(fx: &Fixture) -> Option<String> {
    failure_detail(
        &summary(&fx.session).observation_failures,
        tessera_i18n::ids::UI_DEBUG_OBSERVATION_STAGE_WORK_AREA,
    )
    .map(str::to_owned)
}

/// A session whose work-area reads fail once `switch` is set; output A reserves a panel.
fn reserved_session(switch: &Arc<AtomicBool>) -> Fixture {
    let shared = Arc::new(Shared::default());
    shared
        .work_areas
        .lock()
        .unwrap()
        .insert(SCREEN_A, RESERVED_A);
    let fx = failing_fixture(shared, |faults| {
        faults.failing_work_area_while(Arc::clone(switch))
    });
    assert_eq!(work_area(&fx, "A"), Some(RESERVED_A), "read at load");
    assert_eq!(provenance(&fx, "A"), Some(OutputProvenance::Fresh));
    fx
}

/// The inventory the fake backend answers next, changed by `change`.
fn change_inventory(fx: &Fixture, change: impl FnOnce(&mut Snapshot)) {
    let mut inventory = fx.shared.inventory.lock().unwrap();
    change(inventory.get_or_insert_with(snapshot));
}

#[test]
fn an_unavailable_work_area_cannot_erase_a_reservation() {
    let switch = Arc::new(AtomicBool::new(false));
    let mut fx = reserved_session(&switch);
    let area_b = work_area(&fx, "B");

    switch.store(true, Ordering::SeqCst);
    fx.session.handle(Input::Tick).result.unwrap();

    assert_eq!(work_area(&fx, "A"), Some(RESERVED_A));
    assert_eq!(work_area(&fx, "B"), area_b);
    assert_eq!(provenance(&fx, "A"), Some(OutputProvenance::Stale));
    assert!(
        work_area_failure(&fx).is_some_and(|detail| detail.contains("mock connection lost")),
        "the last-known area is a fallback, never a fresh read"
    );
}

#[test]
fn a_new_output_frame_withholds_the_last_known_area() {
    let switch = Arc::new(AtomicBool::new(false));
    let mut fx = reserved_session(&switch);
    let area_b = work_area(&fx, "B");

    switch.store(true, Ordering::SeqCst);
    change_inventory(&fx, |inventory| {
        inventory.outputs[0].frame = Some(rect(0, 0, 900, 800));
    });
    fx.session.handle(Input::Tick).result.unwrap();

    assert_eq!(work_area(&fx, "A"), None);
    assert_eq!(work_area(&fx, "B"), area_b, "B did not change");
}

#[test]
fn a_new_output_scale_withholds_the_last_known_area() {
    let switch = Arc::new(AtomicBool::new(false));
    let mut fx = reserved_session(&switch);

    switch.store(true, Ordering::SeqCst);
    fx.shared
        .scales
        .lock()
        .unwrap()
        .insert(SCREEN_A, RationalScale::new(2, 1).unwrap());
    fx.session.handle(Input::Tick).result.unwrap();

    assert_eq!(work_area(&fx, "A"), None);
}

#[test]
fn a_new_output_topology_withholds_every_last_known_area() {
    let switch = Arc::new(AtomicBool::new(false));
    let mut fx = reserved_session(&switch);

    switch.store(true, Ordering::SeqCst);
    change_inventory(&fx, |inventory| {
        inventory.outputs.remove(1);
    });
    fx.session.handle(Input::Tick).result.unwrap();

    assert_eq!(work_area(&fx, "A"), None);
    assert!(fx.session.state().tiled_outputs().is_empty());
}

#[test]
fn a_malformed_output_does_not_hide_the_valid_ones() {
    let shared = Arc::new(Shared::default());
    shared
        .work_areas
        .lock()
        .unwrap()
        .insert(SCREEN_A, rect(5000, 0, 100, 100));
    let fx = failing_fixture(shared, |faults| faults);

    assert_eq!(work_area(&fx, "A"), None, "no area outside its output");
    assert_eq!(work_area(&fx, "B"), Some(rect(1000, 0, 1000, 800)));
    assert_eq!(
        fx.session.state().tiled_outputs(),
        [output_id(&fx.session, "B")]
    );
    assert!(work_area_failure(&fx).is_some());
}

#[test]
fn an_unread_scale_reaches_the_core_as_unknown_never_as_1x() {
    let fx = failing_fixture(Arc::new(Shared::default()), |faults| {
        faults.unread_scale(SCREEN_A)
    });
    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");

    assert_eq!(fx.session.state().output(a).unwrap().scale, None);
    assert_eq!(fx.session.state().output_coordinate_space(a), None);
    assert_eq!(
        fx.session.state().output(b).unwrap().scale,
        Some(RationalScale::ONE)
    );
    assert!(fx.session.state().output_coordinate_space(b).is_some());
}

/// The work-area source a backend declaring Tessera-computed reservations
/// reaches the session with, once `faults` is applied.
fn session_work_area_source(
    faults: impl FnOnce(FailingFactory) -> FailingFactory,
) -> WorkAreaSource {
    let shared = Arc::new(Shared::default());
    *shared.work_area_source.lock().unwrap() = WorkAreaSource::TesseraComputedFromReservations;
    failing_fixture(shared, faults)
        .session
        .state()
        .work_area_source
}

#[test]
fn a_declared_work_area_source_reaches_the_session() {
    assert_eq!(
        session_work_area_source(|faults| faults),
        WorkAreaSource::TesseraComputedFromReservations
    );
}

#[test]
fn a_backend_without_output_geometry_leaves_the_reservations_to_the_platform() {
    assert_eq!(
        session_work_area_source(FailingFactory::without_outputs),
        WorkAreaSource::PlatformEnforcedReservation
    );
}
