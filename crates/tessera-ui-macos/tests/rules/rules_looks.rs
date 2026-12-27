// SPDX-License-Identifier: GPL-3.0-or-later
//! The looks the tree declares on the Rules page are drawn: the effect of a rule in an accent-soft
//! pill, a pattern in a fixed-width pill on the field background, its type as a named symbol,
//! a rule that is off at the dimmed opacity, the verdict on an accent-soft box led by its target
//! symbol, and every icon button named.
//!
//! `harness = false`: the page is made of `NSView`s that only exist on the process main thread.
//! The window is made transparent and click-through before the run loop draws it. Needs a macOS
//! session with a window server.
//!
//! What this does not prove: the lengths of the rows, the tester and the verdict, which the core
//! solves for each library.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{Language, placed, settle};
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use block2::StackBlock;
    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAccessibility, NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua,
        NSAppearanceNameDarkAqua, NSApplication, NSApplicationActivationPolicy, NSBox, NSButton,
        NSCellImagePosition, NSColor, NSColorSpace, NSImageView, NSStackView, NSTextField, NSView,
        NSWindow,
    };
    use objc2_foundation::NSSize;
    use tessera_settings::FloatingBundle;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{
        OpenWindows, PreferencesChange, PreferencesModel, WorkspaceAssignmentRow,
    };
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::names::{Color, ColorSpec};
    use tessera_ui::{ActionBus, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_macos::peers::spec_color;

    /// The pattern of the rule written by hand: no editor wrote it, so it is drawn as code.
    const PATTERN: &str = "^Doc.*s$";
    /// What the English catalog says of a rule written as a regular expression.
    const REGEX_TAG: &str = "regular expression";

    /// Two floating rules, one of them on a pattern, and two area rules, the second one off.
    fn model(language: &Language) -> PreferencesModel {
        let mut model = language.model();
        model.floating.applications = vec![
            FloatingBundle {
                bundle_id: "firefox".to_owned(),
                window_titles: Vec::new(),
                enabled: true,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            },
            FloatingBundle {
                bundle_id: "preview".to_owned(),
                window_titles: vec![PATTERN.to_owned()],
                enabled: true,
                open_in_main: false,
                sticky: false,
                open_fullscreen: false,
                float_placement: None,
            },
        ];
        model.workspace_assignment_rows = [("slack", true), ("mail", false)]
            .into_iter()
            .map(|(id, enabled)| WorkspaceAssignmentRow {
                enabled,
                id: id.to_owned(),
                window_titles: Vec::new(),
                destination: tessera_core::rules::RuleDestination::named(
                    tessera_core::model::WorkspaceId::new(1),
                ),
            })
            .collect();
        model
    }

    fn present(adapter: &AppKitRuntimeAdapter) -> Retained<NSWindow> {
        adapter.activate_action(&preferences_page_action(SectionId::Rules));
        let app = NSApplication::sharedApplication(MainThreadMarker::new().expect("main"));
        let window = app
            .windows()
            .into_iter()
            .find(|window| window.isVisible())
            .expect("the preferences window is on screen");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        // SAFETY: a system appearance name.
        window.setAppearance(
            NSAppearance::appearanceNamed(unsafe { NSAppearanceNameAqua }).as_deref(),
        );
        let minimum = window.contentMinSize();
        window.setContentSize(NSSize::new(minimum.width, 800.0_f64.max(minimum.height)));
        window
    }

    fn all_under(view: &NSView, found: &mut Vec<Retained<NSView>>) {
        found.push(view.retain());
        for child in view.subviews() {
            all_under(&child, found);
        }
    }

    fn rgb(color: &NSColor, appearance: &NSAppearance) -> [u8; 3] {
        let rgb = Cell::new([0; 3]);
        appearance.performAsCurrentDrawingAppearance(&StackBlock::new(|| {
            let srgb = color
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("an sRGB color");
            let byte = |unit: f64| (unit * 255.0).round() as u8;
            rgb.set([
                byte(srgb.redComponent()),
                byte(srgb.greenComponent()),
                byte(srgb.blueComponent()),
            ]);
        }));
        rgb.get()
    }

    /// The sRGB bytes of `color` as the light appearance draws it.
    fn light_rgb(color: &NSColor) -> [u8; 3] {
        // SAFETY: a system appearance name.
        let aqua = NSAppearance::appearanceNamed(unsafe { NSAppearanceNameAqua })
            .expect("the light appearance");
        rgb(color, &aqua)
    }

    /// sRGB bytes the adapter draws for `spec` in the light appearance, resolved inside it: a
    /// mixed role blends the system colors of the scheme it is drawn in, so resolving outside
    /// any appearance would bake in the ambient scheme instead.
    fn bytes(spec: ColorSpec) -> [u8; 3] {
        // SAFETY: a system appearance name.
        let aqua = NSAppearance::appearanceNamed(unsafe { NSAppearanceNameAqua })
            .expect("the light appearance");
        let made = RefCell::new(None);
        aqua.performAsCurrentDrawingAppearance(&StackBlock::new(|| {
            *made.borrow_mut() = Some(spec_color(spec));
        }));
        light_rgb(made.borrow().as_ref().expect("a resolved color"))
    }

    /// The surface drawn behind `view`'s children: an `NSBox` among its own subviews.
    fn surface_of(view: &NSView) -> Option<Retained<NSBox>> {
        view.subviews()
            .iter()
            .find_map(|child| child.downcast::<NSBox>().ok())
    }

    /// The pill a label is drawn in: the stack that holds it and its surface.
    fn pill_of(label: &NSTextField) -> Option<(Retained<NSStackView>, Retained<NSBox>)> {
        // SAFETY: a plain getter of a view of the window, on the main thread.
        let stack = unsafe { label.superview() }?
            .downcast::<NSStackView>()
            .ok()?;
        let surface = surface_of(&stack)?;
        Some((stack, surface))
    }

    fn text(field: &NSTextField) -> String {
        field.stringValue().to_string()
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let language = Language::new("en");
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model(&language),
            Rc::new({
                let language = language.clone();
                move || model(&language)
            }),
            Rc::new(|| OpenWindows::Listed(vec![placed("Firefox", 1, 0), placed("Mail", 2, 0)])),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let window = present(&adapter);
        settle(&window);
        let content = window.contentView().expect("the window has content");
        let mut views = Vec::new();
        all_under(&content, &mut views);
        let drawn = DrawnValues::DEFAULT;
        let soft = bytes(drawn.light.accent_soft);
        let labels: Vec<Retained<NSTextField>> = views
            .iter()
            .filter(|view| !view.isHiddenOrHasHiddenAncestor())
            .filter_map(|view| view.retain().downcast::<NSTextField>().ok())
            .collect();
        let mut problems = Vec::new();

        // The pattern: fixed-width text in a pill of the code's radius on the field background.
        match labels.iter().find(|label| text(label) == PATTERN) {
            None => problems.push("no label shows the pattern".to_owned()),
            Some(label) => {
                let fixed = label.font().is_some_and(|font| font.isFixedPitch());
                if !fixed {
                    problems.push("the pattern is not in fixed-width text".to_owned());
                }
                match pill_of(label) {
                    None => problems.push("the pattern is in no pill".to_owned()),
                    Some((_, surface)) => {
                        if surface.cornerRadius() != f64::from(drawn.rules.code.radius) {
                            problems.push(format!(
                                "the code pill has radius {}, {} expected",
                                surface.cornerRadius(),
                                drawn.rules.code.radius
                            ));
                        }
                        let field = bytes(drawn.light.field);
                        if light_rgb(&surface.fillColor()) != field {
                            problems
                                .push("the code pill is not on the field background".to_owned());
                        }
                    }
                }
            }
        }

        // The effects: one accent-soft pill of the effect's radius on each of the four rows.
        let is_effect = |surface: &NSBox| {
            // A pill never rounds past half its height, so its radius is at most the one the
            // table declares; it is rounder than a control, which the verdict box is.
            surface.cornerRadius() <= f64::from(drawn.rules.effect.radius)
                && surface.cornerRadius() > f64::from(drawn.control_radius)
                && surface.borderWidth() == 0.0
                && light_rgb(&surface.fillColor()) == soft
        };
        let effects = labels
            .iter()
            .filter_map(|label| pill_of(label))
            .filter(|(_, surface)| is_effect(surface))
            .count();
        // The ink over that fill is the core's `accent_soft_ink`, not the raw accent.
        let ink = bytes(drawn.light.accent_soft_ink);
        let inked = labels
            .iter()
            .filter(|label| pill_of(label).is_some_and(|(_, surface)| is_effect(&surface)))
            .filter(|label| {
                label
                    .textColor()
                    .is_some_and(|color| light_rgb(&color) == ink)
            })
            .count();
        if inked != 4 {
            problems.push(format!(
                "{inked} effect pills in the soft accent ink, 4 expected"
            ));
        }
        if effects != 4 {
            problems.push(format!("{effects} accent-soft effect pills, 4 expected"));
        }

        // The type of the pattern: a system symbol, named "regular expression" on the image or
        // on the stack that holds it.
        let named = |view: &NSView| {
            view.accessibilityLabel()
                .is_some_and(|name| name.to_string() == REGEX_TAG)
        };
        let types = views
            .iter()
            .filter(|view| !view.isHiddenOrHasHiddenAncestor())
            .filter_map(|view| view.downcast_ref::<NSImageView>())
            .filter(|image| image.image().is_some())
            .filter(|image| {
                // SAFETY: a plain getter of a view of the window, on the main thread.
                named(image) || unsafe { image.superview() }.is_some_and(|holder| named(&holder))
            })
            .count();
        if types != 1 {
            problems.push(format!("{types} regular expression symbols, 1 expected"));
        }

        // The rule that is off: its words, and only they, at the dimmed opacity. (The system
        // draws its own scroll backdrops at an opacity of its own: they hold no text.)
        let texts_under = |view: &NSView| {
            let mut under = Vec::new();
            all_under(view, &mut under);
            under
                .iter()
                .filter_map(|view| view.downcast_ref::<NSTextField>().map(text))
                .collect::<Vec<_>>()
        };
        let dimmed: Vec<_> = views
            .iter()
            .filter(|view| (view.alphaValue() - drawn.dimmed_opacity).abs() < 1e-6)
            .map(|view| texts_under(view))
            .filter(|texts| !texts.is_empty())
            .collect();
        if dimmed.len() != 1 || !dimmed[0].iter().any(|text| text.contains("Mail")) {
            problems.push(format!(
                "the dimmed texts are {dimmed:?}, the words of the rule of Mail expected"
            ));
        }

        // The verdict: an accent-soft box with no outline, rounded as a control, led by the symbol
        // of its target.
        // SAFETY: a system appearance name.
        let dark = NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua })
            .expect("the dark appearance");
        let soft_boxes: Vec<_> = views
            .iter()
            .filter_map(|view| view.downcast_ref::<NSBox>())
            .filter(|surface| light_rgb(&surface.fillColor()) == soft)
            .map(|surface| {
                let mut under = Vec::new();
                all_under(surface, &mut under);
                let symbols = under
                    .iter()
                    .filter_map(|view| view.downcast_ref::<NSImageView>())
                    .map(|image| {
                        (
                            image.image().is_some(),
                            image
                                .contentTintColor()
                                .map(|color| (light_rgb(&color), rgb(&color, &dark))),
                        )
                    })
                    .collect::<Vec<_>>();
                (surface.borderWidth(), surface.cornerRadius(), symbols)
            })
            .collect();
        let control_radius = f64::from(drawn.control_radius);
        let verdict = soft_boxes.iter().any(|(border, radius, symbols)| {
            *border == 0.0
                && *radius == control_radius
                && symbols.iter().any(|(shown, tint)| {
                    *shown
                        && *tint
                            == Some((
                                bytes(ColorSpec::role(Color::Accent)),
                                rgb(&spec_color(ColorSpec::role(Color::Accent)), &dark),
                            ))
                })
        });
        if !verdict {
            problems.push(format!(
                "no accent-soft verdict box led by a symbol; accent-soft boxes (border, radius, \
                 symbols drawn): {soft_boxes:?}"
            ));
        }

        // An icon button draws its symbol alone and says what it does.
        let icons: Vec<_> = views
            .iter()
            .filter_map(|view| view.downcast_ref::<NSButton>())
            .filter(|button| button.imagePosition() == NSCellImagePosition::ImageOnly)
            .collect();
        // Edit and remove on three rows (the pattern is not the editor's), remove on the fourth.
        if icons.len() < 7 {
            problems.push(format!("{} icon buttons, at least 7 expected", icons.len()));
        }
        for button in &icons {
            if button.image().is_none() {
                problems.push("an icon button draws no symbol".to_owned());
            }
            if button
                .accessibilityLabel()
                .is_none_or(|name| name.to_string().is_empty())
            {
                problems.push("an icon button has no name".to_owned());
            }
        }

        window.close();
        assert!(
            problems.is_empty(),
            "{} rules look problems:\n{}",
            problems.len(),
            problems.join("\n")
        );
        println!("test rules_looks ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
