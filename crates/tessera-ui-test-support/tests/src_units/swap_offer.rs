// SPDX-License-Identifier: GPL-3.0-or-later
use std::panic::{AssertUnwindSafe, catch_unwind};

use rstest::rstest;
use tessera_ui::preview::artwork::{PASS_MS, PreparedSwap};
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui_test_support::conformance::{
    ArtworkMotion, OfferCardCase, OfferPreparationWork, RealizedOfferCard,
    assert_offer_card_conforms,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fault {
    FirstPass,
    SecondPass,
    FinalHold,
    ReducedMotion,
    Replay,
    Replacement,
    Theme,
    Scale,
    FrameWork,
    RetainedFrames,
    ClosedFrames,
}

struct Driver {
    fault: Option<Fault>,
    case: Option<OfferCardCase>,
    frames: Option<PreparedSwap>,
    elapsed: u32,
    replayed: bool,
    work: OfferPreparationWork,
}

impl Driver {
    fn new(fault: Option<Fault>) -> Self {
        Self {
            fault,
            case: None,
            frames: None,
            elapsed: 0,
            replayed: false,
            work: OfferPreparationWork::default(),
        }
    }
}

impl RealizedOfferCard for Driver {
    fn show(&mut self, case: &OfferCardCase) {
        if let Some(old) = &self.case {
            if (self.fault == Some(Fault::Replacement)
                && (old.before != case.before || old.after != case.after))
                || (self.fault == Some(Fault::Theme) && old.dark != case.dark)
                || (self.fault == Some(Fault::Scale) && old.scale != case.scale)
            {
                return;
            }
        }
        let mut shown = case.clone();
        if self.fault == Some(Fault::ReducedMotion) {
            shown.motion = ArtworkMotion::Normal;
        }
        self.frames = Some(shown.prepared());
        self.case = Some(case.clone());
        self.elapsed = 0;
        self.replayed = false;
        self.work.parses += 1;
        self.work.rasters += 1;
    }

    fn advance(&mut self, elapsed_ms: u32) {
        self.elapsed = match self.fault {
            Some(Fault::FirstPass) if elapsed_ms == 600 => 0,
            Some(Fault::SecondPass) if elapsed_ms == PASS_MS + 600 => 0,
            Some(Fault::FinalHold) if elapsed_ms >= 2 * PASS_MS => 600,
            Some(Fault::Replay) if self.replayed => 2 * PASS_MS,
            _ => elapsed_ms,
        };
        if self.fault == Some(Fault::FrameWork) {
            self.work.rasters += 1;
        }
    }

    fn capture(&mut self) -> [Thumbnail; 2] {
        let frames = self.frames.as_ref().unwrap().at(self.elapsed);
        [frames[0].pixels.clone(), frames[1].pixels.clone()]
    }

    fn replay(&mut self) {
        self.replayed = true;
        self.elapsed = 0;
    }

    fn preparation_work(&self) -> OfferPreparationWork {
        self.work
    }
    fn retained_preparations(&self) -> usize {
        if self.frames.is_none() {
            0
        } else if self.fault == Some(Fault::RetainedFrames)
            && self
                .case
                .as_ref()
                .is_some_and(|case| case.before.layout == tessera_core::layout::LayoutId::Grid)
        {
            2
        } else {
            1
        }
    }
    fn close(&mut self) {
        if self.fault != Some(Fault::ClosedFrames) {
            self.frames = None;
        }
    }
}

#[test]
fn offer_card_accepts_a_conforming_driver() {
    assert_offer_card_conforms(&mut Driver::new(None));
}

#[rstest]
#[case::first_pass(Fault::FirstPass)]
#[case::second_pass(Fault::SecondPass)]
#[case::final_hold(Fault::FinalHold)]
#[case::reduced_motion(Fault::ReducedMotion)]
#[case::replay(Fault::Replay)]
#[case::replacement(Fault::Replacement)]
#[case::theme(Fault::Theme)]
#[case::scale(Fault::Scale)]
#[case::per_frame_work(Fault::FrameWork)]
#[case::retained_frames(Fault::RetainedFrames)]
#[case::closed_frames(Fault::ClosedFrames)]
fn offer_card_rejects_each_broken_driver(#[case] fault: Fault) {
    assert!(
        catch_unwind(AssertUnwindSafe(|| assert_offer_card_conforms(
            &mut Driver::new(Some(fault))
        )))
        .is_err(),
        "{fault:?}"
    );
}
