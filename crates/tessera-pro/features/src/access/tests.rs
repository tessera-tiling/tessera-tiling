// SPDX-License-Identifier: Elastic-2.0
use super::*;

const FEATURES: [ProFeature; 6] = ProFeature::ALL;

fn free_reasons() -> [ProStatus; 4] {
    [
        ProStatus::Free(FreeReason::Absent),
        ProStatus::Free(FreeReason::Unreadable),
        ProStatus::Free(FreeReason::Refused(
            "error-license-bad-signature".to_owned(),
        )),
        ProStatus::Free(FreeReason::NotRead),
    ]
}

#[test]
fn a_licence_makes_every_feature_available_where_pro_is_offered() {
    for holder in [None, Some("Ada".to_owned())] {
        let access = FeatureAccess::offered(ProStatus::Licensed { holder });
        for feature in FEATURES {
            assert_eq!(access.access(feature), Access::Available, "{feature:?}");
        }
    }
}

#[test]
fn every_free_status_locks_every_feature_where_pro_is_offered() {
    for status in free_reasons() {
        let access = FeatureAccess::offered(status.clone());
        for feature in FEATURES {
            assert_eq!(
                access.access(feature),
                Access::Locked,
                "{status:?} {feature:?}"
            );
        }
    }
}

#[test]
fn without_an_mcp_listener_only_mcp_is_unsupported() {
    let table = [
        (ProStatus::Licensed { holder: None }, Access::Available),
        (ProStatus::Free(FreeReason::Absent), Access::Locked),
    ];
    for (status, expected) in table {
        let access = FeatureAccess::offered_without_mcp(status.clone());
        assert_eq!(access.offer(), ProOffer::Offered);
        assert_eq!(access.status(), &status);
        for feature in FEATURES {
            let want = if feature == ProFeature::Mcp {
                Access::Unsupported
            } else {
                expected
            };
            assert_eq!(access.access(feature), want, "{status:?} {feature:?}");
        }
    }
}

#[test]
fn an_unknown_platform_makes_every_feature_unsupported() {
    let access = FeatureAccess::unknown_platform();
    assert_eq!(access.offer(), ProOffer::UnknownPlatform);
    assert_eq!(access.status(), &ProStatus::Free(FreeReason::NotRead));
    for feature in FEATURES {
        assert_eq!(access.access(feature), Access::Unsupported, "{feature:?}");
    }
}

#[test]
fn offered_keeps_the_status_it_was_given() {
    let status = ProStatus::Licensed {
        holder: Some("Ada".to_owned()),
    };
    let access = FeatureAccess::offered(status.clone());
    assert_eq!(access.offer(), ProOffer::Offered);
    assert_eq!(access.status(), &status);
}

#[test]
fn utc_minute_names_the_civil_date() {
    assert_eq!(utc_minute(0), "1970-01-01 00:00 UTC");
    assert_eq!(utc_minute(951_782_400), "2000-02-29 00:00 UTC");
    assert_eq!(utc_minute(1_799_000_000), "2027-01-03 18:13 UTC");
    assert_eq!(utc_minute(u64::MAX), "9999-12-30 22:00 UTC");
}

#[test]
fn every_feature_round_trips_through_its_core_name() {
    for feature in FEATURES {
        assert_eq!(ProFeature::of(feature.feature()), Some(feature));
    }
    assert_eq!(ProFeature::of(Feature("presets")), None);
}

#[test]
fn the_state_reads_back_as_the_access_it_holds() {
    let access = FeatureAccess::offered_without_mcp(ProStatus::Licensed { holder: None })
        .with_valid_until(7);
    assert_eq!(FeatureAccess::read(&access.state()), access);
    assert_eq!(
        FeatureAccess::read(&serde_json::Value::Null),
        FeatureAccess::unknown_platform()
    );
}
