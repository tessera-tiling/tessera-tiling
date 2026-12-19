// SPDX-License-Identifier: GPL-3.0-or-later
//! The inventory projection of the window evaluator as a truth table: which platform facts keep
//! a top-level window out of the snapshot. Rows mirror the Win32 style mapping (cloaked ->
//! hidden by shell, tool window -> helper, app window -> requests listing, no-activate -> never
//! focuses, shell -> desktop).

use tessera_core::rules::{Eligibility, IneligibleReason, ManageabilityFacts, TitleKnowledge};

fn is_manageable(facts: ManageabilityFacts) -> bool {
    facts.eligibility() == Eligibility::Manageable
}

fn application() -> ManageabilityFacts {
    ManageabilityFacts {
        visible: true,
        title: TitleKnowledge::Present,
        ..ManageabilityFacts::default()
    }
}

#[test]
fn a_visible_titled_application_window_is_managed() {
    assert!(is_manageable(application()));
}

#[test]
fn a_title_that_did_not_answer_is_undecided_not_untitled() {
    let unknown = ManageabilityFacts {
        title: TitleKnowledge::Unknown,
        ..application()
    };
    assert_eq!(unknown.eligibility(), Eligibility::Undecided);
    assert!(!is_manageable(unknown), "not listed until it answers");
    assert_eq!(application().eligibility(), Eligibility::Manageable);
    assert_eq!(
        ManageabilityFacts {
            title: TitleKnowledge::Absent,
            ..application()
        }
        .eligibility(),
        Eligibility::Ineligible(IneligibleReason::NoTitle)
    );
}

#[test]
fn an_unknown_title_never_rescues_a_window_something_else_rules_out() {
    for traits in [
        ManageabilityFacts {
            visible: false,
            ..application()
        },
        ManageabilityFacts {
            hidden_by_shell: true,
            ..application()
        },
        ManageabilityFacts {
            helper: true,
            ..application()
        },
        ManageabilityFacts {
            never_focuses: true,
            ..application()
        },
        ManageabilityFacts {
            desktop: true,
            ..application()
        },
    ] {
        let unknown = ManageabilityFacts {
            title: TitleKnowledge::Unknown,
            ..traits
        };
        assert!(
            matches!(unknown.eligibility(), Eligibility::Ineligible(_)),
            "{unknown:?}"
        );
    }
}

#[test]
fn each_of_these_alone_keeps_a_window_out() {
    let refused = [
        (
            "invisible",
            ManageabilityFacts {
                visible: false,
                ..application()
            },
        ),
        (
            "cloaked",
            ManageabilityFacts {
                hidden_by_shell: true,
                ..application()
            },
        ),
        (
            "tool window",
            ManageabilityFacts {
                helper: true,
                ..application()
            },
        ),
        (
            "owned",
            ManageabilityFacts {
                owned: true,
                ..application()
            },
        ),
        (
            "no-activate",
            ManageabilityFacts {
                never_focuses: true,
                ..application()
            },
        ),
        (
            "outranks us",
            ManageabilityFacts {
                outranks_caller: true,
                ..application()
            },
        ),
        (
            "shell",
            ManageabilityFacts {
                desktop: true,
                ..application()
            },
        ),
        (
            "untitled",
            ManageabilityFacts {
                title: TitleKnowledge::Absent,
                ..application()
            },
        ),
    ];
    for (why, traits) in refused {
        assert!(!is_manageable(traits), "{why}: {traits:?}");
    }
}

#[test]
fn the_app_window_style_lifts_tool_window_and_owner_but_nothing_else() {
    let asks_for_a_taskbar_button = ManageabilityFacts {
        helper: true,
        owned: true,
        requests_listing: true,
        ..application()
    };
    assert!(is_manageable(asks_for_a_taskbar_button));
    assert!(!is_manageable(ManageabilityFacts {
        hidden_by_shell: true,
        ..asks_for_a_taskbar_button
    }));
}

#[test]
fn only_a_cloaked_window_that_would_otherwise_be_managed_is_on_another_desktop() {
    let cloaked = |traits: ManageabilityFacts| ManageabilityFacts {
        hidden_by_shell: true,
        ..traits
    };
    assert!(cloaked(application()).is_on_other_desktop());
    // Not cloaked: the snapshot already has its desktop.
    assert!(!application().is_on_other_desktop());
    // Cloaked, but not a window Tessera would list anyway.
    for traits in [
        ManageabilityFacts {
            title: TitleKnowledge::Absent,
            ..application()
        },
        ManageabilityFacts {
            helper: true,
            ..application()
        },
        ManageabilityFacts {
            visible: false,
            ..application()
        },
    ] {
        assert!(!cloaked(traits).is_on_other_desktop(), "{traits:?}");
    }
}
