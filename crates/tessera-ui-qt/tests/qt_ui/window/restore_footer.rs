// SPDX-License-Identifier: GPL-3.0-or-later
//! The foot of a settings page in the real window: the help and the button that restores the
//! page stand where the core puts them, under the line it declares.

use crate::support::fixtures::{OpenWindow, Probe, wait_until_still};
use tessera_ui::SectionId;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::names::{Measure, Spacing};

/// The help, the button, the foot that holds them and the line above it, in window coordinates.
fn parts(open: &OpenWindow) -> [[f64; 4]; 4] {
    [
        "restore-help",
        "restore-page",
        "undo-setting-foot",
        "restore-divider",
    ]
    .map(|name| {
        assert_eq!(open.text(name, "visible"), "true", "{name} is not visible");
        open.root
            .item_rect(name)
            .unwrap_or_else(|| panic!("the window draws no {name}"))
    })
}

/// Opens both pages of the prototype in a window `width` wide, in English and in the language
/// with the longest button, and hands `check` a name for the page and its parts.
fn on_each_page(width: &str, check: impl Fn(&str, [[f64; 4]; 4])) {
    for locale in ["en", "fr"] {
        for section in [SectionId::Application, SectionId::Rules] {
            let open = OpenWindow::builder().locale(locale).open();
            assert!(open.root.set_text("preferences", "fixedWidth", width));
            open.show(section);
            wait_until_still(open.root);
            let page = format!("{section:?} in {locale} at {width}");
            let all = parts(&open);
            let [_, _, foot, line] = all;
            assert!(foot[2] > 0.0, "{page}: the foot has no width");
            assert!(
                line[1] + line[3] <= foot[1] + 1.0 && (line[2] - foot[2]).abs() <= 1.0,
                "{page}: the line {line:?} does not stand over the foot {foot:?}"
            );
            check(&page, all);
        }
    }
}

/// The help starts the foot and the button ends it, on one line.
fn assert_one_line(page: &str, [help, button, foot, _]: [[f64; 4]; 4]) {
    assert!(
        (help[0] - foot[0]).abs() <= 1.0,
        "{page}: help {help:?}, foot {foot:?}"
    );
    assert!(
        (button[0] + button[2] - foot[0] - foot[2]).abs() <= 1.0,
        "{page}: button {button:?} is not at the end of the foot {foot:?}"
    );
    assert!(
        help[0] + help[2] <= button[0]
            && help[1] < button[1] + button[3]
            && button[1] < help[1] + help[3],
        "{page}: help {help:?} and button {button:?} share no line"
    );
}

crate::support::qt_tests! {
    fn restore_footer_is_one_line_in_a_wide_window() {
        on_each_page("1120", assert_one_line);
    }

    fn restore_footer_stacks_in_a_narrow_window_only_when_the_help_lacks_its_least_width() {
        on_each_page("430", |page, all| {
            let [help, button, foot, _] = all;
            assert!(
                foot[0] >= 0.0 && foot[0] + foot[2] <= 430.0,
                "{page}: the foot {foot:?} leaves the window"
            );
            let least = f64::from(DesignValues::metric(Measure::FootHelpMinWidth));
            let gap = f64::from(DesignValues::spacing(Spacing::RowCompact));
            if least + gap + button[2] <= foot[2] {
                assert_one_line(page, all);
            } else {
                assert!(
                    button[1] >= help[1] + help[3] && (button[0] - foot[0]).abs() <= 1.0,
                    "{page}: button {button:?} is not under the start of the help {help:?}"
                );
            }
        });
    }
}
