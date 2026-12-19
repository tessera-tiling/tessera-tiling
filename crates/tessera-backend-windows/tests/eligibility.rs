// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend_windows::WindowTraits;
use tessera_core::rules::{Eligibility, IneligibleReason, TitleKnowledge};
#[cfg(test)]
mod tests {
    use super::{Eligibility, IneligibleReason, TitleKnowledge, WindowTraits};

    fn manageable(traits: WindowTraits) -> bool {
        traits.facts().eligibility() == Eligibility::Manageable
    }

    fn application() -> WindowTraits {
        WindowTraits {
            visible: true,
            title: TitleKnowledge::Present,
            ..WindowTraits::default()
        }
    }

    #[test]
    fn a_visible_titled_application_window_is_managed() {
        assert!(manageable(application()));
    }

    #[test]
    fn a_title_that_did_not_answer_is_undecided_not_untitled() {
        let unknown = WindowTraits {
            title: TitleKnowledge::Unknown,
            ..application()
        };
        assert_eq!(unknown.facts().eligibility(), Eligibility::Undecided);
        assert!(!manageable(unknown), "not listed until it answers");
        assert_eq!(application().facts().eligibility(), Eligibility::Manageable);
        assert_eq!(
            WindowTraits {
                title: TitleKnowledge::Absent,
                ..application()
            }
            .facts()
            .eligibility(),
            Eligibility::Ineligible(IneligibleReason::NoTitle)
        );
    }

    #[test]
    fn an_unknown_title_never_rescues_a_window_something_else_rules_out() {
        for traits in [
            WindowTraits {
                visible: false,
                ..application()
            },
            WindowTraits {
                cloaked: true,
                ..application()
            },
            WindowTraits {
                tool_window: true,
                ..application()
            },
            WindowTraits {
                no_activate: true,
                ..application()
            },
            WindowTraits {
                shell: true,
                ..application()
            },
        ] {
            let unknown = WindowTraits {
                title: TitleKnowledge::Unknown,
                ..traits
            };
            assert!(
                matches!(unknown.facts().eligibility(), Eligibility::Ineligible(_)),
                "{unknown:?}"
            );
        }
    }

    #[test]
    fn each_of_these_alone_keeps_a_window_out() {
        let refused = [
            (
                "invisible",
                WindowTraits {
                    visible: false,
                    ..application()
                },
            ),
            (
                "cloaked",
                WindowTraits {
                    cloaked: true,
                    ..application()
                },
            ),
            (
                "tool window",
                WindowTraits {
                    tool_window: true,
                    ..application()
                },
            ),
            (
                "owned",
                WindowTraits {
                    owned: true,
                    ..application()
                },
            ),
            (
                "no-activate",
                WindowTraits {
                    no_activate: true,
                    ..application()
                },
            ),
            (
                "outranks us",
                WindowTraits {
                    outranks_us: true,
                    ..application()
                },
            ),
            (
                "shell",
                WindowTraits {
                    shell: true,
                    ..application()
                },
            ),
            (
                "untitled",
                WindowTraits {
                    title: TitleKnowledge::Absent,
                    ..application()
                },
            ),
        ];
        for (why, traits) in refused {
            assert!(!manageable(traits), "{why}: {traits:?}");
        }
    }

    #[test]
    fn the_app_window_style_lifts_tool_window_and_owner_but_nothing_else() {
        let asks_for_a_taskbar_button = WindowTraits {
            tool_window: true,
            owned: true,
            app_window: true,
            ..application()
        };
        assert!(manageable(asks_for_a_taskbar_button));
        assert!(!manageable(WindowTraits {
            cloaked: true,
            ..asks_for_a_taskbar_button
        }));
    }

    #[test]
    fn an_owned_popup_is_a_dialog_even_when_it_asks_for_a_taskbar_button() {
        let owned_popup = WindowTraits {
            owned: true,
            popup: true,
            app_window: true,
            ..application()
        };
        assert_eq!(
            owned_popup.facts().eligibility(),
            Eligibility::Ineligible(IneligibleReason::NonTileableType)
        );
        assert!(manageable(WindowTraits {
            popup: true,
            ..application()
        }));
    }

    #[test]
    fn only_a_cloaked_window_that_would_otherwise_be_managed_is_on_another_desktop() {
        let cloaked = |traits: WindowTraits| WindowTraits {
            cloaked: true,
            ..traits
        };
        assert!(cloaked(application()).facts().is_on_other_desktop());
        // Not cloaked: the snapshot already has its desktop.
        assert!(!application().facts().is_on_other_desktop());
        // Cloaked, but not a window Tessera would list anyway.
        for traits in [
            WindowTraits {
                title: TitleKnowledge::Absent,
                ..application()
            },
            WindowTraits {
                tool_window: true,
                ..application()
            },
            WindowTraits {
                visible: false,
                ..application()
            },
        ] {
            assert!(!cloaked(traits).facts().is_on_other_desktop(), "{traits:?}");
        }
    }
}
