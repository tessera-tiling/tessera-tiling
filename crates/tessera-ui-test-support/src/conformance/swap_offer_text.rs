// SPDX-License-Identifier: GPL-3.0-or-later
//! A swap offer stays readable on the card of every provider: in each shipped language and at both
//! widths no text is cut, both pictures are described and each button keeps its size, and what the
//! card paints reads over a light and over a dark desktop.

use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;

use crate::hud::{HUD_BUTTON, Hud, HudNotice, HudPictureSource, NoticeAction, spoken_text, texts};
use crate::preferences::SwapAnswer;
use crate::toolkit::component::{Level, TextRef, Tree};
use crate::toolkit::hud::HudParts;
use crate::toolkit::names::ColorScheme;
use crate::tray::TrayAction;
use crate::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio};

/// The widths of the work areas the offer is shown in, in logical pixels.
const WIDTHS: [u32; 2] = [430, 1120];

/// The live card of a provider, read back from its native widgets.
pub trait RealizedOffer {
    /// Shows `tree` in a work area of the size of `area`, and runs the work it queues.
    fn show_in(&mut self, area: Rect, tree: &Tree);
    /// Every text the card draws whole. A text that is cut or elided is left out, or panics.
    fn whole_texts(&self) -> Vec<String>;
    /// What a screen reader hears when the card appears.
    fn spoken(&self) -> String;
    /// The accessible names of the pictures on the card.
    fn picture_names(&self) -> Vec<String>;
    /// The card and the button with `label`, in logical pixels of one space.
    fn card_and_button(&self, label: &str) -> (Rect, Rect);
    /// The ink and the ground of each of `texts`, sampled from what the card paints over a
    /// desktop that is all white in the light scheme and all black in the dark one.
    fn painted(&mut self, desktop: ColorScheme, texts: &[String]) -> Vec<[[u8; 3]; 2]>;
    /// Takes the card away for good.
    fn close(&mut self);
}

/// The longest offer: two applications, the note about the cycle and both buttons.
fn swap_offer_notice(localizer: &Localizer) -> HudNotice {
    let button = |key, answer| NoticeAction {
        label: TextRef::new(tessera_i18n::Message::from_bundle(key)),
        action: TrayAction::AnswerSwap {
            id: "offer".into(),
            answer,
        },
    };
    let conflict = localizer.text_with_pairs(
        "ui-swap-conflict-column",
        &[
            ("first", "Music".to_owned()),
            ("second", "Messages".to_owned()),
        ],
    );
    let text = [
        localizer.text("ui-swap-offer-title"),
        conflict,
        localizer.text("ui-swap-offer-fits"),
        localizer.text("ui-swap-offer-outside"),
    ]
    .join("\n");
    let mut notice = HudNotice::told(Level::Info, text).with_actions(
        button("ui-swap-offer-apply", SwapAnswer::Apply),
        Some(button("ui-swap-offer-dismiss", SwapAnswer::Dismiss)),
        localizer,
    );
    notice.comparison = Some((
        HudPictureSource::BuiltIn(LayoutId::Tall),
        HudPictureSource::BuiltIn(LayoutId::WidescreenTallRight),
    ));
    notice.unasked = true;
    notice.hold_longer = true;
    notice.body_action = false;
    notice
}

/// Opens the card in every shipped language and checks the offer at both widths.
pub fn assert_swap_offer_conforms<H: RealizedOffer>(mut open: impl FnMut(&'static str) -> H) {
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let mut hud = open(locale);
        for width in WIDTHS {
            let tree = Hud::tree(&swap_offer_notice(&localizer));
            hud.show_in(
                Rect::new(0, 0, width, 900).expect("a work area has room"),
                &tree,
            );
            let at = format!("{locale} at {width}");
            assert_offer(&hud, &tree, &localizer, &at);
            // The colours do not depend on the language.
            if locale == "en" {
                assert_offer_reads(&mut hud, &tree, &localizer, &at);
            }
        }
        hud.close();
    }
}

/// The texts the card draws, without the ones that only a screen reader gets.
fn drawn_texts(tree: &Tree, localizer: &Localizer) -> Vec<String> {
    texts(tree, localizer)
        .filter(|(node, _)| node.id != tree.root().id && !node.decorative)
        .map(|(_, text)| text)
        .collect()
}

fn assert_offer_reads(hud: &mut impl RealizedOffer, tree: &Tree, localizer: &Localizer, at: &str) {
    let texts = drawn_texts(tree, localizer);
    for desktop in [ColorScheme::Light, ColorScheme::Dark] {
        let painted = hud.painted(desktop, &texts);
        assert_eq!(
            painted.len(),
            texts.len(),
            "swap offer, {at}: every text is sampled"
        );
        for (text, [ink, ground]) in texts.iter().zip(painted) {
            let ratio = contrast_ratio(ink.map(f64::from), ground.map(f64::from));
            assert!(
                ratio >= AA_NORMAL_TEXT_RATIO,
                "swap offer, {at}, {desktop:?} desktop: {text:?} reads at {ratio:.2}:1 \
                 ({ink:?} on {ground:?})"
            );
        }
    }
}

fn assert_offer(hud: &impl RealizedOffer, tree: &Tree, localizer: &Localizer, at: &str) {
    let whole = hud.whole_texts();
    for text in drawn_texts(tree, localizer) {
        assert!(
            whole.contains(&text),
            "swap offer, {at}: {text:?} is cut or missing in {whole:?}"
        );
    }
    assert_eq!(
        hud.spoken(),
        spoken_text(tree, localizer),
        "swap offer, {at}: the announcement is not the line the core speaks"
    );
    let parts = HudParts::of(tree).expect("a card");
    let comparison = parts.comparison.expect("the offer compares two layouts");
    let named = hud.picture_names();
    for picture in [comparison.now, comparison.suggested] {
        let name = picture.accessible_name.as_ref().expect("a description");
        let name = name.resolve(localizer);
        assert!(
            named.contains(&name),
            "swap offer, {at}: no picture is described as {name:?} in {named:?}"
        );
    }
    for key in ["ui-swap-offer-apply", "ui-swap-offer-dismiss"] {
        let label = localizer.text(key);
        let (card, button) = hud.card_and_button(&label);
        assert_eq!(
            card.intersection(button),
            Some(button),
            "swap offer, {at}: the button {label:?} leaves the card"
        );
        assert!(
            button.height() >= HUD_BUTTON.height,
            "swap offer, {at}: the button {label:?} is {} high, the core gives {}",
            button.height(),
            HUD_BUTTON.height
        );
    }
}
