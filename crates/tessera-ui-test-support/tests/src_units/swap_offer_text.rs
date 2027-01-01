// SPDX-License-Identifier: GPL-3.0-or-later
use rstest::rstest;
use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HUD_BUTTON, spoken_text, texts};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::hud::HudParts;
use tessera_ui::toolkit::names::ColorScheme;
use tessera_ui_test_support::conformance::{RealizedOffer, assert_swap_offer_conforms};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fault {
    CutsACaption,
    SaysNothing,
    HidesAPicture,
    LowButton,
    ButtonOutside,
    PaleText,
}

/// A card that shows what the tree declares, less its fault.
struct Card {
    fault: Option<Fault>,
    localizer: Localizer,
    tree: Option<Tree>,
}

impl Card {
    fn tree(&self) -> &Tree {
        self.tree.as_ref().expect("shown")
    }
}

impl RealizedOffer for Card {
    fn show_in(&mut self, _area: Rect, tree: &Tree) {
        self.tree = Some(tree.clone());
    }
    fn whole_texts(&self) -> Vec<String> {
        let parts = HudParts::of(self.tree()).unwrap().comparison.unwrap();
        texts(self.tree(), &self.localizer)
            .filter(|(node, _)| {
                self.fault != Some(Fault::CutsACaption) || node.id != parts.suggested_caption.id
            })
            .map(|(_, text)| text)
            .collect()
    }
    fn spoken(&self) -> String {
        if self.fault == Some(Fault::SaysNothing) {
            return String::new();
        }
        spoken_text(self.tree(), &self.localizer)
    }
    fn picture_names(&self) -> Vec<String> {
        let parts = HudParts::of(self.tree()).unwrap().comparison.unwrap();
        let shown = if self.fault == Some(Fault::HidesAPicture) {
            1
        } else {
            2
        };
        [parts.now, parts.suggested]
            .into_iter()
            .take(shown)
            .map(|node| {
                let name = node.accessible_name.as_ref().unwrap();
                name.resolve(&self.localizer)
            })
            .collect()
    }
    fn card_and_button(&self, _label: &str) -> (Rect, Rect) {
        let low = u32::from(self.fault == Some(Fault::LowButton));
        let left = if self.fault == Some(Fault::ButtonOutside) {
            300
        } else {
            32
        };
        (
            Rect::new(0, 0, 400, 300).unwrap(),
            Rect::new(left, 200, 200, HUD_BUTTON.height - low).unwrap(),
        )
    }
    fn painted(&mut self, desktop: ColorScheme, texts: &[String]) -> Vec<[[u8; 3]; 2]> {
        // Pale only over a light desktop, where the card lets the ground through.
        let pale = self.fault == Some(Fault::PaleText) && !desktop.is_dark();
        let ground = if pale { [150; 3] } else { [40; 3] };
        vec![[[255; 3], ground]; texts.len()]
    }
    fn close(&mut self) {
        self.tree = None;
    }
}

fn check(fault: Option<Fault>) {
    assert_swap_offer_conforms(|locale| Card {
        fault,
        localizer: Localizer::with_locale(locale),
        tree: None,
    });
}

#[test]
fn the_offer_suite_accepts_a_card_that_shows_the_tree() {
    check(None);
}

#[rstest]
#[case::cut_caption(Fault::CutsACaption, "is cut or missing")]
#[case::silent(Fault::SaysNothing, "is not the line the core speaks")]
#[case::hidden_picture(Fault::HidesAPicture, "no picture is described")]
#[case::low_button(Fault::LowButton, "high, the core gives")]
#[case::pale_text(Fault::PaleText, "Light desktop")]
#[case::button_outside(Fault::ButtonOutside, "leaves the card")]
fn the_offer_suite_fails_a_card_with_a_fault(#[case] fault: Fault, #[case] says: &str) {
    let failure = std::panic::catch_unwind(|| check(Some(fault))).expect_err("the fault is caught");
    let message = failure
        .downcast_ref::<String>()
        .expect("a formatted message");
    assert!(message.contains(says), "{message}");
}
