// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared behavior suites pass a provider that realizes the core's decisions and fail one
//! that keeps a decision of its own: each double stands for a provider, conforming or not.

use std::cell::Cell;

use std::rc::Rc;
use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_i18n::{Localizer, TextDirection};
use tessera_ui::accent::{AccentPart, AccentUptake, accent_in_force};
use tessera_ui::hud::{BADGE, HUD_CARD, HudDriver, HudWindowLayer, spoken_text, texts};
use tessera_ui::plugin::connect_accent_changed;
use tessera_ui::preferences::SessionTerms;
use tessera_ui::preferences::chord::{ChordKey, ChordMods, NamedKey, RecordedChord, record_chord};
use tessera_ui::preferences::pages::dialogs::DialogRequest;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::shell::shell;
use tessera_ui::preferences::pages::shell_state::OPENING_PAGE;
use tessera_ui::preferences::window_controller::{
    WindowCommand, WindowController, WindowHost, WindowInput,
};
use tessera_ui::toolkit::component::{NodeKind, Symbol, Tree};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::hud::HudParts;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::{Profile, RoleSite};
use tessera_ui_test_support::adapters::FakeSystemAppearance;
use tessera_ui_test_support::conformance::hud::DrawnBadge;
use tessera_ui_test_support::conformance::{
    AccessibleFacts, NativeKeyboard, NativeRecorder, RealizedAccent, RealizedHud, RecorderOutcome,
    ReferenceHost, WindowHarness, assert_accent_refresh_conforms, assert_hud_conforms,
    assert_hud_plays_timeline, assert_keyboard_conforms, assert_recorder_follows_core,
};

fn fails(expected: &str, run: impl FnOnce()) -> bool {
    tessera_ui_test_support::expect_refusal(expected, run);
    true
}

/// A profile whose role is the kind itself.
pub(crate) struct Kinds;

impl Profile for Kinds {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    fn role(kind: NodeKind) -> NodeKind {
        kind
    }
    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

/// A window that runs its own controller, moves the focus into a question as a native dialog
/// does, and hears native keys as the core's inputs. `deaf` drops a native Escape; `misnamed`
/// exposes rows under a name of its own.
struct Keyboard {
    window: WindowController,
    host: Host,
    deaf: bool,
    misnamed: bool,
}

#[derive(Default)]
struct Host {
    inner: ReferenceHost,
    in_question: bool,
}

impl WindowHost for Host {
    fn apply(&mut self, command: WindowCommand) {
        match &command {
            WindowCommand::OpenQuestion(_) => self.in_question = true,
            WindowCommand::CloseQuestion | WindowCommand::Focus(_) => self.in_question = false,
            _ => {}
        }
        self.inner.apply(command);
    }
}

impl Keyboard {
    fn new(deaf: bool, misnamed: bool) -> Self {
        let root = NodeId::root(Surface::Preferences).child("window");
        Self {
            window: WindowController::new(
                NoticesState::new(root.clone(), root.child("content"), true, false),
                SessionTerms::default(),
                Rc::new(Localizer::with_locale("en")),
            ),
            host: Host::default(),
            deaf,
            misnamed,
        }
    }
    fn post(&mut self, input: WindowInput) {
        self.window.handle(input, &mut self.host);
    }
}

impl NativeKeyboard for Keyboard {
    type Role = NodeKind;
    fn open(&mut self) {
        self.post(WindowInput::Open { page: None });
    }
    fn visible(&self) -> bool {
        self.host.inner.visible()
    }
    fn focused(&self) -> Option<NodeId> {
        if self.host.in_question {
            None
        } else {
            self.host.inner.focused()
        }
    }
    fn question_open(&self) -> bool {
        self.host.inner.question_open()
    }
    fn ask(&mut self, request: DialogRequest, focus_return: Option<NodeId>) {
        self.post(WindowInput::Ask {
            request,
            focus_return,
        });
    }
    fn press(&mut self, key: NamedKey) {
        match key {
            NamedKey::Escape if !self.deaf => self.post(WindowInput::Escape),
            // The native dialog activates its default button on Return and closes itself.
            NamedKey::Return => {
                self.host.apply(WindowCommand::CloseQuestion);
                self.post(WindowInput::QuestionClosed);
            }
            _ => {}
        }
    }
    fn accessible(&self, id: &NodeId) -> Option<AccessibleFacts<NodeKind>> {
        let tree = shell(|_| true, OPENING_PAGE, None);
        let node = tree.get(id)?;
        let parent = tree
            .nodes()
            .find(|candidate| candidate.children.iter().any(|child| child.id == *id))
            .map(|parent| parent.kind);
        let name = if self.misnamed {
            String::from("Section")
        } else {
            node.accessible_name
                .as_ref()
                .or(node.text.as_ref())?
                .resolve(&Localizer::with_locale("en"))
        };
        Some(AccessibleFacts {
            role: Kinds::role_at(&RoleSite::of_tree(node, parent)),
            name,
            enabled: true,
        })
    }
    fn close(&mut self) {
        self.post(WindowInput::Closed);
    }
}

fn keyboard(host: Keyboard) {
    let mut host = host;
    assert_keyboard_conforms::<Kinds, _>(&mut host, &Localizer::with_locale("en"));
}

#[test]
fn the_keyboard_suite_passes_a_window_that_obeys_the_core_and_fails_one_that_does_not() {
    keyboard(Keyboard::new(false, false));
    assert!(fails("a native Escape closes the question", || keyboard(
        Keyboard::new(true, false)
    )));
    assert!(fails("the accessibility tree exposes", || keyboard(
        Keyboard::new(false, true)
    )));
}

/// A recorder that maps the native press to the core grammar, or (`own_rule`) lets Shift alone
/// make any combination.
struct Recorder {
    own_rule: bool,
}

impl NativeRecorder for Recorder {
    fn record(&mut self, key: ChordKey, mods: ChordMods) -> RecorderOutcome {
        let core = record_chord(mods, key);
        if self.own_rule && mods.shift && core == RecordedChord::NeedsModifier {
            return RecorderOutcome::Recorded(String::from("<Shift>a"));
        }
        RecorderOutcome::of(core)
    }
}

#[test]
fn the_chord_suite_fails_a_recorder_with_a_rule_of_its_own() {
    assert_recorder_follows_core(&mut Recorder { own_rule: false });
    assert!(fails(
        "the recorder does not follow the core chord grammar",
        || assert_recorder_follows_core(&mut Recorder { own_rule: true })
    ));
}

/// An open picture and a switch with one optional fault in the refresh path.
struct Previews {
    painted: Rc<Cell<Option<[u8; 3]>>>,
    tile: Rc<Cell<Option<[u8; 3]>>>,
    fault: Option<Fault>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Fault {
    Stale,
    IgnoreCustom,
    SystemSwitch,
}

const SYSTEM_ACCENT: [u8; 3] = [0x35, 0x84, 0xe4];

impl RealizedAccent for Previews {
    fn open(&mut self) {
        let paint = |mark: &Cell<_>, tile: &Cell<_>| {
            mark.set(accent_in_force(false));
            tile.set(
                tessera_ui::accent::raw_accent_in_force(false)
                    .map(|raw| tessera_ui::accent::accent_fill(raw).0),
            );
        };
        paint(&self.painted, &self.tile);
        if self.fault != Some(Fault::Stale) {
            let painted = Rc::clone(&self.painted);
            let tile = Rc::clone(&self.tile);
            connect_accent_changed(move |_| paint(&painted, &tile));
        }
    }
    fn settle(&mut self) {}
    fn dark(&self) -> bool {
        false
    }
    fn preview_paints(&self, rgb: [u8; 3]) -> bool {
        if self.fault == Some(Fault::IgnoreCustom) && tessera_ui::accent::user_accent().is_some() {
            return false;
        }
        self.tile.get() == Some(rgb)
    }
    fn part_accent(&self, part: AccentPart) -> Option<[u8; 3]> {
        match part {
            AccentPart::Switch if self.fault == Some(Fault::SystemSwitch) => Some(SYSTEM_ACCENT),
            AccentPart::Switch => self.painted.get(),
            _ => None,
        }
    }
    fn close(&mut self) {}
}

/// A profile that tints the switch and leaves every other part to the system accent.
struct TintedSwitch;

impl Profile for TintedSwitch {
    type Role = NodeKind;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }

    fn accent_uptake(part: AccentPart) -> AccentUptake {
        if part == AccentPart::Switch {
            AccentUptake::Tinted
        } else {
            AccentUptake::SystemAccent
        }
    }
}

fn accent(fault: Option<Fault>) {
    let source = FakeSystemAppearance::watching(Some(SYSTEM_ACCENT));
    assert_accent_refresh_conforms::<TintedSwitch>(
        &mut Previews {
            painted: Rc::new(Cell::new(None)),
            tile: Rc::new(Cell::new(None)),
            fault,
        },
        source,
    );
}

#[test]
fn the_accent_suite_fails_previews_that_keep_the_old_accent() {
    accent(None);
    assert!(fails("missing system tile", || accent(Some(Fault::Stale))));
}

#[test]
fn the_accent_suite_fails_a_part_answered_tinted_that_paints_the_system_accent() {
    accent(None);
    assert!(fails("accent conformance: Switch", || accent(Some(
        Fault::SystemSwitch
    ))));
}

#[test]
fn the_accent_suite_restores_the_override_even_after_a_fault() {
    let previous = tessera_ui::accent::user_accent();
    let own = [1, 24, 138];
    tessera_ui::plugin::notify_accent(Some(own));
    assert!(fails("accent conformance: Switch", || accent(Some(
        Fault::SystemSwitch
    ))));
    let restored = tessera_ui::accent::user_accent();
    tessera_ui::plugin::notify_accent(previous);
    assert_eq!(restored, Some(own));
}

/// A HUD card that draws the title and detail of the tree, or (`always_counts`) also a window
/// count of its own, or (`no_sign`) leaves out the sign of a level, or
/// (`cuts_badge`) has a window that ends at the card.
#[derive(Default)]
struct Card {
    tree: Option<Tree>,
    always_counts: bool,
    no_sign: bool,
    cuts_badge: bool,
    locale: &'static str,
    drops_title: bool,
}

impl RealizedHud for Card {
    fn show(&mut self, tree: &Tree) {
        self.tree = Some(tree.clone());
    }
    fn drawn_texts(&self) -> Vec<String> {
        let localizer = Localizer::with_locale(self.locale);
        let tree = self.tree.as_ref().expect("shown");
        let mut drawn: Vec<String> = texts(tree, &localizer)
            .filter(|(node, _)| {
                node.id != tree.root().id
                    && !matches!(node.kind, tessera_ui::toolkit::component::NodeKind::Preview)
            })
            .map(|(_, text)| text)
            .collect();
        if self.drops_title && HudParts::of(tree).is_some_and(|parts| parts.thumbnail.is_some()) {
            drawn.remove(0);
        }
        if self.always_counts {
            drawn.push(tessera_ui::hud_text(
                tessera_ui::HudMessage::WindowCount(3),
                &localizer,
            ));
        }
        drawn
    }
    fn accessible_text(&self) -> String {
        spoken_text(
            self.tree.as_ref().expect("shown"),
            &Localizer::with_locale(self.locale),
        )
    }
    fn drawn_symbols(&self) -> Vec<(Symbol, u32)> {
        let hud = DrawnValues::DEFAULT.hud;
        let parts = HudParts::of(self.tree.as_ref().expect("shown")).expect("a card");
        let sign = parts.sign().filter(|_| !self.no_sign);
        std::iter::once((Symbol::BrandMark, BADGE.image))
            .chain(sign.map(|level| (Symbol::Level(level), hud.sign)))
            .collect()
    }
    fn drawn_badge(&self) -> DrawnBadge {
        let look = DrawnValues::DEFAULT.hud;
        let card = Rect::new(40, 40, 300, 90).expect("a card");
        DrawnBadge {
            window: if self.cuts_badge {
                card
            } else {
                Rect::new(0, 0, 380, 184).expect("a window")
            },
            card,
            badge: look.badge(card, TextDirection::Ltr).expect("a badge"),
            content_top: card.y() + look.padding_top as i32,
        }
    }
}

#[test]
fn the_hud_suite_fails_a_card_that_shows_a_count_the_model_hides() {
    let localizer = Localizer::with_locale("en");
    assert_hud_conforms(&mut Card::default(), &localizer);
    assert!(fails(
        "HUD conformance: Tall draws",
        || assert_hud_conforms(
            &mut Card {
                always_counts: true,
                ..Card::default()
            },
            &localizer,
        )
    ));
}

#[test]
fn the_hud_suite_fails_a_card_without_the_sign_of_its_level() {
    let mut card = Card {
        no_sign: true,
        ..Card::default()
    };
    assert!(fails("HUD conformance: a notice draws", || {
        assert_hud_conforms(&mut card, &Localizer::with_locale("en"))
    }));
}

#[test]
fn the_hud_suite_fails_a_window_that_cuts_the_badge() {
    let mut card = Card {
        cuts_badge: true,
        ..Card::default()
    };
    assert!(fails("cuts the badge", || assert_hud_conforms(
        &mut card,
        &Localizer::with_locale("en")
    )));
}

#[test]
fn the_hud_suite_fails_a_german_layout_card_that_loses_its_title() {
    let localizer = Localizer::with_locale("de");
    let mut card = Card {
        locale: "de",
        ..Card::default()
    };
    assert_hud_conforms(&mut card, &localizer);
    card.drops_title = true;
    assert!(fails(
        "HUD conformance: Tall draws",
        || assert_hud_conforms(&mut card, &localizer)
    ));
}

/// A HUD window whose opacity is what the driver set, or (`opaque`) always full.
#[derive(Default)]
struct Layer {
    shown: Option<f64>,
    opaque: bool,
}

impl HudWindowLayer for Layer {
    fn show_at(&mut self, _bounds: tessera_core::geometry::Rect) {
        self.shown.get_or_insert(0.0);
    }
    fn set_presentation(&mut self, opacity: f64, _scale: f64) {
        self.shown = Some(if self.opaque { 1.0 } else { opacity });
    }
    fn hide(&mut self) {
        self.shown = None;
    }
    fn destroy(&mut self) {
        self.shown = None;
    }
}

fn plays(opaque: bool) {
    let hold = Duration::from_millis(200);
    let driver = HudDriver::new(
        Layer {
            shown: None,
            opaque,
        },
        HUD_CARD,
        hold,
    );
    assert_hud_plays_timeline(&driver, HUD_CARD, hold, |layer| layer.shown);
}

#[test]
fn the_timeline_suite_fails_a_window_that_skips_the_fade() {
    plays(false);
    assert!(fails("HUD timeline: frame", || plays(true)));
}

#[test]
fn the_open_picture_must_repaint_on_a_free_accent() {
    accent(None);
    assert!(fails("missing custom tile", || accent(Some(
        Fault::IgnoreCustom
    ))));
}
