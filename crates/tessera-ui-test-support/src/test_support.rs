// SPDX-License-Identifier: GPL-3.0-or-later
//! Fakes the provider crates' tests share (feature `test-support`).

pub mod catalog;
pub mod extension;
pub mod keeping_session;
pub mod mac_preferences;
pub mod platform_session;
pub mod rules_session;
pub mod session;

/// Test-only environment guards shared by UI provider crates.
#[allow(clippy::disallowed_methods)]
pub mod test_env {
    pub use tessera_backend_test_support::live_session::*;

    const GTK_ROUTES: &str = include_str!("test_support/gtk_live_routes.tsv");

    fn gtk_route(binary: &str, case: &str) -> Option<(&'static str, &'static str)> {
        GTK_ROUTES
            .lines()
            .filter(|line| !line.starts_with('#'))
            .find_map(|line| {
                let mut fields = line.split('\t');
                let (id, name, route, profile) = (
                    fields.next()?,
                    fields.next()?,
                    fields.next()?,
                    fields.next()?,
                );
                (id == binary && name == case && fields.next().is_none())
                    .then_some((route, profile))
            })
    }

    fn gtk_route_accepts(binary: &str, case: &str, actual: &str) -> bool {
        gtk_route(binary, case)
            .is_some_and(|(_, profile)| actual.split(':').next() == Some(profile))
    }

    /// Enforces the registered route for one Nextest GTK live case.
    pub fn require_gtk_live_route() {
        let binary = std::env::var("NEXTEST_BINARY_ID").unwrap_or_default();
        let case = std::env::var("NEXTEST_TEST_NAME").unwrap_or_default();
        let Some((route, profile)) = gtk_route(&binary, &case) else {
            exit_unrun(
                &case,
                "GTK live route",
                &format!("unregistered case {binary} {case}"),
            );
        };
        let actual = std::env::var("TESSERA_TEST_ENV").unwrap_or_default();
        if !gtk_route_accepts(&binary, &case, &actual) {
            exit_unrun(
                &case,
                profile,
                &format!("route {route} requires profile {profile}, observed {actual:?}"),
            );
        }
    }

    /// Uses the registered route when the current GTK case has one.
    pub fn require_profile(test: &str, profiles: &[&str]) -> bool {
        let binary = std::env::var("NEXTEST_BINARY_ID").unwrap_or_default();
        let case = std::env::var("NEXTEST_TEST_NAME").unwrap_or_default();
        if gtk_route(&binary, &case).is_some() {
            require_gtk_live_route();
            true
        } else {
            tessera_backend_test_support::live_session::require_profile(test, profiles)
        }
    }

    /// Display profiles accepted by GTK-family live tests.
    pub const DISPLAY_PROFILES: &[&str] = &["x11-bare", "x11", "gnome-wayland", "all"];

    #[cfg(test)]
    mod gtk_route_tests {
        use super::{GTK_ROUTES, gtk_route, gtk_route_accepts};

        #[test]
        fn registered_routes_are_unique_and_match_their_required_profile() {
            let mut names = std::collections::BTreeSet::new();
            for line in GTK_ROUTES.lines().filter(|line| !line.starts_with('#')) {
                let fields: Vec<_> = line.split('\t').collect();
                assert_eq!(fields.len(), 4);
                assert!(
                    names.insert((fields[0], fields[1])),
                    "duplicate route {line}"
                );
                assert_eq!(
                    gtk_route(fields[0], fields[1]),
                    Some((fields[2], fields[3]))
                );
                assert!(matches!(
                    (fields[2], fields[3]),
                    ("xfce", "xfce") | ("gnome", "gnome") | ("linux", "all")
                ));
            }
            let expected = [
                ("tessera-ui-gtk", "shortcuts_panel_reads_widgets"),
                ("tessera-ui-adwaita", "shortcuts_panel_reads_widgets"),
                (
                    "tessera-ui-gtk::provider_core_values",
                    "the_previews_repaint_when_the_system_accent_changes",
                ),
                (
                    "tessera-ui-adwaita::provider_core_values",
                    "the_previews_repaint_when_the_system_accent_changes",
                ),
                (
                    "tessera-ui-adwaita::parity",
                    "widget_looks::the_preview_keeps_its_palette_in_both_looks",
                ),
                (
                    "tessera-ui-adwaita::preferences",
                    "areas::selected_area_and_focus_follow_the_accent",
                ),
                (
                    "tessera-ui-adwaita::chrome",
                    "baseline_warnings::the_libadwaita_preferences_window_logs_only_the_expected_warnings",
                ),
                (
                    "tessera-ui-gtk-toolkit",
                    "hud::tests::hud_thumbnail_follows_the_theme_accent",
                ),
                (
                    "tessera-ui-gtk-toolkit",
                    "hud::tests::a_failure_shows_a_sign_before_its_first_word",
                ),
                (
                    "tessera-ui-gtk-toolkit",
                    "preferences::pictures::layout_preview::tests::high_contrast_spacing_outlines_use_ink",
                ),
                (
                    "tessera-ui-gtk-toolkit::hud",
                    "hud_card_capture::the_card_is_translucent_and_round_only_while_the_display_composites",
                ),
                (
                    "tessera-ui-gtk-toolkit::hud",
                    "hud_first_frame::the_first_frame_of_the_hud_is_never_black_or_an_empty_card",
                ),
                (
                    "tessera-ui-gtk-toolkit::preferences_areas",
                    "layout_preview_geometry::a_diagram_is_stroked_in_the_accent_the_core_says",
                ),
                (
                    "tessera-ui-gtk-toolkit::preferences_areas",
                    "layout_preview_geometry::the_layout_picture_sits_in_the_screen_area_the_core_declares",
                ),
                (
                    "tessera-ui-gtk-toolkit::preferences_areas",
                    "layout_preview_geometry::the_spacing_picture_shows_as_many_windows_as_the_core_says",
                ),
                (
                    "tessera-ui-gtk-toolkit::preferences_navigation",
                    "preferences_hidpi_navigation::initial_section_paints_its_focus_ring_once_the_keyboard_is_used",
                ),
                (
                    "tessera-ui-gtk-toolkit::preferences_settings",
                    "xfce_controls::the_xfce_layout_row_focus_ring_reads_on_its_dark_ground",
                ),
                (
                    "tessera-ui-gtk-toolkit::preferences_settings",
                    "xfce_controls::the_xfce_spacing_preview_has_one_frame_and_fits_the_column",
                ),
                (
                    "tessera-ui-gtk-toolkit::preferences_window",
                    "style_look_parity::each_look_takes_the_accent_it_declares",
                ),
                (
                    "tessera-ui-gtk-toolkit::preferences_window",
                    "style_look_parity::the_item_ring_width_follows_each_look_and_only_the_item_rings",
                ),
                (
                    "tessera-ui-gtk-toolkit::preferences_window",
                    "about_health_strip::the_health_cards_hold_the_glyph_and_gap_the_core_reserves",
                ),
                (
                    "tessera-ui-gtk-toolkit::preferences_window",
                    "dialog_fit_430::the_add_sheet_is_modal_inside_xfce_owners_at_both_sizes_and_schemes",
                ),
                (
                    "tessera-ui-gtk-toolkit::probe",
                    "the_page_head_action_ends_the_head_line",
                ),
                (
                    "tessera-ui-gtk-toolkit::src_units",
                    "palette::cycle_and_add_focus_rings_use_the_custom_accent",
                ),
                (
                    "tessera-ui-gtk-toolkit::src_units",
                    "palette_c::danger_follows_theme_error_colour",
                ),
                (
                    "tessera-ui-gtk-toolkit::src_units",
                    "rules::focused_control_ring_tracks_user_accent_in_both_schemes",
                ),
            ];
            for (binary, case) in expected {
                assert!(
                    names.contains(&(binary, case)),
                    "unregistered GTK live case {binary} {case}"
                );
            }
            let borders = [
                ("tessera-ui-gtk", "the_cycle_list_has_one_border"),
                ("tessera-ui-adwaita", "the_cycle_list_has_one_round_border"),
            ];
            let of_both_looks = [
                "cycle_list::the_ring_of_a_cycle_row_is_whole_and_only_the_keyboard_shows_it",
                "keyed_edits::a_reader_hears_the_new_place_of_a_moved_rule",
                "keyed_edits::a_reader_hears_the_new_value_of_a_control",
                "keyed_edits::a_reader_hears_the_result_of_the_rule_tester",
                "notice_click::a_click_on_a_notice_button_leaves_the_focus_in_the_other_window",
                "reader::a_reader_is_given_what_the_core_says_of_each_control",
                "reduced_motion::the_card_is_complete_in_its_first_frame_without_motion",
                "reduced_motion::the_layout_pictures_stand_still_without_motion",
                "selected_page::the_open_page_is_the_one_selected_row_with_a_sharp_symbol",
                "whole_texts::every_text_is_whole_in_a_narrow_window",
                "whole_texts::every_text_is_whole_in_a_wide_window",
            ];
            for (package, border) in borders {
                let binary = format!("{package}::provider_core_values");
                let border = format!("cycle_list::{border}");
                for case in of_both_looks.into_iter().chain([border.as_str()]) {
                    assert!(
                        names.contains(&(binary.as_str(), case)),
                        "unregistered GTK live case {binary} {case}"
                    );
                }
            }
            assert_eq!(
                names.len(),
                expected.len() + borders.len() * (of_both_looks.len() + 1)
            );
            assert_eq!(gtk_route("missing", "missing"), None);
            assert!(gtk_route_accepts(
                "tessera-ui-gtk-toolkit::probe",
                "the_page_head_action_ends_the_head_line",
                "xfce:42"
            ));
            assert!(!gtk_route_accepts(
                "tessera-ui-gtk-toolkit::probe",
                "the_page_head_action_ends_the_head_line",
                "all:42"
            ));
            assert!(!gtk_route_accepts("missing", "missing", "xfce:42"));
        }
    }
}

mod drawn_probe;
mod leaves;
mod tables;

pub use drawn_probe::DRAWN_PROBE;
pub use leaves::{all_names, drawn_leaves};
pub use tables::*;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::hud::{HudPlacement, HudSurface};
use crate::notification::{NativeNotificationBackend, NotificationAvailability, NotificationError};
use crate::toolkit::component::{Live, NodeKind, NodeState, Tree};
use crate::toolkit::factory::{Position, ResolvedNode, ResolvedOption, ToolkitFactory};
use crate::toolkit::id::NodeId;
use crate::toolkit::peers::{
    BoardPeer, CardPeer, DiagramPeer, DialogPeer, ListPeer, Peer, SearchPeer, ShortcutRecorderPeer,
    ToastPeer, WindowPeer,
};
use crate::tray::{TrayActionCallback, TrayError, TrayIcon};
use crate::{
    Confirmed, IntegrationAction, IntegrationError, IntegrationKind, IntegrationOutcome,
    IntegrationProvider, IntegrationState, IntegrationStatus, NativeTrayBackend, TrayAvailability,
};
use tessera_i18n::Localizer;

/// An [`IntegrationProvider`] that records how often it was asked to change
/// something and moves its state like the real one: install → installed,
/// remove → absent. Set [`fail`](Self::fail) to make `apply` refuse.
pub struct FakeIntegration {
    pub state: Mutex<IntegrationState>,
    pub applied: AtomicUsize,
    pub fail: Mutex<Option<IntegrationError>>,
}

impl FakeIntegration {
    pub fn new(state: IntegrationState) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(state),
            applied: AtomicUsize::new(0),
            fail: Mutex::new(None),
        })
    }

    /// How many confirmed changes reached `apply`.
    pub fn applied(&self) -> usize {
        self.applied.load(Ordering::SeqCst)
    }
}

impl IntegrationProvider for FakeIntegration {
    fn status(&self) -> IntegrationStatus {
        IntegrationStatus {
            kind: IntegrationKind::new(
                tessera_i18n::ids::UI_INTEGRATION_GNOME_TITLE,
                tessera_i18n::ids::UI_INTEGRATION_GNOME_DESCRIPTION,
                tessera_i18n::ids::UI_SECTION_INTEGRATION,
            ),
            state: self.state.lock().unwrap().clone(),
            location: "/data/gnome-shell/extensions/tessera".to_owned(),
        }
    }

    fn apply(&self, confirmed: Confirmed) -> Result<IntegrationOutcome, IntegrationError> {
        self.applied.fetch_add(1, Ordering::SeqCst);
        if let Some(error) = self.fail.lock().unwrap().clone() {
            return Err(error);
        }
        match confirmed.action() {
            IntegrationAction::Install => {
                *self.state.lock().unwrap() = IntegrationState::Installed;
                Ok(IntegrationOutcome::NextLogin)
            }
            IntegrationAction::Remove => {
                *self.state.lock().unwrap() = IntegrationState::Absent;
                Ok(IntegrationOutcome::Removed {
                    cleanup_failures: Vec::new(),
                })
            }
        }
    }
}

/// What a [`RecordingFactory`] or one of its peers was asked to do. `peer` numbers the
/// peers in the order the factory made them, so two calls with the same `peer` reached the
/// same peer.
#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    Create {
        peer: usize,
        id: NodeId,
        kind: NodeKind,
        text: Option<String>,
        accelerator: Option<crate::tray::TrayShortcut>,
        options: Vec<ResolvedOption>,
        selected: Option<usize>,
        state: NodeState,
        index: usize,
        position: Position,
    },
    Update {
        peer: usize,
        id: NodeId,
        text: Option<String>,
        options: Vec<ResolvedOption>,
        selected: Option<usize>,
        state: NodeState,
    },
    Move {
        peer: usize,
        id: NodeId,
        index: usize,
    },
    Remove {
        peer: usize,
        id: NodeId,
    },
}

/// A [`ToolkitFactory`] with no toolkit: every kind becomes a [`RecordingPeer`], and every
/// call, on the factory and on its peers, lands in one log.
#[derive(Clone, Debug, Default)]
pub struct RecordingFactory {
    log: Arc<Mutex<Vec<Call>>>,
    told: Told,
}

/// What the peers told a screen reader: the node, the text and how it was told.
type Told = Arc<Mutex<Vec<(NodeId, String, Live)>>>;

impl RecordingFactory {
    /// Every call so far, in order.
    pub fn calls(&self) -> Vec<Call> {
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// What the peers told a screen reader since the last call, oldest first.
    pub fn take_told(&self) -> Vec<(NodeId, String, Live)> {
        std::mem::take(
            &mut self
                .told
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }

    fn made(&self, node: &ResolvedNode) -> RecordingPeer {
        let mut log = self
            .log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let peer = log
            .iter()
            .filter(|call| matches!(call, Call::Create { .. }))
            .count();
        log.push(Call::Create {
            peer,
            id: node.id.clone(),
            kind: node.kind,
            text: node.text.clone(),
            accelerator: node.accelerator.clone(),
            options: node.options.clone(),
            selected: node.selected,
            state: node.state.clone(),
            index: node.index,
            position: node.position,
        });
        RecordingPeer {
            peer,
            id: node.id.clone(),
            log: Arc::clone(&self.log),
            open: false,
            told: Arc::clone(&self.told),
        }
    }
}

/// The one peer type of a [`RecordingFactory`]: it logs what the realizer does to it and
/// stands for every kind of peer.
#[derive(Debug)]
pub struct RecordingPeer {
    peer: usize,
    id: NodeId,
    log: Arc<Mutex<Vec<Call>>>,
    open: bool,
    told: Told,
}

impl RecordingPeer {
    fn record(&self, call: Call) {
        self.log
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(call);
    }
}

impl Peer for RecordingPeer {
    fn update(&mut self, node: &ResolvedNode) {
        self.record(Call::Update {
            peer: self.peer,
            id: self.id.clone(),
            text: node.text.clone(),
            options: node.options.clone(),
            selected: node.selected,
            state: node.state.clone(),
        });
    }

    fn move_to(&mut self, index: usize) {
        self.record(Call::Move {
            peer: self.peer,
            id: self.id.clone(),
            index,
        });
    }

    fn remove(&mut self) {
        self.record(Call::Remove {
            peer: self.peer,
            id: self.id.clone(),
        });
    }

    fn announce(&mut self, text: &str, live: Live) {
        self.told
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((self.id.clone(), text.to_owned(), live));
    }
}

impl WindowPeer for RecordingPeer {
    fn present(&mut self) {
        self.open = true;
    }

    fn close(&mut self) {
        self.open = false;
    }
}

impl ListPeer for RecordingPeer {
    fn scroll_to(&mut self, _row: &NodeId) {}
}

impl CardPeer for RecordingPeer {}

impl BoardPeer for RecordingPeer {}

impl DiagramPeer for RecordingPeer {}

impl DialogPeer for RecordingPeer {
    fn present(&mut self) {
        self.open = true;
    }

    fn close(&mut self) {
        self.open = false;
    }

    fn is_open(&self) -> bool {
        self.open
    }
}

impl ToastPeer for RecordingPeer {
    fn dismiss(&mut self) {}
}

impl ShortcutRecorderPeer for RecordingPeer {
    fn cancel(&mut self) {}
}

impl SearchPeer for RecordingPeer {
    fn focus(&mut self) {}
}

impl HudSurface for RecordingPeer {
    fn place_within(&self, _area: tessera_core::geometry::Rect) {}
    fn show(&self, _tree: &crate::toolkit::component::Tree) {}

    fn destroy(&self) {}

    fn set_timeout(&self, _timeout: Duration) {}

    fn placement(&self) -> HudPlacement {
        HudPlacement::Surface
    }
}

impl NativeTrayBackend for RecordingPeer {
    fn availability(&self) -> TrayAvailability {
        TrayAvailability::Available
    }

    fn set_action_sink(&self, _on_action: TrayActionCallback) {}

    fn publish(&self, _: TrayIcon, _: &Tree, _: &Localizer) -> Result<(), TrayError> {
        Ok(())
    }

    fn remove(&self) -> Result<(), TrayError> {
        Ok(())
    }
}

impl NativeNotificationBackend for RecordingPeer {
    fn availability(&self) -> NotificationAvailability {
        NotificationAvailability::Available
    }

    fn post(
        &self,
        _: &Tree,
        _: &Localizer,
        _callback: tessera_ui::tray::TrayActionCallback,
    ) -> Result<(), NotificationError> {
        Ok(())
    }
}

/// The factory methods, one per kind: each logs the call and answers a [`RecordingPeer`].
macro_rules! recording_methods {
    ($($method:ident => $peer:ident),* $(,)?) => {
        $(fn $method(&mut self, node: &ResolvedNode) -> Self::$peer {
            self.made(node)
        })*
    };
}

impl ToolkitFactory for RecordingFactory {
    type Control = RecordingPeer;
    type Window = RecordingPeer;
    type List = RecordingPeer;
    type Card = RecordingPeer;
    type Board = RecordingPeer;
    type Dialog = RecordingPeer;
    type Toast = RecordingPeer;
    type ShortcutRecorder = RecordingPeer;
    type Search = RecordingPeer;
    type Diagram = RecordingPeer;
    type Hud = RecordingPeer;
    type Tray = RecordingPeer;
    type Notifier = RecordingPeer;

    recording_methods! {
        window => Window,
        header => Control,
        footer => Control,
        sidebar => Control,
        nav_item => Control,
        search => Search,
        page => Control,
        group => Control,
        fold => Control,
        card => Card,
        list => List,
        list_row => Control,
        chip => Control,
        diagram => Diagram,
        preview => Diagram,
        switch => Control,
        choice => Control,
        radio => Control,
        entry => Control,
        number => Control,
        color => Control,
        button => Control,
        menu_button => Control,
        link => Control,
        note => Control,
        field_button => Control,
        feedback => Control,
        info => Control,
        banner => Control,
        table => Control,
        dialog => Dialog,
        question => Dialog,
        sheet => Dialog,
        toast => Toast,
        secondary_surface => Dialog,
        hud => Hud,
        tray_menu => Tray,
        menu_item => Control,
        notification => Notifier,
        shortcut_recorder => ShortcutRecorder,
        area_board => Board,
        search_popup => Search,
        text_field => Control,
        separator => Control,
    }
}

/// Evidence for one direction of a keyboard walk: a return to navigation counts only after focus
/// entered the open page.
#[derive(Default)]
pub struct PageVisit {
    entered: bool,
}

impl PageVisit {
    /// Record whether the newly focused element belongs to the page content.
    pub fn observe(&mut self, in_page: bool) {
        self.entered |= in_page;
    }

    /// Did this pass reach at least one page descendant?
    #[must_use]
    pub fn entered(&self) -> bool {
        self.entered
    }
}

#[cfg(test)]
mod tests {
    use super::PageVisit;

    #[test]
    fn a_page_without_a_stop_fails_even_when_search_and_footer_receive_focus() {
        let mut visit = PageVisit::default();
        assert!(!visit.entered());
        for in_page in [false, false] {
            visit.observe(in_page);
        }
        assert!(!visit.entered());
    }

    #[test]
    fn only_the_direction_that_reached_page_content_passes() {
        let mut forward = PageVisit::default();
        for in_page in [false, true, false] {
            forward.observe(in_page);
        }
        assert!(forward.entered());
        let mut reverse = PageVisit::default();
        reverse.observe(false);
        assert!(!reverse.entered());
    }
}
