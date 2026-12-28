// SPDX-License-Identifier: GPL-3.0-or-later
//! The organization header of a page: its parts, the compact picker, where the head goes and the organization state.

use super::*;

/// The title bar strip with the organization switch and its state line, when the header has one.
pub(super) type HeaderParts = (
    Option<Retained<NSView>>,
    Option<(Toggle, Retained<NSTextField>)>,
);

/// The organization switch at the trailing end of the title bar, with its state line, for a
/// permission that is `missing` or not. Returns the strip that holds them, and the switch and
/// state the window keeps.
pub(super) fn organization_header(
    ctx: &controls::Context,
    localizer: &Localizer,
    model: &PreferencesModel,
    (compact, missing): (bool, bool),
    anchors: &mut Vec<(String, Retained<NSView>)>,
    mtm: MainThreadMarker,
) -> HeaderParts {
    let Some(header) = super::super::header_switch(localizer, model.tiling_enabled, missing) else {
        return (None, None);
    };
    let state = line_label(mtm, "", tessera_ui_tables::macos::font_size(Text::Caption));
    // The box holds the widest state; the text stands against the switch, not at the far end.
    state.setAlignment(crate::preferences::widgets::fold::alignment(
        mtm,
        layout::Align::End,
    ));
    let width = [
        (true, false, false),
        (false, false, false),
        (true, true, false),
        (true, false, true),
    ]
    .into_iter()
    .map(|(tiling, missing, unreadable)| {
        let line = super::super::organization_line(
            model.welcome.is_some(),
            tiling,
            missing,
            unreadable,
            model.permission_pane,
        );
        set_text(&state, &localizer.text(&line.text));
        state.fittingSize().width
    })
    .fold(0.0, f64::max);
    organization_state(
        &state,
        localizer,
        model.tiling_enabled,
        missing,
        model.window_lists_unreadable,
        model.welcome.is_some(),
        model.permission_pane,
    );
    let toggled = ctx.clone();
    let switch = toggle(mtm, header.on, move || {
        // The change of the control and its refusal are the core's: the header reads
        // the state its node carries, sends the neutral input, and shows nothing itself. What
        // the session confirmed comes back through the `SESSION_CHANGED_ACTION`, which owns the switch.
        let model = (toggled.snapshot_provider)();
        let spoken = toggled.spoken();
        let on = !header_switch(&spoken, model.tiling_enabled, false).is_some_and(|node| node.on);
        match change_for(ControlId::Tiling.id(), Edit::Toggle(on), &model, &spoken) {
            // The controller sends it, records the answer and floats the notice.
            Some(Ok(change)) => super::super::post(
                tessera_ui::preferences::window_controller::WindowInput::Submit(change),
            ),
            Some(Err(refusal)) => {
                controls::say(&toggled, &refusal.text(&spoken), true);
            }
            None => {}
        }
    });
    organization_switch(switch.view(), &header);
    use tessera_ui::preferences::PreferencesWindowPolicy;
    if let Some(message) =
        PreferencesWindowPolicy::allowed_organization_warning(missing, model.organization_warning())
    {
        switch.view().setEnabled(false);
        set_text(&state, &localizer.text(message));
    }
    switch.view().setControlSize(NSControlSize::Small);
    anchors.push((
        header.anchor.clone(),
        Retained::into_super(Retained::into_super(switch.view().retain())),
    ));
    // The compact title bar keeps the switch alone (`.master span{display:none}`); the
    // switch keeps its accessible name.
    let show_status = PreferencesWindowPolicy::show_organization_status(compact, false);
    state.setHidden(!show_status);
    let strip = titlebar_strip(&state, switch.view(), if show_status { width } else { 0.0 });
    (Some(strip), Some((switch, state)))
}

/// The section pop-up of the compact window.
pub(super) fn compact_picker(mtm: MainThreadMarker, compact: bool) -> Option<Popup> {
    compact.then(|| {
        popup(mtm, &[], None, || {
            super::super::pick_from_picker();
        })
    })
}

/// Places the section pop-up and the window heading under the title bar. Returns the heading
/// and the anchor the pages hang from.
pub(super) fn place_head(
    content: &Retained<NSView>,
    localizer: &Localizer,
    mtm: MainThreadMarker,
    picker: Option<&Popup>,
    page_weight: tessera_ui::toolkit::layout::Weight,
    margin: f64,
    caption_percent: u32,
) -> (Retained<NSTextField>, Anchor, Option<Retained<NSTextField>>) {
    let mut head_top = content.topAnchor();
    let mut picker_label = None;
    if let Some(picker) = picker {
        let name = localizer.text("ui-nav-section");
        // The caption stands over the pop-up, in the small secondary text of the band: the
        // size of the captions of the navigation.
        let label = secondary_label(mtm, &name);
        label.setFont(Some(&objc2_app_kit::NSFont::systemFontOfSize(
            tessera_ui_tables::macos::font_size_percent(caption_percent),
        )));
        set_accessibility_label(picker.view(), &name);
        let line = stack(
            mtm,
            Axis::Vertical,
            f64::from(AppKitTable.spacing(tessera_ui::toolkit::names::Spacing::NavBand)),
        );
        line.setAlignment(objc2_app_kit::NSLayoutAttribute::Width);
        line.addArrangedSubview(&label);
        line.addArrangedSubview(picker.view());
        // The compact pop-up uses the same core metric as the search box.
        picker
            .view()
            .heightAnchor()
            .constraintEqualToConstant(f64::from(
                AppKitTable.metric(tessera_ui::toolkit::names::Measure::SearchHeight),
            ))
            .setActive(true);
        // The pop-up takes the band's whole width, its caption flush with its left edge.
        picker
            .view()
            .widthAnchor()
            .constraintEqualToAnchor(&line.widthAnchor())
            .setActive(true);
        label
            .widthAnchor()
            .constraintEqualToAnchor(&line.widthAnchor())
            .setActive(true);
        label.setAlignment(crate::preferences::widgets::fold::alignment(
            mtm,
            layout::Align::Start,
        ));
        picker_label = Some(label);
        // The band is the sidebar's surface over the page, set apart by a line under it.
        let band = objc2_app_kit::NSBox::initWithFrame(
            objc2_app_kit::NSBox::alloc(mtm),
            objc2_core_foundation::CGRect::ZERO,
        );
        // The band is as tall: the pop-up of AppKit is shorter than the
        // select it holds, and the band would be shorter with it.
        band.heightAnchor()
            .constraintEqualToConstant(AppKitTable.compact_band_height())
            .setActive(true);
        crate::preferences::widgets::style_surface(
            &band,
            Some(&crate::peers::system_color(
                tessera_ui::toolkit::names::Color::Inset,
            )),
            None,
            None,
        );
        let band_pad = |name| f64::from(AppKitTable.spacing(name));
        crate::preferences::widgets::pad_content(
            &band,
            &line,
            band_pad(tessera_ui::toolkit::names::Spacing::RowPadH),
            band_pad(tessera_ui::toolkit::names::Spacing::ControlPadV),
        );
        place_inset(content, &band, &mut head_top, 0.0, (0.0, 0.0));
        let divider = objc2_app_kit::NSBox::initWithFrame(
            objc2_app_kit::NSBox::alloc(mtm),
            objc2_core_foundation::CGRect::ZERO,
        );
        divider.setBoxType(objc2_app_kit::NSBoxType::Separator);
        divider
            .heightAnchor()
            .constraintEqualToConstant(f64::from(
                AppKitTable.metric(tessera_ui::toolkit::names::Measure::Hairline),
            ))
            .setActive(true);
        place_inset(content, &divider, &mut head_top, 0.0, (0.0, 0.0));
    }
    // The window title already names the page, so the heading stays for VoiceOver (level 1)
    // with no opacity, under the page: `setHidden` would take it out of the accessibility
    // tree. The description is the first line of each page's own document.
    let mut title_top = head_top.clone();
    let head_title = heading_with_level(
        mtm,
        "",
        tessera_ui_tables::macos::font_size(Text::Title),
        1,
        page_weight,
    );
    head_title.setAlphaValue(0.0);
    place_inset(content, &head_title, &mut title_top, 0.0, (margin, margin));
    (head_title, head_top, picker_label)
}

/// Brings the organization switch to what the core declares: its state, its name, and while it
/// cannot be used the reason in its tooltip.
pub(in crate::preferences::window::imp) fn organization_switch(
    switch: &objc2_app_kit::NSSwitch,
    header: &crate::preferences::window::plan::HeaderSwitch,
) {
    set_toggled(switch, header.on);
    switch.setEnabled(header.enabled);
    set_accessibility_label(switch, &header.caption);
    let reason = header.reason.as_deref().map(NSString::from_str);
    switch.setToolTip(reason.as_deref());
}

/// The header's organization state: on or off, paused while the permission is `missing`, or the
/// warning that no other app's windows could be read (what to do is its tooltip, which VoiceOver also speaks).
pub(in crate::preferences::window::imp) fn organization_state(
    state: &NSTextField,
    texts: &Localizer,
    tiling: bool,
    missing: bool,
    unreadable: bool,
    waiting: bool,
    pane: tessera_ui::preferences::pages::permission::PermissionPane,
) {
    let line = super::super::organization_line(waiting, tiling, missing, unreadable, pane);
    set_text(state, &texts.text(&line.text));
    use tessera_ui::toolkit::{design_values::DesignValues, names::Color};
    let color = match DesignValues::organization_status_ink(line.warning) {
        Color::Warning => NSColor::systemOrangeColor(),
        _ => NSColor::secondaryLabelColor(),
    };
    state.setTextColor(Some(&color));
    let hint = line.hint.map(|id| NSString::from_str(&texts.text(&id)));
    state.setToolTip(hint.as_deref());
}
