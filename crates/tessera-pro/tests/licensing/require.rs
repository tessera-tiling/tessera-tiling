// SPDX-License-Identifier: Elastic-2.0
//! The licence refuses a feature its access does not allow, with exit status 4 when Pro would unlock it.

use rstest::rstest;
use tessera_app_test_support::assert_eq;
use tessera_i18n::ids;
use tessera_pro::access::{FeatureAccess, FreeReason, ProFeature, ProStatus};
use tessera_pro::require;

#[test]
fn a_locked_feature_is_refused_with_exit_status_four() {
    let access = FeatureAccess::offered(ProStatus::Free(FreeReason::Absent));
    let error = require(&access, ProFeature::CustomLayouts).expect_err("locked");
    assert_eq!(error.message_id(), ids::ERROR_PRO_REQUIRED);
    assert_eq!(error.exit_code(), 4);
}

#[rstest]
#[case::mcp_on_windows(
    FeatureAccess::offered_without_mcp(ProStatus::Licensed { holder: None }),
    ProFeature::Mcp
)]
#[case::unknown_platform(FeatureAccess::unknown_platform(), ProFeature::CustomLayouts)]
fn an_unsupported_feature_gives_the_platform_error(
    #[case] access: FeatureAccess,
    #[case] feature: ProFeature,
) {
    let error = require(&access, feature).expect_err("unsupported");
    assert_eq!(error.message_id(), ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE);
    assert_eq!(error.exit_code(), 1);
}

#[rstest]
#[case::licensed(FeatureAccess::offered(ProStatus::Licensed { holder: None }))]
#[case::licensed_on_windows(FeatureAccess::offered_without_mcp(ProStatus::Licensed {
    holder: None
}))]
fn an_available_feature_passes(#[case] access: FeatureAccess) {
    assert_eq!(require(&access, ProFeature::CustomLayouts), Ok(()));
}
