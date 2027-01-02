// SPDX-License-Identifier: GPL-3.0-or-later
//! The tag of a custom layout that fails, as WinUI paints it in each scheme.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use crate::common::uia::{
    Printed, bring_to_foreground, describe_within, pixel_index, process_window, px, scroll_until,
    vertical_views, wait_until, with_uia,
};
use tessera_i18n::Localizer;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{CustomLayoutRow, CustomLayoutStatus, OpenWindows, PreferencesModel};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::Color;
use tessera_ui::{ActionBus, Design, PREFERENCES_ACTION, PreferencesHost};
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_windows::{Win32RuntimeAdapter, platform};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Accessibility::{
    IUIAutomation, IUIAutomationElement, TreeScope_Descendants, UIA_ScrollPatternId,
    UIA_TextControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER, SetWindowPos,
};

const APPEAR: Duration = Duration::from_secs(30);

/// The empty rectangle of a row out of view put the samples above and left of the window.
#[test]
fn a_sample_outside_the_window_has_no_pixel() {
    let window = RECT {
        left: 26,
        top: 26,
        right: 1126,
        bottom: 837,
    };
    for (x, y) in [(-24, 0), (25, 26), (26, 25), (1126, 26), (26, 837)] {
        assert_eq!(pixel_index(&window, x, y), None, "({x}, {y})");
    }
    assert_eq!(pixel_index(&window, 26, 26), Some(0));
    assert_eq!(pixel_index(&window, 1125, 836), Some(1100 * 811 - 1));
}

#[test]
fn the_failure_tag_reads_on_its_tint_in_the_light_scheme() {
    failure_tag_reads(SchemeChoice::Light, false);
}

#[test]
fn the_failure_tag_reads_on_its_tint_in_the_dark_scheme() {
    failure_tag_reads(SchemeChoice::Dark, false);
}

/// One scheme is enough: the fold cuts the words the same in both.
#[test]
fn a_failure_tag_cut_by_the_fold_is_scrolled_into_view() {
    failure_tag_reads(SchemeChoice::Light, true);
}

/// What one capture shows where UI Automation places the tag.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Seen {
    /// No danger ink: the capture does not show the tag, so it says nothing about its tint.
    NoWords,
    /// The words on the bare ground: the tag is painted and its tint is missing.
    NoTint,
    Tinted {
        fill: [i32; 3],
        ground: [i32; 3],
    },
}

/// Reads the tag whose words are at `rect`, `pad` pixels inside the ends of its pill.
fn seen(at: impl Fn(i32, i32) -> [i32; 3], rect: &RECT, pad: i32, danger: [i32; 3]) -> Seen {
    // Half the red of the danger ink: more than the tint has, and grey text has none.
    let red = |pixel: [i32; 3]| pixel[0] - pixel[1];
    let words = (rect.top..rect.bottom)
        .flat_map(|y| (rect.left..rect.right).map(move |x| (x, y)))
        .any(|(x, y)| red(at(x, y)) * 2 >= red(danger));
    let mid = (rect.top + rect.bottom) / 2;
    let fill = at(rect.left - pad / 2 - 1, mid);
    let ground = at(rect.left - 3 * pad, mid);
    match (words, fill == ground) {
        (false, _) => Seen::NoWords,
        (true, true) => Seen::NoTint,
        (true, false) => Seen::Tinted { fill, ground },
    }
}

/// A capture without the tag is told from a tag without its tint: only the first may be waited
/// for.
#[test]
fn a_capture_without_the_words_is_not_a_missing_tint() {
    const GROUND: [i32; 3] = [50, 50, 50];
    const TINT: [i32; 3] = [83, 67, 68];
    const DANGER: [i32; 3] = [255, 153, 164];
    let rect = RECT {
        left: 100,
        top: 10,
        right: 130,
        bottom: 24,
    };
    let read = |words: [i32; 3], tint: [i32; 3]| {
        let frame = |x: i32, _: i32| {
            if x == 110 {
                words
            } else if (92..138).contains(&x) {
                tint
            } else {
                GROUND
            }
        };
        seen(frame, &rect, 8, DANGER)
    };
    assert_eq!(read(GROUND, GROUND), Seen::NoWords, "an older frame");
    assert_eq!(read([255; 3], GROUND), Seen::NoWords, "another text");
    assert_eq!(read(TINT, TINT), Seen::NoWords, "a pill without its words");
    assert_eq!(read(DANGER, GROUND), Seen::NoTint);
    let tinted = Seen::Tinted {
        fill: TINT,
        ground: GROUND,
    };
    assert_eq!(read(DANGER, TINT), tinted);
}

/// The rectangle of the tag's words, while they are `clear` pixels away from the top and the
/// bottom of every scrolled view around them.
fn tag_on_screen(
    automation: &IUIAutomation,
    root: &IUIAutomationElement,
    word: &str,
    clear: i32,
) -> windows::core::Result<RECT> {
    // SAFETY: COM reads on elements of this live window while `with_uia` holds COM.
    unsafe {
        let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
        let walker = automation.RawViewWalker()?;
        'elements: for index in 0..all.Length()? {
            let element: IUIAutomationElement = all.GetElement(index)?;
            if element.CurrentControlType()? != UIA_TextControlTypeId
                || element.CurrentIsOffscreen()?.as_bool()
                || String::from_utf16_lossy(&element.CurrentName()?) != word
            {
                continue;
            }
            let rect = element.CurrentBoundingRectangle()?;
            if rect.right <= rect.left || rect.bottom <= rect.top {
                continue;
            }
            // The rectangle of cut words is only their visible part, and it ends some pixels
            // before the edge that the view reports.
            let room = RECT {
                top: rect.top - clear,
                bottom: rect.bottom + clear,
                ..rect
            };
            let mut above = walker.GetParentElement(&element);
            while let Ok(parent) = above {
                if parent.GetCurrentPattern(UIA_ScrollPatternId).is_ok()
                    && !crate::inside(&room, &parent.CurrentBoundingRectangle()?)
                {
                    continue 'elements;
                }
                above = walker.GetParentElement(&parent);
            }
            return Ok(rect);
        }
        Err(windows::core::Error::empty())
    }
}

/// Lowers the window until its fold leaves a third of the words in view, at the first place where
/// [`scroll_until`] meets them, and answers its height. `whole` is the height of uncut words.
fn cut_the_words(window: HWND, word: &str, whole: i32) -> i32 {
    let third = whole / 3;
    let size = || {
        let bounds = Printed::of(window).bounds;
        (bounds.right - bounds.left, bounds.bottom - bounds.top)
    };
    loop {
        let (words, percent) = scroll_until(window, APPEAR, |automation, root| {
            let words = tag_on_screen(automation, root, word, 0)?;
            let views = vertical_views(automation, root)?;
            let view = views.first().ok_or_else(windows::core::Error::empty)?;
            // SAFETY: plain read of a live pattern.
            Ok((words, unsafe { view.CurrentVerticalScrollPercent()? }))
        })
        .expect("a part of the words is on screen on the Layouts page");
        let shown = words.bottom - words.top;
        let (width, height) = size();
        if shown <= third {
            return height;
        }
        // Scrolled to the same percent, a lower window also moves the words up by that share. At
        // the end of the page the fold takes nothing, and the height becomes 0, which is refused.
        let less = (f64::from(shown - third) / (1.0 - percent / 100.0)) as i32;
        let lower = height.saturating_sub(less).max(0);
        // SAFETY: resizes the live window; no pointer is passed.
        unsafe {
            SetWindowPos(
                window,
                None,
                0,
                0,
                width,
                lower,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
        }
        .expect("the window takes a height");
        let taken = size().1;
        if taken != lower {
            tessera_ui_test_support::test_support::test_env::exit_unrun(
                "a_failure_tag_cut_by_the_fold_is_scrolled_into_view",
                "a fold across the tag",
                &format!(
                    "{shown} of {whole} pixels of the words show at {percent} %, and the window \
                     went from {height} to {taken} instead of {lower}"
                ),
            );
        }
    }
}

fn failure_tag_reads(choice: SchemeChoice, cut: bool) {
    let _live = crate::common::uia::live_window();
    let _scheme = platform::notice_test_scheme(choice);
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.layouts.custom_layouts = vec![CustomLayoutRow {
        id: "broken".to_owned(),
        name: "broken.js".to_owned(),
        status: CustomLayoutStatus::Fails("line 1".to_owned()),
    }];
    let held = Rc::new(RefCell::new(model.clone()));
    let adapter = Win32RuntimeAdapter::new();
    adapter.configure_preferences(
        model,
        Rc::new(move || held.borrow().clone()),
        Rc::new(|| OpenWindows::Unsupported),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(PREFERENCES_ACTION);
    let window = wait_until(APPEAR, process_window).expect("the preferences window");
    adapter.activate_action(&preferences_page_action(SectionId::Layouts));
    bring_to_foreground(window);
    let word = localizer.text("ui-layouts-custom-status-error");
    let pad = px(
        window,
        DrawnValues::for_design(Design::Windows)
            .areas
            .tag
            .padding_inline,
    );
    // About one line of the tag's text.
    let clear = 2 * pad;
    // The row is below the fold of a short window, and an element out of view has an empty
    // rectangle: the page is scrolled until the tag is on screen and at rest.
    let in_view = || {
        scroll_until(window, APPEAR, |automation, root| {
            tag_on_screen(automation, root, &word, clear)
        })
        .expect("the tag is whole on screen on the Layouts page")
    };
    let mut rect = in_view();
    let height = cut.then(|| cut_the_words(window, &word, rect.bottom - rect.top));
    if cut {
        rect = in_view();
    }
    let dark = choice == SchemeChoice::Dark;
    let [red, green, blue, _] = Win32Translation::role(Color::Danger, dark).to_le_bytes();
    let danger = [red, green, blue].map(i32::from);
    let mut shot = Printed::of(window);
    // UI Automation places the tag before the window paints it. The wait is for its words, in a
    // capture the tag did not move under; the tint is then judged in that same capture.
    let (mut unpainted, mut moved) = (0, 0);
    let read = wait_until(APPEAR, || {
        shot = Printed::of(window);
        let now = with_uia(window, |automation, root| {
            tag_on_screen(automation, root, &word, clear)
        })?;
        if std::mem::replace(&mut rect, now) != now {
            moved += 1;
            return None;
        }
        let read = seen(|x, y| shot.at(x, y), &rect, pad, danger);
        unpainted += i32::from(read == Seen::NoWords);
        (read != Seen::NoWords).then_some(read)
    })
    .unwrap_or(Seen::NoWords);
    let about = format!(
        "{choice:?}: {unpainted} captures without the words, {moved} with the tag moving; \
         words {rect:?}, window {:?}, {} dpi",
        shot.bounds, shot.dpi
    );
    eprintln!("{about}");
    if let Some(height) = height {
        assert_eq!(
            shot.bounds.bottom - shot.bounds.top,
            height,
            "the window lost the height that cuts the words"
        );
    }
    let Seen::Tinted { fill, ground } = read else {
        let fault = match read {
            Seen::NoWords => "no capture shows the words of the tag",
            _ => "the tint is not drawn",
        };
        let row = RECT {
            top: rect.top - 4 * pad,
            bottom: rect.bottom + 4 * pad,
            ..shot.bounds
        };
        panic!(
            "{fault}; {about}; around it:\n{}",
            describe_within(window, row)
        );
    };
    assert_eq!(
        ground.iter().sum::<i32>() < 3 * 128,
        dark,
        "the window took the scheme: ground {ground:?}; {about}"
    );
    let ratio = |pixel: [i32; 3]| {
        tessera_ui::wcag::contrast_ratio(pixel.map(f64::from), fill.map(f64::from))
    };
    let best = (rect.top..rect.bottom)
        .flat_map(|y| (rect.left..rect.right).map(move |x| (x, y)))
        .map(|(x, y)| ratio(shot.at(x, y)))
        .fold(1.0, f64::max);
    assert!(
        best >= 4.5,
        "{choice:?}: the ink on {fill:?} is {best:.2}:1"
    );
}
