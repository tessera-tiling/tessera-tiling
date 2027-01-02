// SPDX-License-Identifier: GPL-3.0-or-later
//! The inks of the window against the grounds it paints them on: the text of every page and the
//! state colours in the high-contrast schemes, and the icons of the sidebar in both schemes.

use crate::support;
use crate::support::colour::{composite, read_contrast};
use crate::support::fixtures::{OpenWindow, PinnedScheme, Probe, QmlProbe, wait_until_still};
use tessera_ui::accent::parse_hex_rgb;
use tessera_ui::preferences::navigation::SECTIONS;
use tessera_ui::toolkit::names::Color;
use tessera_ui::wcag::{contrast_ratio, minimum_contrast};
use tessera_ui_qt::platform::shim;

/// How far a painted channel may stand from the colour of the core: the core mixes the ink over
/// the window, and the sidebar can be a step away from it.
const TOLERANCE: f64 = 6.0;

/// White on black or black on white, as a high-contrast scheme publishes them. The scheme of the
/// guard comes back with it.
fn high_contrast(dark: bool) -> PinnedScheme {
    let scheme = PinnedScheme::new(dark);
    let (face, ink) = if dark { (0, 255) } else { (255, 0) };
    shim::set_window_background((face, face, face));
    shim::set_window_text((ink, ink, ink));
    support::settle();
    scheme
}

/// A line of the dump of the window.
struct Drawn<'a> {
    depth: usize,
    class: &'a str,
    name: &'a str,
    rect: [f64; 4],
    text: &'a str,
    ink: Option<[f64; 4]>,
    fill: Option<[f64; 4]>,
}

impl<'a> Drawn<'a> {
    fn of(line: &'a str) -> Self {
        let field: Vec<&str> = line.split('\t').collect();
        let colour = |at: usize| -> Option<[f64; 4]> {
            let channels: Vec<f64> = field[at]
                .split(',')
                .filter_map(|part| part.parse().ok())
                .collect();
            channels.try_into().ok()
        };
        Self {
            depth: field[0].parse().expect("a depth"),
            class: field[1].split("_QML").next().unwrap_or(field[1]),
            name: field[2],
            rect: [3, 4, 5, 6].map(|at| field[at].parse().expect("a number")),
            text: field[7],
            ink: colour(11),
            fill: colour(12),
        }
    }

    fn holds_the_middle_of(&self, other: &Self) -> bool {
        [0, 1].into_iter().all(|axis| {
            let middle = other.rect[axis] + other.rect[axis + 2] / 2.0;
            (self.rect[axis]..=self.rect[axis] + self.rect[axis + 2]).contains(&middle)
        })
    }
}

fn over([red, green, blue, alpha]: [f64; 4], under: [f64; 3]) -> [f64; 3] {
    let (ink, share) = ([red, green, blue], alpha / 255.0);
    std::array::from_fn(|at| ink[at] * share + under[at] * (1.0 - share))
}

/// The colour under line `at`: every face below its middle, in the order they are painted.
fn ground(lines: &[Drawn], at: usize) -> [f64; 3] {
    let mut seen = [0.0; 3];
    for (index, line) in lines[..at].iter().enumerate() {
        let Some(fill) = line.fill.filter(|_| line.holds_the_middle_of(&lines[at])) else {
            continue;
        };
        // A control tells the face of its background, which has a line of its own.
        let told_again = lines[index + 1..]
            .iter()
            .take_while(|below| below.depth > line.depth)
            .any(|below| below.depth == line.depth + 1 && below.fill == Some(fill));
        if !told_again {
            seen = over(fill, seen);
        }
    }
    seen
}

/// The texts of the window in `inks` that stand below `least` to one, and how many it has of each.
fn weak_texts(open: &OpenWindow, inks: &[[f64; 4]; 2], least: f64) -> ([usize; 2], Vec<String>) {
    let dump = open.root.tree_dump().expect("the window's tree");
    let lines: Vec<Drawn> = dump.lines().map(Drawn::of).collect();
    let (mut count, mut weak, mut button) = ([0; 2], Vec::new(), None);
    for (at, line) in lines.iter().enumerate() {
        if button.is_some_and(|depth| line.depth > depth) {
            continue;
        }
        // A button has inks and faces of its own.
        button = line.class.ends_with("Button").then_some(line.depth);
        let text = ["QQuickText", "QQuickLabel", "Label", "Heading"].contains(&line.class);
        let Some(ink) = line.ink.filter(|_| text && !line.text.trim().is_empty()) else {
            continue;
        };
        let Some(kind) = inks.iter().position(|known| *known == ink) else {
            continue;
        };
        count[kind] += 1;
        let ground = ground(&lines, at);
        let ratio = contrast_ratio(over(ink, ground), ground);
        if ratio < least {
            weak.push(format!(
                "{} {:?}: {ratio:.2}:1 on {ground:.0?}",
                line.name, line.text
            ));
        }
    }
    (count, weak)
}

/// `#rrggbb` or `#aarrggbb` as the dump tells a colour.
fn channels(css: &str) -> [f64; 4] {
    let [red, green, blue] = composite(&format!("#{}", &css[css.len() - 6..]), [0.0; 3]);
    let alpha = if css.len() == 9 {
        composite(&format!("#{}0000", &css[1..3]), [0.0; 3])[0]
    } else {
        255.0
    };
    [red, green, blue, alpha]
}

crate::support::qt_tests! {
    /// Red when a page puts its text or its secondary text on a ground that takes it below the
    /// ratio of the core.
    fn text_keeps_seven_to_one_on_its_ground_in_both_high_contrast_themes() {
        let least = minimum_contrast(Color::SecondaryText, true).expect("secondary text has a ratio");
        let probe = QmlProbe::write_file("TextInks.qml", r#"
            import QtQuick
            import app.tesseratiling.tessera
            Window {
                objectName: "text-inks"
                readonly property color body: Translation.colorText
                readonly property color secondary: Translation.colorSecondaryText
            }
        "#);
        let mut weak = Vec::new();
        for dark in [false, true] {
            let _scheme = high_contrast(dark);
            let inks = support::track(shim::load(&probe.url)).expect("the inks load");
            let inks = ["body", "secondary"].map(|ink| channels(&inks.text("text-inks", ink)));
            let open = OpenWindow::builder().locale("en").open();
            for section in open.state.pages().into_iter().map(|page| page.section) {
                open.show(section);
                wait_until_still(open.root);
                let (count, found) = weak_texts(&open, &inks, least);
                assert!(count.iter().all(|count| *count > 0), "{section:?}, dark {dark}: {count:?} texts");
                weak.extend(found.into_iter().map(|text| format!("{section:?}, dark {dark}: {text}")));
            }
        }
        assert!(weak.is_empty(), "below {least}:1:\n{}", weak.join("\n"));
    }

    /// Red when a failure or a warning cannot be read on the window or on a card.
    fn state_text_reads_on_its_ground_in_both_high_contrast_themes() {
        let probe = QmlProbe::write_file("StateInks.qml", r#"
            import QtQuick
            import app.tesseratiling.tessera
            Window {
                objectName: "state-inks"
                readonly property color window: Translation.colorWindowBackground
                readonly property color card: Translation.colorCard
                readonly property color failureOnWindow: Translation.stateText(Translation.colorDanger, window)
                readonly property color failureOnCard: Translation.stateText(Translation.colorDanger, card)
                readonly property color warningOnWindow: Translation.stateText(Translation.colorWarning, window)
                readonly property color warningOnCard: Translation.stateText(Translation.colorWarning, card)
            }
        "#);
        for dark in [false, true] {
            let _scheme = high_contrast(dark);
            let root = support::track(shim::load(&probe.url)).expect("the inks load");
            let read = |property: &str| root.text("state-inks", property);
            for (state, role) in [("failure", Color::Danger), ("warning", Color::Warning)] {
                let least = minimum_contrast(role, true).expect("a state has a ratio");
                for (place, ground) in [("Window", "window"), ("Card", "card")] {
                    let (ink, fill) = (read(&format!("{state}On{place}")), read(ground));
                    let ratio = read_contrast(&ink, &fill, [0.0; 3]);
                    assert!(ratio >= least, "{state} {ink} on the {ground} {fill}: {ratio:.2}:1, dark {dark}");
                }
            }
        }
    }

    /// Red when an icon of the sidebar is painted in another colour than the secondary text of the
    /// core, also when that colour has contrast enough.
    fn the_icons_of_the_sidebar_have_the_colour_of_secondary_text() {
        let share = f64::from(Color::SecondaryText.emphasis_percent().expect("a share of the text")) / 100.0;
        for dark in [false, true] {
            let _scheme = PinnedScheme::new(dark);
            let open = OpenWindow::builder().locale("en").open();
            let ground = composite(&open.text("sidebar", "color"), [0.0; 3]);
            for row in 0..SECTIONS.len() {
                let (title, icon) = (format!("section-{row}-title"), format!("section-{row}-icon"));
                if open.root.text_of(&icon, "visible").as_deref() != Some("true") {
                    continue;
                }
                open.painted_symbol(&icon);
                let text = composite(&open.text(&title, "color"), ground);
                let wanted = over([text[0], text[1], text[2], share * 255.0], ground);
                for ink in open.inks(&icon) {
                    let painted = parse_hex_rgb(&format!("#{ink}")).expect("a colour").map(f64::from);
                    let close = painted.iter().zip(wanted).all(|(found, wanted)| (found - wanted).abs() <= TOLERANCE);
                    assert!(close, "{icon}, dark {dark}: {painted:?} where secondary text is {wanted:.0?}");
                }
            }
        }
    }
}
