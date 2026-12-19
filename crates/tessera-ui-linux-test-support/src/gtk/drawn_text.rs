// SPDX-License-Identifier: GPL-3.0-or-later
//! How a label is drawn, read from what GTK hands to Pango: the weight and size of its text and
//! where its first line starts.

use gtk4::glib::translate::IntoGlib;
use gtk4::pango::{AttrType, Attribute};
use gtk4::prelude::*;

/// The attribute of `kind` that `label` sets on its whole text, if any.
fn whole(label: &gtk4::Label, kind: AttrType) -> Option<Attribute> {
    let length = u32::try_from(label.text().len()).unwrap_or(u32::MAX);
    label.attributes().and_then(|list| {
        list.attributes().into_iter().find(|attribute| {
            attribute.type_() == kind
                && attribute.start_index() == 0
                && attribute.end_index() >= length
        })
    })
}

/// The weight `label` is drawn in: its own weight attribute, else the weight its style gives it.
pub fn drawn_weight(label: &gtk4::Label) -> i32 {
    whole(label, AttrType::Weight)
        .and_then(|attribute| {
            attribute
                .downcast_ref::<gtk4::pango::AttrInt>()
                .map(|int| int.value())
        })
        .unwrap_or_else(|| {
            label
                .pango_context()
                .font_description()
                .map_or(gtk4::pango::Weight::Normal.into_glib(), |font| {
                    font.weight().into_glib()
                })
        })
}

/// The size `label` is drawn in, in Pango units: its own size attribute, else the size its
/// style gives it, scaled by its own scale attribute.
pub fn drawn_size(label: &gtk4::Label) -> i32 {
    let own = [AttrType::Size, AttrType::AbsoluteSize]
        .into_iter()
        .find_map(|kind| whole(label, kind))
        .and_then(|attribute| {
            attribute
                .downcast_ref::<gtk4::pango::AttrSize>()
                .map(|size| size.size())
        });
    let styled = || {
        label
            .pango_context()
            .font_description()
            .map_or(0, |font| font.size())
    };
    let scale = whole(label, AttrType::Scale)
        .and_then(|attribute| {
            attribute
                .downcast_ref::<gtk4::pango::AttrFloat>()
                .map(|scale| scale.value())
        })
        .unwrap_or(1.0);
    (f64::from(own.unwrap_or_else(styled)) * scale).round() as i32
}

/// Where the first line of `label` starts, in the coordinates of `root`.
pub fn text_start(label: &gtk4::Label, root: &gtk4::Widget) -> f64 {
    let room = f64::from(label.width());
    let text = f64::from(label.layout().pixel_size().0);
    let x = label
        .compute_point(root, &gtk4::graphene::Point::new(0.0, 0.0))
        .map_or(0.0, |point| f64::from(point.x()));
    x + (room - text).max(0.0) * f64::from(label.xalign())
}

/// The mapped labels under `root` that read `text`, in tree order.
pub fn mapped_labels(root: &gtk4::Widget, text: &str) -> Vec<gtk4::Label> {
    super::descendants(root)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
        .filter(|label| label.is_mapped() && label.text() == text)
        .collect()
}

/// The section headings of `section`, by their message ids: sections with a hint or an action
/// and sections with neither.
fn headings(section: tessera_ui::SectionId) -> &'static [&'static str] {
    match section {
        tessera_ui::SectionId::Rules => &[
            "ui-rules-area-title",
            "ui-rules-exceptions-title",
            "ui-rules-others-title",
        ],
        _ => &[
            "ui-about-hidden-title",
            "ui-about-health-title",
            "ui-section-debug-problems",
            "ui-section-debug-summary",
            "ui-section-about-help",
        ],
    }
}

/// The text of the Rules or About `page`, laid out and shown, reads as the page declares it:
/// every section heading in one bold weight and one size, whether or not its section has a hint
/// under the title or an action beside it. On Rules the title of the radio group starts where
/// its options start, in the weight of a section heading, and the key caps of the
/// order hint run on in the last line of its sentence when it has room; on About the descriptions share one size.
/// `what` names the case in the failure messages.
pub fn assert_section_text(page: &gtk4::Widget, section: tessera_ui::SectionId, what: &str) {
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let mut drawn = Vec::new();
    for id in headings(section) {
        let text = localizer.text(id);
        for heading in mapped_labels(page, &text) {
            drawn.push((text.clone(), drawn_weight(&heading), drawn_size(&heading)));
        }
    }
    assert!(
        drawn.len() >= 2,
        "{what}: the page shows its section headings, found {drawn:?}"
    );
    let bold = gtk4::pango::Weight::Semibold.into_glib();
    assert!(
        drawn.iter().all(|(_, weight, size)| *weight >= bold
            && *weight == drawn[0].1
            && *size == drawn[0].2),
        "{what}: every section heading reads in one bold weight and one size: {drawn:?}"
    );
    if matches!(section, tessera_ui::SectionId::Rules) {
        let legend = mapped_labels(page, &localizer.text("ui-label-floating-is-blacklist"))
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("{what}: the radio group shows its title"));
        assert_eq!(
            drawn_weight(&legend),
            drawn[0].1,
            "{what}: the radio group title reads in the weight of a section heading"
        );
        let group = legend
            .parent()
            .unwrap_or_else(|| panic!("{what}: the radio group holds its title"));
        let option = super::descendants(&group)
            .into_iter()
            .find(|widget| widget.is_mapped() && widget.is::<gtk4::CheckButton>())
            .unwrap_or_else(|| panic!("{what}: the radio group shows its options"));
        // The line of the option starts where its round control's own padding starts.
        let starts = option
            .parent()
            .unwrap_or_else(|| option.clone())
            .compute_point(page, &gtk4::graphene::Point::new(0.0, 0.0))
            .map_or(0.0, |point| f64::from(point.x()));
        let title = text_start(&legend, page);
        assert!(
            (title - starts).abs() <= 2.0,
            "{what}: the radio group title starts where its options start ({starts}), not at {title}"
        );
        let hint = localizer.text("ui-rules-area-hint");
        let sentence = super::descendants(page)
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
            .find(|label| label.is_mapped() && label.text().starts_with(hint.as_str()))
            .unwrap_or_else(|| panic!("{what}: the order hint shows its sentence"));
        let keys = super::descendants(page)
            .into_iter()
            .find(|widget| widget.is_mapped() && widget.widget_name() == "tessera-rules-order-keys")
            .unwrap_or_else(|| panic!("{what}: the order hint shows its key caps"));
        let top = |widget: &gtk4::Widget| {
            widget.compute_bounds(page).map_or((0.0, 0.0), |b| {
                (f64::from(b.y()), f64::from(b.y() + b.height()))
            })
        };
        let (_, sentence_bottom) = top(sentence.upcast_ref());
        let (keys_top, _) = top(&keys);
        // The keys are one phrase: they run on in the last line of the sentence when that line
        // has room for them, else they start the next line, as a word that does not fit would.
        let layout = sentence.layout();
        let last = layout
            .line_readonly(layout.line_count() - 1)
            .map_or(0, |line| line.pixel_extents().1.width());
        let flow = sentence
            .parent()
            .and_then(|slot| slot.parent())
            .and_downcast::<gtk4::FlowBox>();
        let gap = flow
            .as_ref()
            .map_or(0, |flow| i32::try_from(flow.column_spacing()).unwrap_or(0));
        // The line is the flow's, from where the sentence starts: a sentence shorter than the
        // flow leaves the rest of its one line to the keys.
        let line = flow
            .as_ref()
            .and_then(|flow| {
                let start = sentence.compute_point(flow, &gtk4::graphene::Point::new(0.0, 0.0))?;
                Some(flow.width() - start.x().round() as i32)
            })
            .unwrap_or_else(|| sentence.width());
        let room = last + gap + keys.width() <= line;
        assert_eq!(
            keys_top < sentence_bottom,
            room,
            "{what}: the key caps run on in the last line of the sentence when it has room \
             (room: {room}, keys top {keys_top}, sentence ends at {sentence_bottom})"
        );
    } else {
        let hint = super::descendants(page)
            .into_iter()
            .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
            .find(|label| label.is_mapped() && label.text().contains("--debug-info"))
            .unwrap_or_else(|| panic!("{what}: the hint of the hidden controls"));
        let note = [
            "ui-debug-snapshot-missing",
            "ui-debug-snapshot-collected",
            "ui-debug-snapshot-failed",
        ]
        .iter()
        .flat_map(|id| mapped_labels(page, &localizer.text(id)))
        .next()
        .unwrap_or_else(|| panic!("{what}: the note of the session snapshot"));
        assert_eq!(
            drawn_size(&hint),
            drawn_size(&note),
            "{what}: the descriptions of the page share one size"
        );
    }
}

/// The row titles of `section`, by their message ids: a plain row and the custom rows (a
/// shortcut row, a row with a stacked control) beside it.
fn row_titles(section: tessera_ui::SectionId) -> &'static [&'static str] {
    match section {
        tessera_ui::SectionId::Shortcuts => &["ui-command-cycle-layout", "ui-command-focus-main"],
        tessera_ui::SectionId::Mouse => &["ui-label-focus-follows-mouse", "ui-mouse-drag-modifier"],
        _ => &[
            "ui-label-initial-layout",
            "ui-label-restore-layouts-on-launch",
            "ui-label-window-resize-interval",
        ],
    }
}

/// Every row title of the Shortcuts, Mouse or Layouts `page`, laid out and shown, reads in the
/// size and weight the core declares for a row title (`ListRow`: body size, medium weight),
/// whatever kind of row holds it. `what` names the case in the failure messages.
pub fn assert_row_titles(page: &gtk4::Widget, section: tessera_ui::SectionId, what: &str) {
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let layout = tessera_ui::toolkit::layout::LayoutSpec::of(
        tessera_ui::toolkit::component::NodeKind::ListRow,
    );
    let share = layout
        .text
        .unwrap_or(tessera_ui::toolkit::names::Text::Body)
        .em_permille();
    let body = page.root().map_or(0, |root| {
        root.pango_context()
            .font_description()
            .map_or(0, |font| font.size())
    });
    let size = (f64::from(body) * f64::from(share) / 1000.0).round() as i32;
    let weight = i32::from(layout.weight.css());
    let mut drawn = Vec::new();
    for id in row_titles(section) {
        let text = localizer.text(id);
        let titles = mapped_labels(page, &text);
        assert!(
            !titles.is_empty(),
            "{what}: the page shows the row title {text:?}"
        );
        drawn.extend(
            titles
                .iter()
                .map(|title| (text.clone(), drawn_weight(title), drawn_size(title))),
        );
    }
    assert!(
        drawn.iter().all(|(_, w, s)| *w == weight && *s == size),
        "{what}: every row title reads in the row title weight {weight} and size {size}: {drawn:?}"
    );
}

/// The Accent color and "Show notices in" rows of the Application `page`, laid out and shown,
/// read as the rows beside them: each title once, in the row title size and weight, starting
/// where the title of the Language row starts; the colour swatch as wide as the core's
/// `SwatchWidth`, not the width of the value column. Returns what reads otherwise; empty when
/// the rows read right.
#[must_use]
pub fn accent_row_divergences(page: &gtk4::Widget) -> Vec<String> {
    use tessera_ui::toolkit::layout::TranslationTable as _;
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let language = localizer.text("ui-label-language");
    let reference = mapped_labels(page, &language)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("the page shows the row title {language:?}"));
    let expected = (drawn_weight(&reference), drawn_size(&reference));
    let start = text_start(&reference, page);
    let mut wrong = Vec::new();
    for id in ["ui-label-accent-color", "ui-label-notification-style"] {
        let text = localizer.text(id);
        let titles = mapped_labels(page, &text);
        if titles.len() != 1 {
            wrong.push(format!("{text:?} shown {} times, not once", titles.len()));
        }
        for title in &titles {
            let drawn = (drawn_weight(title), drawn_size(title));
            if drawn != expected {
                wrong.push(format!(
                    "{text:?} reads in weight and size {drawn:?}, not {expected:?}"
                ));
            }
            let at = text_start(title, page);
            if (at - start).abs() > 1.0 {
                wrong.push(format!("{text:?} starts at {at}, not at {start}"));
            }
        }
    }
    let swatch = super::descendants(page)
        .into_iter()
        .find(|widget| widget.is_mapped() && widget.is::<gtk4::ColorDialogButton>())
        .unwrap_or_else(|| panic!("the page shows the colour swatch"));
    let width =
        tessera_ui_tables::gtk::GnomeHig.metric(tessera_ui::toolkit::names::Measure::SwatchWidth);
    if u32::try_from(swatch.width()).ok() != Some(width) {
        wrong.push(format!(
            "the colour swatch is {} px wide, not the core's {width}",
            swatch.width()
        ));
    }
    wrong
}
