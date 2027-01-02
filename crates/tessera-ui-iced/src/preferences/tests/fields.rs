// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// The accent colour is a field that shows its whole code.
#[test]
fn the_accent_colour_is_a_field_as_wide_as_its_code() {
    let items = drawn_on(SectionId::Application);
    let accent = tessera_ui::preferences::edit::ControlId::AccentColor.id();
    let field = items
        .iter()
        .find(|item| {
            item.id.key("row") == Some(accent) && matches!(item.widget, Widget::Entry { .. })
        })
        .expect("the row of the accent colour has a field");
    let padding = iced::widget::text_input::DEFAULT_PADDING;
    let needs = super::super::measure::shaped("#dddddd", f32::INFINITY, surface_draw::BODY, false)
        .width
        + padding.left
        + padding.right;
    assert!(field.frame.2 as f32 >= needs, "{} < {needs}", field.frame.2);
}

/// A number the core shows as its box alone has no slider and no buttons beside it.
#[test]
fn a_number_without_a_knob_is_a_box_of_its_own_size() {
    let items = drawn_on(SectionId::Rules);
    let limit = items
        .iter()
        .find(|item| item.id.to_string().ends_with("small-windows/threshold"))
        .expect("the limit of small windows is drawn");
    assert!(
        matches!(limit.widget, Widget::Stepper { .. }),
        "{:?}",
        limit.widget
    );
    assert_eq!(limit.style.stepper_button, 0);
    assert_eq!(limit.frame.2, IcedTable.metric(Measure::NumberBoxWidth));
}

/// A code that is no colour is refused with the reason under its row, and the field keeps a
/// name and a value for a reader.
#[test]
fn a_refused_accent_colour_says_why() {
    let sink = Rc::new(RefCell::new(Vec::new()));
    // The field is off while the colour follows the system.
    let mut model = tessera_ui::view_model::UiModel::for_locale("en").preferences;
    model.general.accent_follow = false;
    let mut host = host_of(model, Rc::clone(&sink));
    host.open(SectionId::Application);
    host.resized(1120, 900);
    let accent = tessera_ui::preferences::edit::ControlId::AccentColor.id();
    let field = |items: &[Item]| {
        let mut fields = items
            .iter()
            .filter(|item| item.id.key("row") == Some(accent));
        fields
            .find(|item| matches!(item.widget, Widget::Entry { .. }))
            .expect("the row of the accent colour has a field")
            .clone()
    };
    let before = field(&sink.borrow());
    assert!(crate::a11y::focusable(&before));
    assert!(!before.semantics.name.is_empty());
    assert!(before.semantics.value.is_some() || cfg!(target_os = "linux"));
    host.event(UiEvent::Control {
        node: before.id,
        input: Edit::Text("no colour".to_owned()),
    });
    let reason = Localizer::with_locale("en").text("error-ui-accent-color-invalid");
    let items = sink.borrow();
    assert!(
        items
            .iter()
            .any(|item| item.semantics.name.contains(&reason)),
        "{reason:?} is not on the page"
    );
}
