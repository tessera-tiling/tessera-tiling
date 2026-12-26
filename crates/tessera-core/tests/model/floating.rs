// SPDX-License-Identifier: GPL-3.0-or-later
//! Floating exceptions and unmanaged windows.

mod native_floating_exceptions {
    //! Native floating window exceptions and dialog handling contract tests.
    //!
    //! Asserts protocol-neutral floating window semantics:
    //! 1. Dialog windows remain unmanaged by the tiling engine.
    //! 2. Splash and dock windows are unconditionally excluded from tiling geometry.
    //! 3. Floating windows maintain authored geometries across sibling tiling/retiling.
    //! 4. Toggling a window between floating and tiled smoothly integrates into active layout.

    use tessera_core::commands::{Command, apply_command};
    use tessera_core::geometry::Rect;
    use tessera_core::layout::{LayoutId, Placement, WindowId};
    use tessera_core::model::{OutputId, Session, WindowRole, WorkspaceId};
    use tessera_core::observed::{Observed, ParentRelation};
    use tessera_core::rules::{UnmanagedReason, WindowKind, WindowTraits, managed_verdict};

    use crate::model::rects::rect;

    /// The unmanaged reason of a window, from the facts an adapter reads.
    fn unmanaged_reason(
        tileable_type: bool,
        modal: bool,
        fixed_size: bool,
        transient: bool,
    ) -> Option<UnmanagedReason> {
        let kind = if !tileable_type {
            WindowKind::SystemSurface
        } else if transient {
            WindowKind::Dialog
        } else {
            WindowKind::Standard
        };
        managed_verdict(
            kind,
            WindowTraits {
                modal,
                fixed_size,
                off_screen: false,
            },
        )
        .unmanaged_reason()
    }
    use crate::model::windows::window;

    fn assert_contained(area: Rect, placement: &Placement) {
        let frame = placement.frame;
        assert!(
            frame.x() >= area.x(),
            "frame x ({}) must be >= area x ({})",
            frame.x(),
            area.x()
        );
        assert!(
            frame.y() >= area.y(),
            "frame y ({}) must be >= area y ({})",
            frame.y(),
            area.y()
        );
        assert!(
            i64::from(frame.x()) + i64::from(frame.width())
                <= i64::from(area.x()) + i64::from(area.width()),
            "frame right ({}) must be <= area right ({})",
            frame.x() as i64 + frame.width() as i64,
            area.x() as i64 + area.width() as i64
        );
        assert!(
            i64::from(frame.y()) + i64::from(frame.height())
                <= i64::from(area.y()) + i64::from(area.height()),
            "frame bottom ({}) must be <= area bottom ({})",
            frame.y() as i64 + frame.height() as i64,
            area.y() as i64 + area.height() as i64
        );
    }

    fn assert_non_overlapping(placements: &[Placement]) {
        for i in 0..placements.len() {
            for j in (i + 1)..placements.len() {
                let intersection = placements[i].frame.intersection(placements[j].frame);
                assert_eq!(
                    intersection,
                    None,
                    "placements {} and {} overlap at {:?}",
                    placements[i].window.raw(),
                    placements[j].window.raw(),
                    intersection
                );
            }
        }
    }

    // ============================================================================
    // Requirement 1: Dialog windows remain unmanaged by the tiling engine
    // ============================================================================

    #[test]
    fn dialog_windows_remain_unmanaged_by_tiling_engine() {
        assert!(WindowRole::Dialog.is_floating());
        assert!(WindowRole::Normal.is_tileable());
        assert_eq!(
            unmanaged_reason(true, false, false, false),
            None,
            "normal window role is tileable"
        );

        // Evaluator: non-tileable roles (dialog, splash, dock) yield NonTileableType.
        assert_eq!(
            unmanaged_reason(false, false, false, false),
            Some(UnmanagedReason::NonTileableType),
            "dialog role must evaluate to NonTileableType unmanaged reason"
        );

        // Dialog with transient or modal flag also remains unmanaged.
        assert_eq!(
            unmanaged_reason(false, true, false, false),
            Some(UnmanagedReason::NonTileableType),
            "non-tileable type takes precedence over modal flag"
        );
        assert_eq!(
            unmanaged_reason(false, false, false, true),
            Some(UnmanagedReason::NonTileableType),
            "non-tileable type takes precedence over transient flag"
        );

        // Tiling participation flag on Window:
        let mut dialog_floating = window(1);
        dialog_floating.model.set_user_float(true);
        dialog_floating.observed.frame = Some(rect(200, 200, 400, 300));
        assert!(
            !dialog_floating.placement().is_tiled(),
            "floating dialog must not participate in tiling"
        );
        assert!(
            !dialog_floating.is_tiled_on(WorkspaceId::new(0)),
            "floating dialog must not be tiled on active workspace"
        );

        // Modal or transient dialogs also do not participate even if floating flag is false.
        let mut dialog_modal = window(2);
        dialog_modal.observed.modal = Observed::Known(true);
        dialog_modal.observed.frame = Some(rect(200, 200, 400, 300));
        assert!(
            !dialog_modal.placement().is_tiled(),
            "modal dialog must never participate in tiling"
        );

        let mut dialog_transient = window(3);
        dialog_transient.observed.parent = ParentRelation::Parent(WindowId::new(10));
        dialog_transient.observed.frame = Some(rect(200, 200, 400, 300));
        assert!(
            !dialog_transient.placement().is_tiled(),
            "transient dialog must never participate in tiling"
        );

        // Engine placement exclusion:
        let mut state = Session::default();
        let output = OutputId::new(0);
        let work_area = rect(0, 0, 1920, 1080);
        state.set_work_area(output, work_area);

        let normal_win = window(10);
        state.windows.insert(normal_win.id(), normal_win);
        state.windows.insert(dialog_floating.id(), dialog_floating);
        state.windows.insert(dialog_modal.id(), dialog_modal);
        state
            .windows
            .insert(dialog_transient.id(), dialog_transient);

        let tiled_ids = state.tiled_window_ids(output);
        assert_eq!(
            tiled_ids,
            vec![WindowId::new(10)],
            "only normal window must be in tiled window ids"
        );

        let placements = state
            .placements_for_output(output)
            .expect("placements succeed");
        assert_eq!(
            placements.len(),
            1,
            "engine must only place normal window, leaving dialogs unmanaged"
        );
        assert_eq!(placements[0].window, WindowId::new(10));
        assert_eq!(
            placements[0].frame, work_area,
            "single managed window fills the work area"
        );
    }

    // ============================================================================
    // Requirement 2: Splash and dock windows are unconditionally excluded
    // ============================================================================

    #[test]
    fn splash_and_dock_windows_unconditionally_excluded_from_tiling_geometry() {
        assert!(WindowRole::Splash.is_system_surface());
        assert!(WindowRole::Dock.is_system_surface());

        // Evaluator: tileable_type = false unconditionally yields NonTileableType across all states.
        for modal in [false, true] {
            for fixed_size in [false, true] {
                for transient in [false, true] {
                    assert_eq!(
                        unmanaged_reason(false, modal, fixed_size, transient),
                        Some(UnmanagedReason::NonTileableType),
                        "splash/dock with modal={modal}, fixed={fixed_size}, transient={transient} must be NonTileableType"
                    );
                }
            }
        }

        // Engine placement exclusion across layouts:
        let mut state = Session::default();
        let output = OutputId::new(0);
        let work_area = rect(0, 0, 1920, 1080);
        state.set_work_area(output, work_area);

        let dock_frame = rect(0, 0, 1920, 32);
        let splash_frame = rect(760, 440, 400, 200);

        let mut dock_win = window(100);
        dock_win.model.set_user_float(true);
        dock_win.observed.frame = Some(dock_frame);
        let mut splash_win = window(101);
        splash_win.model.set_user_float(true);
        splash_win.observed.frame = Some(splash_frame);
        let app1 = window(1);
        let app2 = window(2);

        state.windows.insert(dock_win.id(), dock_win);
        state.windows.insert(app1.id(), app1);
        state.windows.insert(splash_win.id(), splash_win);
        state.windows.insert(app2.id(), app2);

        let tested_layouts = [
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Maximized,
            LayoutId::Column,
            LayoutId::Grid,
            LayoutId::Bsp,
        ];

        for layout in tested_layouts {
            state.set_output_layout(output, layout);
            let tiled_ids = state.tiled_window_ids(output);
            assert_eq!(
                tiled_ids,
                vec![WindowId::new(1), WindowId::new(2)],
                "layout {layout:?} must only tile app windows"
            );

            let placements = state
                .placements_for_output(output)
                .unwrap_or_else(|e| panic!("layout {layout:?} placements failed: {e:?}"));

            assert_eq!(
                placements.len(),
                2,
                "layout {layout:?} must place exactly 2 windows"
            );
            for p in &placements {
                assert_ne!(
                    p.window,
                    WindowId::new(100),
                    "dock must never receive placement in {layout:?}"
                );
                assert_ne!(
                    p.window,
                    WindowId::new(101),
                    "splash must never receive placement in {layout:?}"
                );
                assert_contained(work_area, p);
            }
            if layout != LayoutId::Maximized {
                assert_non_overlapping(&placements);
            } else {
                for p in &placements {
                    assert_eq!(
                        p.frame, work_area,
                        "maximized layout tiles each window across work area"
                    );
                }
            }

            // Verify authored frames of splash and dock are untouched
            assert_eq!(
                state.window(WindowId::new(100)).unwrap().observed.frame,
                Some(dock_frame),
                "dock authored frame must remain untouched in {layout:?}"
            );
            assert_eq!(
                state.window(WindowId::new(101)).unwrap().observed.frame,
                Some(splash_frame),
                "splash authored frame must remain untouched in {layout:?}"
            );
        }
    }

    // ============================================================================
    // Requirement 3: Floating windows maintain authored geometries during retiling
    // ============================================================================

    #[test]
    fn floating_windows_maintain_authored_geometries_across_sibling_retiling() {
        let mut state = Session::default();
        let output = OutputId::new(0);
        let work_area = rect(0, 0, 1920, 1080);
        state.set_work_area(output, work_area);

        let float_frame1 = rect(150, 120, 600, 450);
        let float_frame2 = rect(800, 250, 500, 350);

        let mut float_win1 = window(50);
        float_win1.model.set_user_float(true);
        float_win1.observed.frame = Some(float_frame1);
        let mut float_win2 = window(51);
        float_win2.model.set_user_float(true);
        float_win2.observed.frame = Some(float_frame2);

        state.windows.insert(float_win1.id(), float_win1);
        state.windows.insert(float_win2.id(), float_win2);

        // Initial check: with only floating windows, 0 tiled placements
        let placements = state
            .placements_for_output(output)
            .expect("placements succeed");
        assert!(placements.is_empty());
        assert_eq!(
            state.window(WindowId::new(50)).unwrap().observed.frame,
            Some(float_frame1)
        );
        assert_eq!(
            state.window(WindowId::new(51)).unwrap().observed.frame,
            Some(float_frame2)
        );

        // Step A: Add 1st tiled window -> tiles to full work area
        let tiled1 = window(1);
        state.windows.insert(tiled1.id(), tiled1);

        let placements1 = state
            .placements_for_output(output)
            .expect("placements succeed");
        assert_eq!(placements1.len(), 1);
        assert_eq!(placements1[0].window, WindowId::new(1));
        assert_eq!(placements1[0].frame, work_area);

        // Floating windows retain exact authored frames
        assert_eq!(
            state.window(WindowId::new(50)).unwrap().observed.frame,
            Some(float_frame1)
        );
        assert_eq!(
            state.window(WindowId::new(51)).unwrap().observed.frame,
            Some(float_frame2)
        );

        // Step B: Add 2nd tiled window -> retiles to split screen
        let tiled2 = window(2);
        state.windows.insert(tiled2.id(), tiled2);

        let placements2 = state
            .placements_for_output(output)
            .expect("placements succeed");
        assert_eq!(placements2.len(), 2);
        assert_non_overlapping(&placements2);
        for p in &placements2 {
            assert_contained(work_area, p);
        }

        // Floating windows retain exact authored frames
        assert_eq!(
            state.window(WindowId::new(50)).unwrap().observed.frame,
            Some(float_frame1)
        );
        assert_eq!(
            state.window(WindowId::new(51)).unwrap().observed.frame,
            Some(float_frame2)
        );

        // Step C: Add 3rd tiled window -> retiles to master/stack
        let tiled3 = window(3);
        state.windows.insert(tiled3.id(), tiled3);

        let placements3 = state
            .placements_for_output(output)
            .expect("placements succeed");
        assert_eq!(placements3.len(), 3);
        assert_non_overlapping(&placements3);
        for p in &placements3 {
            assert_contained(work_area, p);
        }

        // Floating windows retain exact authored frames
        assert_eq!(
            state.window(WindowId::new(50)).unwrap().observed.frame,
            Some(float_frame1)
        );
        assert_eq!(
            state.window(WindowId::new(51)).unwrap().observed.frame,
            Some(float_frame2)
        );

        // Step D: Cycle layouts and modify options
        for layout in [
            LayoutId::Wide,
            LayoutId::Column,
            LayoutId::Maximized,
            LayoutId::Grid,
            LayoutId::Bsp,
            LayoutId::Tall,
        ] {
            state.set_output_layout(output, layout);
            let placements_layout = state
                .placements_for_output(output)
                .expect("placements succeed");
            assert_eq!(placements_layout.len(), 3);
            if layout != LayoutId::Maximized {
                assert_non_overlapping(&placements_layout);
            } else {
                for p in &placements_layout {
                    assert_eq!(
                        p.frame, work_area,
                        "maximized layout tiles each window across work area"
                    );
                }
            }

            assert_eq!(
                state.window(WindowId::new(50)).unwrap().observed.frame,
                Some(float_frame1)
            );
            assert_eq!(
                state.window(WindowId::new(51)).unwrap().observed.frame,
                Some(float_frame2)
            );
        }

        // Step E: Remove a sibling window (simulate unmap)
        state.windows.remove(&WindowId::new(2));
        let placements_after_remove = state
            .placements_for_output(output)
            .expect("placements succeed");
        assert_eq!(placements_after_remove.len(), 2);
        assert_non_overlapping(&placements_after_remove);

        assert_eq!(
            state.window(WindowId::new(50)).unwrap().observed.frame,
            Some(float_frame1)
        );
        assert_eq!(
            state.window(WindowId::new(51)).unwrap().observed.frame,
            Some(float_frame2)
        );
    }

    // ============================================================================
    // Requirement 4: Toggling a window between floating and tiled integrates smoothly
    // ============================================================================

    #[test]
    fn toggling_window_floating_to_tiled_integrates_into_active_layout() {
        let mut state = Session::default();
        let output = OutputId::new(0);
        let work_area = rect(0, 0, 1920, 1080);
        state.set_work_area(output, work_area);

        let win1 = window(1);
        let win2 = window(2);
        let authored_float_frame = rect(400, 300, 600, 400);
        let mut win3 = window(3);
        win3.model.set_user_float(true);
        win3.observed.frame = Some(authored_float_frame);

        state.windows.insert(win1.id(), win1);
        state.windows.insert(win2.id(), win2);
        state.windows.insert(win3.id(), win3);

        // Initial: win1 and win2 are tiled, win3 is floating
        let initial_placements = state
            .placements_for_output(output)
            .expect("initial placements");
        assert_eq!(
            initial_placements.len(),
            2,
            "initially only win1 and win2 are tiled"
        );
        let initial_ids: Vec<WindowId> = initial_placements.iter().map(|p| p.window).collect();
        assert_eq!(initial_ids, vec![WindowId::new(1), WindowId::new(2)]);
        assert_eq!(
            state.window(WindowId::new(3)).unwrap().observed.frame,
            Some(authored_float_frame)
        );

        // Activate win3 and toggle float
        state
            .record_focus(Some(WindowId::new(3)))
            .expect("focus a known window");
        let effects = apply_command(&mut state, Command::ToggleFloat)
            .expect("ToggleFloat on floating window succeeds")
            .effects;

        // Command returned effects retiling the output
        assert!(
            !effects.is_empty(),
            "ToggleFloat must emit frame change effects"
        );

        // State assertion: win3 is now tiled
        assert!(
            !state.window(WindowId::new(3)).unwrap().is_floating(),
            "win3 floating flag must be false after toggle"
        );
        assert!(
            state
                .window(WindowId::new(3))
                .unwrap()
                .placement()
                .is_tiled(),
            "win3 must participate in tiling after toggle"
        );

        // Smooth integration into active layout
        let tiled_placements = state
            .placements_for_output(output)
            .expect("placements after toggle to tiled");
        assert_eq!(
            tiled_placements.len(),
            3,
            "all 3 windows must now have placements"
        );
        let tiled_ids: Vec<WindowId> = tiled_placements.iter().map(|p| p.window).collect();
        assert_eq!(
            tiled_ids,
            vec![WindowId::new(1), WindowId::new(2), WindowId::new(3)],
            "win3 is integrated in tiling order"
        );

        // Geometric validity: non-overlapping and contained in work area
        assert_non_overlapping(&tiled_placements);
        for p in &tiled_placements {
            assert_contained(work_area, p);
        }

        // Check that existing windows reflowed (win1/win2 geometry changed to accommodate win3)
        let win2_initial = initial_placements
            .iter()
            .find(|p| p.window == WindowId::new(2))
            .unwrap();
        let win2_new = tiled_placements
            .iter()
            .find(|p| p.window == WindowId::new(2))
            .unwrap();
        assert_ne!(
            win2_initial.frame, win2_new.frame,
            "win2 must reflow to make room for newly tiled win3"
        );

        // Toggle back to floating
        let effects_back = apply_command(&mut state, Command::ToggleFloat)
            .expect("ToggleFloat back to floating succeeds")
            .effects;
        assert!(
            !effects_back.is_empty(),
            "ToggleFloat back must emit effects"
        );

        assert!(
            state.window(WindowId::new(3)).unwrap().is_floating(),
            "win3 floating flag must be true again"
        );

        let reverted_placements = state
            .placements_for_output(output)
            .expect("placements after toggle back to floating");
        assert_eq!(
            reverted_placements.len(),
            2,
            "only win1 and win2 must be tiled after toggling win3 back to floating"
        );
        assert_non_overlapping(&reverted_placements);
        for p in &reverted_placements {
            assert_contained(work_area, p);
        }

        // Space is reclaimed by win1 and win2, matching initial layout
        assert_eq!(
            reverted_placements, initial_placements,
            "reverted placements must be identical to initial tiled layout"
        );
    }
}

mod float_reason_precedence {
    //! The verdict `should_float` and `should_float_identity` give when several float reasons
    //! apply to one window. This is the only place the precedence is asserted: a rule change
    //! updates this table and nothing else.

    use tessera_core::geometry::Rect;
    use tessera_core::layout::WindowId;
    use tessera_core::model::{ApplicationIdentity, WindowRole};
    use tessera_core::observed::{Observed, ParentRelation, Window, WindowMembership};
    use tessera_core::rules::{FloatReason, WindowRule, WindowRuleSet, should_float};

    use crate::model::windows::window;

    struct FloatCase {
        name: &'static str,
        window: Window,
        rules: WindowRuleSet,
        expected: FloatReason,
    }

    fn with_win(base: &Window, f: impl FnOnce(&mut Window)) -> Window {
        let mut w = base.clone();
        f(&mut w);
        w
    }

    fn rules_with(patterns: &[&str], blacklist: bool) -> WindowRuleSet {
        WindowRuleSet {
            floating_rules: patterns
                .iter()
                .map(|pattern| WindowRule::new(*pattern))
                .collect(),
            floating_is_blacklist: blacklist,
            ..WindowRuleSet::default()
        }
    }

    fn classed(class: &str) -> Window {
        let mut w = window(1);
        w.observed.identity.class = class.into();
        w
    }

    fn float_cases() -> Vec<FloatCase> {
        let base = window(1);
        vec![
            FloatCase {
                name: "blacklist match",
                window: classed("XTerm"),
                rules: rules_with(&["xterm"], true),
                expected: FloatReason::ConfiguredFloating,
            },
            FloatCase {
                name: "blacklist wildcard match",
                window: classed("XTerm"),
                rules: rules_with(&["XTe*"], true),
                expected: FloatReason::ConfiguredFloating,
            },
            FloatCase {
                name: "whitelist wildcard match is explicitly allowed to tile",
                window: classed("XTerm"),
                rules: rules_with(&["XTe*"], false),
                expected: FloatReason::NotConfiguredFloating,
            },
            FloatCase {
                name: "whitelist unmatched floats everything else",
                window: classed("TesseraTest"),
                rules: rules_with(&["XTerm"], false),
                expected: FloatReason::ConfiguredFloating,
            },
            FloatCase {
                name: "whitelist match is excluded from floating",
                window: classed("XTerm"),
                rules: rules_with(&["XTerm"], false),
                expected: FloatReason::NotConfiguredFloating,
            },
            FloatCase {
                name: "blacklist non-match",
                window: classed("TesseraTest"),
                rules: rules_with(&["XTerm"], true),
                expected: FloatReason::NotFloating,
            },
            FloatCase {
                name: "configured floating beats transient",
                window: with_win(&classed("XTerm"), |w| {
                    w.observed.parent = ParentRelation::Parent(WindowId::new(99));
                }),
                rules: rules_with(&["XTerm"], true),
                expected: FloatReason::ConfiguredFloating,
            },
            FloatCase {
                name: "transient",
                window: with_win(&base, |w| {
                    w.observed.parent = ParentRelation::Parent(WindowId::new(99));
                }),
                rules: WindowRuleSet::default(),
                expected: FloatReason::Transient,
            },
            FloatCase {
                name: "transient beats small window",
                window: with_win(&base, |w| {
                    w.observed.parent = ParentRelation::Parent(WindowId::new(99));
                    w.observed.client = Rect::new(0, 0, 100, 100);
                }),
                rules: WindowRuleSet::default(),
                expected: FloatReason::Transient,
            },
            FloatCase {
                name: "modal",
                window: with_win(&base, |w| w.observed.modal = Observed::Known(true)),
                rules: WindowRuleSet::default(),
                expected: FloatReason::Modal,
            },
            FloatCase {
                name: "modal beats small window",
                window: with_win(&base, |w| {
                    w.observed.modal = Observed::Known(true);
                    w.observed.client = Rect::new(0, 0, 100, 100);
                }),
                rules: WindowRuleSet::default(),
                expected: FloatReason::Modal,
            },
            FloatCase {
                name: "modal beats fixed size",
                window: with_win(&base, |w| {
                    w.observed.modal = Observed::Known(true);
                    w.observed.fixed_size = Observed::Known(true);
                }),
                rules: WindowRuleSet::default(),
                expected: FloatReason::Modal,
            },
            FloatCase {
                name: "fixed size",
                window: with_win(&base, |w| w.observed.fixed_size = Observed::Known(true)),
                rules: WindowRuleSet::default(),
                expected: FloatReason::FixedSize,
            },
            FloatCase {
                name: "small window below the threshold",
                window: with_win(&base, |w| w.observed.client = Rect::new(0, 0, 499, 499)),
                rules: WindowRuleSet::default(),
                expected: FloatReason::SmallWindow,
            },
            FloatCase {
                name: "small window at the threshold",
                window: with_win(&base, |w| w.observed.client = Rect::new(0, 0, 500, 500)),
                rules: WindowRuleSet::default(),
                expected: FloatReason::NotFloating,
            },
            FloatCase {
                name: "small window rules disabled",
                window: with_win(&base, |w| w.observed.client = Rect::new(0, 0, 100, 100)),
                rules: WindowRuleSet {
                    float_small_windows: false,
                    ..WindowRuleSet::default()
                },
                expected: FloatReason::NotFloating,
            },
            FloatCase {
                name: "small window beats minimized",
                window: with_win(&base, |w| {
                    w.observed.minimized = Observed::Known(true);
                    w.observed.client = Rect::new(0, 0, 100, 100);
                }),
                rules: WindowRuleSet::default(),
                expected: FloatReason::SmallWindow,
            },
            FloatCase {
                name: "minimized",
                window: with_win(&base, |w| w.observed.minimized = Observed::Known(true)),
                rules: WindowRuleSet::default(),
                expected: FloatReason::Minimized,
            },
            FloatCase {
                name: "sticky tiles",
                window: with_win(&base, |w| w.observed.membership = WindowMembership::All),
                rules: WindowRuleSet::default(),
                expected: FloatReason::NotFloating,
            },
            FloatCase {
                name: "fullscreen",
                window: with_win(&base, |w| w.observed.fullscreen = Observed::Known(true)),
                rules: WindowRuleSet::default(),
                expected: FloatReason::Fullscreen,
            },
            FloatCase {
                name: "plain window",
                window: base,
                rules: WindowRuleSet::default(),
                expected: FloatReason::NotFloating,
            },
        ]
    }

    #[test]
    fn float_rules_follow_the_documented_precedence() {
        for case in float_cases() {
            assert_eq!(
                should_float(&case.window, &case.rules),
                case.expected,
                "case: {}",
                case.name
            );
        }
    }

    #[test]
    fn window_roles_override_the_application_listing() {
        let rules = WindowRuleSet::default();
        let unlisted_app = ApplicationIdentity::new().with_app_id("org.gnome.Nautilus");

        assert_eq!(
            rules.should_float_identity(&unlisted_app, WindowRole::Modal, None),
            FloatReason::Modal
        );
        assert_eq!(
            rules.should_float_identity(&unlisted_app, WindowRole::Dialog, None),
            FloatReason::Transient
        );
        assert_eq!(
            rules.should_float_identity(&unlisted_app, WindowRole::Dock, None),
            FloatReason::ConfiguredFloating
        );
    }
}

/// The user comes first, then a rule, then lack of space, and an observation that rebuilds the
/// window keeps the choice of the user and the float for lack of space, not the old verdict of
/// the rules.
#[test]
fn a_window_tells_why_it_floats_and_keeps_it_through_a_rebuild() {
    use tessera_core::layout::WindowId;
    use tessera_core::model::{OutputId, WorkspaceId};
    use tessera_core::observed::{FloatCause, OverflowFloat, Window};
    use tessera_core::rules::FloatReason;

    let new = || Window::new(WindowId::new(1), OutputId::new(1), WorkspaceId::new(0));
    let overflow = OverflowFloat::default();

    let mut window = new();
    assert_eq!(window.float_cause(), None);
    assert!(window.model.set_overflow_float(Some(overflow)));
    assert_eq!(window.float_cause(), Some(FloatCause::Overflow(overflow)));
    window.model.set_rule_float(FloatReason::Modal);
    let by_rule = Some(FloatCause::Rule(FloatReason::Modal));
    assert_eq!(window.float_cause(), by_rule);

    let mut rebuilt = new();
    rebuilt.model.carry_over(&window.model);
    assert_eq!(rebuilt.float_cause(), Some(FloatCause::Overflow(overflow)));

    for (choice, cause) in [(true, Some(FloatCause::User)), (false, None)] {
        let mut window = window.clone();
        window.model.set_user_float(choice);
        assert!(!window.model.set_overflow_float(Some(overflow)));
        assert_eq!(window.float_cause(), cause);
        let mut rebuilt = new();
        rebuilt.model.carry_over(&window.model);
        assert_eq!(rebuilt.float_cause(), cause);
    }
}
