// SPDX-License-Identifier: GPL-3.0-or-later
//! The Rules page on a system without areas, wide and narrow, light and dark: neither the tester
//! nor the rule editor offers an area, and the tester's verdict stays on one line.
use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindows, PreferencesModel};
use tessera_ui::provider::{Platform, UiProviderFactory, UiSessionFacts};
use tessera_ui::{ActionBus, PreferencesHost};
use tessera_ui_windows::{Win32RuntimeAdapter, WinUiProviderFactory, platform};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Accessibility::TreeScope_Descendants;

use crate::common;
use common::uia::{has_named_element, invoke_only_named, process_window, wait_until, with_uia};

/// One line of body text (20 DIP in the WinUI table) with room for rounding, short of two.
const ONE_LINE_DIP: f64 = 30.0;

fn named_rects(window: HWND) -> Vec<(String, RECT)> {
    with_uia(window, |automation, root| {
        // SAFETY: plain reads over the live UI Automation tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            let mut named = Vec::new();
            for i in 0..all.Length()? {
                let e = all.GetElement(i)?;
                let r = e.CurrentBoundingRectangle()?;
                if r.right > r.left {
                    named.push((e.CurrentName()?.display().to_string(), r));
                }
            }
            Ok(named)
        }
    })
    .expect("the page is read")
}

/// Every name under the window, shown or scrolled away.
fn all_names(window: HWND) -> Vec<String> {
    with_uia(window, |automation, root| {
        // SAFETY: plain reads over the live UI Automation tree.
        unsafe {
            let all = root.FindAll(TreeScope_Descendants, &automation.CreateTrueCondition()?)?;
            (0..all.Length()?)
                .map(|i| Ok(all.GetElement(i)?.CurrentName()?.display().to_string()))
                .collect()
        }
    })
    .expect("the window is read")
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn rules_without_areas_offer_no_area_and_keep_the_verdict_on_one_line() {
    rules_without_areas(false, SchemeChoice::Light);
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn rules_without_areas_narrow_offer_no_area_and_keep_the_verdict_on_one_line() {
    rules_without_areas(true, SchemeChoice::Light);
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn rules_without_areas_dark_offer_no_area_and_keep_the_verdict_on_one_line() {
    rules_without_areas(false, SchemeChoice::Dark);
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn rules_without_areas_narrow_dark_offer_no_area_and_keep_the_verdict_on_one_line() {
    rules_without_areas(true, SchemeChoice::Dark);
}

fn rules_without_areas(narrow: bool, scheme: SchemeChoice) {
    let _area = narrow.then(common::work_area::narrow_work_area);
    let facts = UiSessionFacts::new(Platform::Windows).with_scheme(scheme);
    let _handle = WinUiProviderFactory::SYSTEM
        .open(&facts)
        .expect("winui provider opens");
    let localizer = Localizer::with_locale("en");
    let adapter = Win32RuntimeAdapter::new();
    let mut model = PreferencesModel::new(&localizer);
    model.general.ui_style = tessera_settings::UiStyle::new(platform::STYLE);
    model.general.workspace_assignments_unsupported = Some("no areas here".to_owned());
    let snapshot = model.clone();
    adapter.configure_preferences(
        model,
        Rc::new(move || snapshot.clone()),
        // One open window, so the tester has a verdict to give.
        Rc::new(|| OpenWindows::Listed(vec![common::window(9, "org.mozilla.firefox", 1)])),
        None,
        Rc::new(|_| Ok(())),
    );
    adapter.activate_action(&preferences_page_action(SectionId::Rules));
    let window = wait_until(Duration::from_secs(30), process_window).expect("the Rules window");
    let new_rule = localizer.text("ui-rules-new");
    wait_until(Duration::from_secs(10), || {
        has_named_element(window, &new_rule).then_some(())
    })
    .expect("the New rule action appears");
    std::thread::sleep(Duration::from_secs(2));

    // The page is read at every scroll step: what sits below the fold has no bounds until shown.
    let mut page = Vec::new();
    for percent in [0.0, 25.0, 50.0, 75.0, 100.0] {
        with_uia(window, |automation, root| {
            common::uia::scroll_to(automation, root, percent)
        })
        .expect("the page scrolls");
        std::thread::sleep(Duration::from_millis(500));
        page.extend(named_rects(window));
    }
    let unmatched = localizer.text(tessera_i18n::ids::UI_LABEL_FLOATING_IS_BLACKLIST);
    assert!(
        page.iter().any(|(name, _)| name == &unmatched),
        "the Unmatched windows label has visible bounds"
    );
    let area_line = localizer.text("ui-rules-verdict-area-current");
    let area_cause = localizer.text("ui-rules-cause-area-none");
    let offered: Vec<_> = page
        .iter()
        .filter(|(name, _)| name.contains(&area_line) || name.contains(&area_cause))
        .collect();
    assert!(offered.is_empty(), "the tester names no area: {offered:?}");
    let verdicts = [
        localizer.text("ui-rules-verdict-tile"),
        localizer.text("ui-rules-verdict-float"),
    ];
    let verdict = page
        .iter()
        .find(|(name, _)| verdicts.iter().any(|v| name.starts_with(v.as_str())))
        .unwrap_or_else(|| panic!("the tester shows its verdict: {page:?}"));
    // SAFETY: the window is live.
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) };
    let height = f64::from(verdict.1.bottom - verdict.1.top) * 96.0 / f64::from(dpi);
    assert!(
        height < ONE_LINE_DIP,
        "the verdict {verdict:?} takes {height:.1} DIP, more than one line"
    );

    assert!(invoke_only_named(window, &new_rule), "open the rule editor");
    let field = localizer.text("ui-label-assignment-id");
    wait_until(Duration::from_secs(10), || {
        has_named_element(window, &field).then_some(())
    })
    .expect("the rule editor opens");
    let editor = all_names(window);
    let area_choices = [
        localizer.text("ui-rule-editor-effect-area"),
        localizer.text("ui-rule-editor-area-label"),
    ];
    let offered: Vec<_> = editor
        .iter()
        .filter(|name| area_choices.iter().any(|c| *name == c))
        .collect();
    assert!(offered.is_empty(), "the editor offers no area: {offered:?}");
}
