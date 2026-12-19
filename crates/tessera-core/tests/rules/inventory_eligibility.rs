// SPDX-License-Identifier: GPL-3.0-or-later
//! Which top-level windows are manageable. The verdicts are the ones `tessera-core::rules` held
//! before the policy moved into the contract; the reasons are what a diagnostic shows.

use tessera_core::rules::{Eligibility, IneligibleReason, ManageabilityFacts, TitleKnowledge};

fn application() -> ManageabilityFacts {
    ManageabilityFacts {
        visible: true,
        title: TitleKnowledge::Present,
        ..ManageabilityFacts::default()
    }
}

fn ineligible(reason: IneligibleReason) -> Eligibility {
    Eligibility::Ineligible(reason)
}

#[test]
fn a_shell_lists_a_window_by_what_it_says_of_it() {
    use Eligibility::{Manageable, Undecided};
    use IneligibleReason::{
        Desktop, Helper, HiddenByShell, NeverFocuses, NoTitle, NotVisible, Owned,
    };

    let table = [
        ("a visible titled window", application(), Manageable),
        (
            "the default facts",
            ManageabilityFacts::default(),
            ineligible(NotVisible),
        ),
        (
            "an invisible window",
            ManageabilityFacts {
                visible: false,
                ..application()
            },
            ineligible(NotVisible),
        ),
        (
            "a window hidden by the shell",
            ManageabilityFacts {
                hidden_by_shell: true,
                ..application()
            },
            ineligible(HiddenByShell),
        ),
        (
            "a helper window",
            ManageabilityFacts {
                helper: true,
                ..application()
            },
            ineligible(Helper),
        ),
        (
            "a helper window that asks for a listing",
            ManageabilityFacts {
                helper: true,
                requests_listing: true,
                ..application()
            },
            Manageable,
        ),
        (
            "an owned window",
            ManageabilityFacts {
                owned: true,
                ..application()
            },
            ineligible(Owned),
        ),
        (
            "an owned window that asks for a listing",
            ManageabilityFacts {
                owned: true,
                requests_listing: true,
                ..application()
            },
            Manageable,
        ),
        (
            "a window that never takes focus",
            ManageabilityFacts {
                never_focuses: true,
                requests_listing: true,
                ..application()
            },
            ineligible(NeverFocuses),
        ),
        (
            "the desktop",
            ManageabilityFacts {
                desktop: true,
                requests_listing: true,
                ..application()
            },
            ineligible(Desktop),
        ),
        (
            "an untitled window",
            ManageabilityFacts {
                title: TitleKnowledge::Absent,
                ..application()
            },
            ineligible(NoTitle),
        ),
        (
            "a window whose title is not known yet",
            ManageabilityFacts {
                title: TitleKnowledge::Unknown,
                ..application()
            },
            Undecided,
        ),
        (
            "an unanswered title of a window already ruled out",
            ManageabilityFacts {
                title: TitleKnowledge::Unknown,
                helper: true,
                ..application()
            },
            ineligible(Helper),
        ),
    ];
    for (name, facts, expected) in table {
        assert_eq!(facts.eligibility(), expected, "{name}");
    }
}

#[test]
fn unknown_title_does_not_rescue_a_hard_rejected_window() {
    let unknown = ManageabilityFacts {
        title: TitleKnowledge::Unknown,
        ..application()
    };
    assert_eq!(unknown.eligibility(), Eligibility::Undecided);
    for rejected in [
        ManageabilityFacts {
            visible: false,
            ..unknown
        },
        ManageabilityFacts {
            hidden_by_shell: true,
            ..unknown
        },
        ManageabilityFacts {
            never_focuses: true,
            ..unknown
        },
        ManageabilityFacts {
            desktop: true,
            ..unknown
        },
    ] {
        assert!(rejected.eligibility().reason().is_some(), "{rejected:?}");
    }
}

#[test]
fn a_window_that_outranks_the_caller_is_rejected_even_when_its_title_is_unknown() {
    let facts = ManageabilityFacts {
        title: TitleKnowledge::Unknown,
        outranks_caller: true,
        ..application()
    };
    assert_eq!(
        facts.eligibility(),
        ineligible(IneligibleReason::OutranksCaller)
    );
}

#[test]
fn cloaked_manageable_window_is_on_another_desktop() {
    let cloaked = ManageabilityFacts {
        hidden_by_shell: true,
        ..application()
    };
    assert!(cloaked.is_on_other_desktop());
    assert!(!application().is_on_other_desktop());
    assert!(
        !ManageabilityFacts {
            outranks_caller: true,
            ..cloaked
        }
        .is_on_other_desktop(),
        "an outranking window is not ours to place"
    );
    for unmanageable in [
        ManageabilityFacts {
            helper: true,
            ..cloaked
        },
        ManageabilityFacts {
            desktop: true,
            ..cloaked
        },
        ManageabilityFacts {
            visible: false,
            ..cloaked
        },
    ] {
        assert!(!unmanageable.is_on_other_desktop(), "{unmanageable:?}");
    }
}

#[test]
fn a_window_type_the_tiler_leaves_alone_is_ineligible_for_every_platform() {
    use tessera_core::rules::WindowType::{
        Dock, Menu, Normal, Notification, Splash, Tooltip, Unknown,
    };

    for window_type in [Dock, Splash, Notification, Menu, Tooltip] {
        let facts = ManageabilityFacts {
            window_type: Some(window_type),
            ..application()
        };
        assert_eq!(
            facts.eligibility(),
            ineligible(IneligibleReason::NonTileableType),
            "{window_type:?}"
        );
    }
    for window_type in [Normal, Unknown] {
        let facts = ManageabilityFacts {
            window_type: Some(window_type),
            ..application()
        };
        assert_eq!(
            facts.eligibility(),
            Eligibility::Manageable,
            "{window_type:?}"
        );
    }
}

#[test]
fn a_transient_window_is_ineligible_even_when_it_asks_for_a_listing() {
    let facts = ManageabilityFacts {
        transient: true,
        requests_listing: true,
        ..application()
    };
    assert_eq!(facts.eligibility(), ineligible(IneligibleReason::Transient));
}

#[test]
fn every_reason_has_a_distinct_stable_name() {
    use IneligibleReason::*;
    let all = [
        OutranksCaller,
        Desktop,
        NotVisible,
        HiddenByShell,
        NeverFocuses,
        Helper,
        Owned,
        NonTileableType,
        Transient,
        NoTitle,
    ];
    let mut names: Vec<_> = all.iter().map(|reason| reason.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), all.len());
}
