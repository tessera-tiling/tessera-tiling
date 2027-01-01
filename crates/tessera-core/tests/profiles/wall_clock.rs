// SPDX-License-Identifier: GPL-3.0-or-later
//! Wall-clock boundaries of context profile conditions.

use super::*;

fn weekdays_evening() -> TimeCondition {
    match evening_when().remove(0) {
        Condition::Time(time) => time,
        _ => unreachable!(),
    }
}

#[test]
fn next_change_is_the_next_boundary_in_minutes() {
    let evening = weekdays_evening();
    assert_eq!(evening.next_change_after(at(Weekday::Mon, 17, 59)), Some(1));
    assert_eq!(
        evening.next_change_after(at(Weekday::Mon, 18, 0)),
        Some(330)
    );
    // Friday 23:30 to Monday 18:00 skips the weekend.
    assert_eq!(
        evening.next_change_after(at(Weekday::Fri, 23, 30)),
        Some(30 + 2 * 1440 + 18 * 60)
    );
}

#[test]
fn next_change_crosses_midnight() {
    let night = TimeCondition {
        days: BTreeSet::from([Weekday::Sun]),
        from: minute(22, 0),
        to: minute(2, 0),
    };
    assert_eq!(night.next_change_after(at(Weekday::Sun, 23, 0)), Some(180));
    assert_eq!(
        night.next_change_after(at(Weekday::Mon, 2, 0)),
        Some(6 * 1440 + 20 * 60)
    );
}

#[test]
fn the_earliest_time_boundary_of_all_conditions() {
    let mut when = evening_when();
    when.push(Condition::Time(TimeCondition {
        days: BTreeSet::from([Weekday::Mon]),
        from: minute(17, 0),
        to: minute(17, 45),
    }));
    when.extend(docked_when());
    assert_eq!(next_change_after(&when, at(Weekday::Mon, 17, 30)), Some(15));
    assert_eq!(
        next_change_after(&docked_when(), at(Weekday::Mon, 17, 30)),
        None
    );
}

#[test]
fn a_time_zone_change_moves_the_next_boundary() {
    let evening = weekdays_evening();
    // The same instant read in UTC-3 then in UTC+0.
    let before = evening.next_change_after(at(Weekday::Mon, 15, 0));
    let after = evening.next_change_after(at(Weekday::Mon, 18, 0));
    assert_eq!(before, Some(180));
    assert_eq!(after, Some(330));
}
