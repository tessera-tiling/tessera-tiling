// SPDX-License-Identifier: GPL-3.0-or-later
//! The toast and the failure band of the preferences window: the toast pill has the fill and
//! the ink of the drawn values, the same in light and dark, with their width cap, shadow and
//! action, a screen reader hears it without the keyboard focus moving, and the failure band
//! draws the bar its node declares.
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread. The
//! windows are opened through the application's preferences action, made transparent and
//! click-through, and closed at the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{grant, placed, settle, spin_for};
    use tessera_ui::preferences::pages::notices::{
        Failure, TOAST_ACTION_LIFETIME, TOAST_LIFETIME, failure_band,
    };

    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use std::sync::Arc;

    use block2::StackBlock;
    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAccessibility, NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua,
        NSAppearanceNameDarkAqua, NSApplication, NSApplicationActivationPolicy, NSButton, NSColor,
        NSColorSpace, NSControl, NSPopUpButton, NSSwitch, NSTextField, NSView, NSWindow,
    };
    use objc2_foundation::NSSize;
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::PreferencesHost;
    use tessera_ui::UnsupportedOpener;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{
        ChangeFailure, OpenWindows, PreferencesChange, PreferencesModel, WorkspaceLayoutRow,
    };
    use tessera_ui::toolkit::component::{Level, NodeKind, TextRef, Tree, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::names::{ColorSpec, Measure};
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_macos::peers::AppKitFactory;
    use tessera_ui_tables::macos::AppKitTable;

    const DRAWN: DrawnValues = DrawnValues::DEFAULT;

    /// An adapter whose session lists three windows, moves none and refuses a write while
    /// `refuse` is set. A write it accepts is kept: the model it answers with then differs.
    fn session(refuse: Rc<Cell<bool>>) -> AppKitRuntimeAdapter {
        let adapter = AppKitRuntimeAdapter::new();
        grant(&adapter);
        let kept = Rc::new(Cell::new(false));
        let kept_in_model = Rc::clone(&kept);
        let model = move || {
            let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
            model.general.window_margins = kept_in_model.get();
            model.monitor_move_targets = vec![(1, "DP-1".into()), (2, "HDMI-1".into())];
            model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()];
            model.workspace_layout_rows = (0..3)
                .map(|workspace| WorkspaceLayoutRow {
                    workspace,
                    name: format!("{}", workspace + 1),
                    layout: LayoutId::Tall,
                })
                .collect();
            model
        };
        adapter.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| {
                let on = |app: &str, window, area, output| {
                    let mut row = placed(app, window, area);
                    if let Some(placement) = row.placement.as_mut() {
                        placement.output = Some(output);
                    }
                    row
                };
                OpenWindows::Listed(vec![
                    on("Firefox", 1, 0, 1),
                    on("Mail", 2, 0, 1),
                    on("Calc", 3, 1, 2),
                ])
            }),
            None,
            Rc::new(move |change| {
                if let PreferencesChange::SetWindowMargins(on) = change {
                    kept.set(on);
                }
                if refuse.get() {
                    return Err(ChangeFailure::NotSaved {
                        message: Localizer::with_locale("en")
                            .text("ui-feedback-not-saved-detail-hint"),
                        detail: "test".to_owned(),
                    });
                }
                Ok(())
            }),
        );
        adapter
    }

    fn find(view: &NSView, matches: &dyn Fn(&NSView) -> bool) -> Option<Retained<NSView>> {
        crate::common::find(view, matches)
    }

    fn label(view: &NSView, wanted: &str) -> Option<Retained<NSView>> {
        find(view, &|view| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|field| field.stringValue().to_string() == wanted)
        })
    }

    fn button(view: &NSView, wanted: &str) -> Option<Retained<NSView>> {
        find(view, &|view| {
            view.downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().to_string() == wanted)
        })
    }

    fn send(control: &NSControl) {
        let action = control.action().expect("the control has an action");
        // SAFETY: the action and target are the ones the page wired to this control.
        assert!(unsafe { control.sendAction_to(Some(action), control.target().as_deref()) });
    }

    fn present(adapter: &AppKitRuntimeAdapter, section: SectionId) -> Retained<NSWindow> {
        let window = crate::common::present_invisibly(
            adapter,
            MainThreadMarker::new().expect("the test owns the main thread"),
            section,
        );
        let minimum = window.contentMinSize();
        window.setContentSize(NSSize::new(minimum.width, 800.0_f64.max(minimum.height)));
        settle(&window);
        window
    }

    fn flip(window: &NSWindow) {
        let content = window.contentView().expect("the window has content");
        let switch = find(&content, &|view| view.downcast_ref::<NSSwitch>().is_some())
            .expect("the page has a switch");
        let switch = switch.downcast_ref::<NSSwitch>().expect("a switch");
        switch.setState(1 - switch.state());
        send(switch);
        settle(window);
    }

    /// The highest view above `notice` that is no wider than a toast may be: the pill.
    fn pill_of(notice: &NSView) -> Retained<NSView> {
        let widest = f64::from(AppKitTable.metric(Measure::ToastMaxWidth)) + 0.5;
        let mut pill = notice.retain();
        // SAFETY: reading the superview of a view of the window, on the main thread.
        while let Some(parent) = unsafe { pill.superview() } {
            if parent.frame().size.width > widest {
                break;
            }
            pill = parent;
        }
        pill
    }

    /// `spec` resolved in `appearance`: a mixed role blends the system colours of the scheme
    /// it is drawn in, so resolving outside any appearance would bake in the ambient one.
    fn resolved(spec: ColorSpec, appearance: &NSAppearance) -> Retained<NSColor> {
        let made = RefCell::new(None);
        appearance.performAsCurrentDrawingAppearance(&StackBlock::new(|| {
            *made.borrow_mut() = Some(tessera_ui_macos::peers::spec_color(spec));
        }));
        made.borrow().as_ref().expect("a resolved colour").retain()
    }

    /// The fill of the layer of `view` as 8-bit sRGB and its alpha in percent.
    fn fill(view: &NSView) -> ([u8; 3], u8) {
        let layer = view.layer().expect("the view draws in a layer");
        let color = layer.backgroundColor().expect("the layer has a fill");
        rgba(&NSColor::colorWithCGColor(&color).expect("an AppKit colour"))
    }

    /// `color` as 8-bit sRGB and its alpha in percent.
    fn rgba(color: &NSColor) -> ([u8; 3], u8) {
        let color = color
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("an sRGB colour");
        let byte = |unit: f64| (unit * 255.0).round() as u8;
        (
            [
                byte(color.redComponent()),
                byte(color.greenComponent()),
                byte(color.blueComponent()),
            ],
            (color.alphaComponent() * 100.0).round() as u8,
        )
    }

    /// The contrast that `child` paints on the ground of its frame, read from the pixels of `pill`.
    fn painted_contrast(pill: &NSView, child: &NSView) -> f64 {
        let bounds = pill.bounds();
        let bitmap = pill
            .bitmapImageRepForCachingDisplayInRect(bounds)
            .expect("a bitmap for the pill");
        pill.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
        let scale = bitmap.pixelsWide() as f64 / bounds.size.width;
        let frame = pill.convertRect_fromView(child.bounds(), Some(child));
        let top = if pill.isFlipped() {
            frame.origin.y
        } else {
            bounds.size.height - frame.origin.y - frame.size.height
        };
        let pixel = |x: f64, y: f64| {
            let color = bitmap
                .colorAtX_y((x * scale) as isize, (y * scale) as isize)
                .expect("a pixel of the pill");
            rgba(&color).0.map(f64::from)
        };
        // The middle of the top edge is clear of the text.
        let ground = pixel(frame.origin.x + frame.size.width / 2.0, top + 1.0);
        let mut best = 1.0_f64;
        for y in 0..(frame.size.height * scale) as usize {
            for x in 0..(frame.size.width * scale) as usize {
                let ink = pixel(frame.origin.x + x as f64 / scale, top + y as f64 / scale);
                best = best.max(tessera_ui::wcag::contrast_ratio(ink, ground));
            }
        }
        best
    }

    /// The text of the toast and the word on its button are legible as painted, in the light and
    /// in the dark appearance and on the fill of a failure (WCAG AA for text, 4.5:1).
    fn the_toast_and_its_undo_are_legible_in_both_appearances() {
        let app = NSApplication::sharedApplication(MainThreadMarker::new().expect("main thread"));
        let words = Localizer::with_locale("en");
        let original = app.appearance();
        // SAFETY: the appearance name statics are valid on macOS.
        let themes = unsafe { [NSAppearanceNameAqua, NSAppearanceNameDarkAqua] };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            for theme in themes {
                app.setAppearance(NSAppearance::appearanceNamed(theme).as_deref());
                for (section, refused, text) in [
                    (SectionId::Spacing, false, "ui-toast-undo"),
                    (SectionId::Application, true, "ui-feedback-not-saved-toast"),
                ] {
                    let adapter = session(Rc::new(Cell::new(refused)));
                    let window = present(&adapter, section);
                    flip(&window);
                    let content = window.contentView().expect("the window has content");
                    let text = words.text(text);
                    let shown = if refused {
                        label(&content, &text)
                    } else {
                        button(&content, &text)
                    }
                    .unwrap_or_else(|| panic!("no {text:?} in the toast"));
                    let pill = pill_of(&shown);
                    for child in pill.subviews() {
                        let ratio = painted_contrast(&pill, &child);
                        println!("{theme} {section:?} {child:?}: {ratio:.2}:1");
                        assert!(
                            ratio >= tessera_ui::wcag::AA_NORMAL_TEXT_RATIO,
                            "{theme} {section:?}: {child:?} has {ratio:.2}:1"
                        );
                    }
                    window.close();
                }
            }
        }));
        app.setAppearance(original.as_deref());
        if let Err(payload) = result {
            std::panic::resume_unwind(payload);
        }
    }

    /// A saved edit floats a pill no wider than the core's cap, filled and shadowed as the
    /// drawn values say; the reader hears it and the focus stays where it was.
    fn the_saved_toast_has_the_drawn_form_and_is_heard_without_taking_focus() {
        let adapter = session(Rc::default());
        let saved = Localizer::with_locale("en").text("ui-feedback-retry-saved");
        let window = present(&adapter, SectionId::Application);
        let held = window.firstResponder().map(|r| Retained::as_ptr(&r));
        crate::common::take_posted();
        flip(&window);
        let content = window.contentView().expect("the window has content");
        let notice = label(&content, &saved).expect("the saved edit floats the toast");
        let pill = pill_of(&notice);
        let cap = f64::from(AppKitTable.metric(Measure::ToastMaxWidth));
        assert!(pill.frame().size.width <= cap + 0.5, "wider than {cap}");
        let appearance = window.effectiveAppearance();
        let owed = resolved(DRAWN.light.toast.background, &appearance);
        assert_eq!(fill(&pill), rgba(&owed), "the fill of the drawn values");
        let field = notice.downcast_ref::<NSTextField>().expect("a label");
        // SAFETY: the localized text is nonempty and the range pointer may be null.
        let attributes = unsafe {
            field
                .attributedStringValue()
                .attributesAtIndex_effectiveRange(0, std::ptr::null_mut())
        };
        // SAFETY: AppKit defines this key as the foreground colour attribute.
        let ink = attributes
            .objectForKey(unsafe { objc2_app_kit::NSForegroundColorAttributeName })
            .and_then(|color| color.downcast::<NSColor>().ok())
            .or_else(|| field.textColor())
            .and_then(|color| color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()))
            .expect("the toast text has an sRGB colour");
        let byte = |color: &NSColor| {
            let color = color
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("an sRGB colour");
            [
                color.redComponent(),
                color.greenComponent(),
                color.blueComponent(),
            ]
            .map(|unit| (unit * 255.0).round() as u8)
        };
        assert_eq!(
            byte(&ink),
            byte(&resolved(DRAWN.light.toast.text, &appearance)),
            "the ink of the drawn values"
        );
        let layer = pill.layer().expect("the pill draws in a layer");
        let values = DRAWN.toast;
        assert_eq!(
            layer.shadowOpacity(),
            f32::from(values.shadow_alpha_percent) / 100.0
        );
        assert_eq!(
            layer.shadowOffset().height,
            -f64::from(values.shadow_offset_y)
        );
        assert_eq!(layer.shadowRadius(), f64::from(values.shadow_blur) / 2.0);
        let shadow = layer
            .shadowColor()
            .and_then(|color| NSColor::colorWithCGColor(&color))
            .and_then(|color| color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()))
            .expect("the pill casts an sRGB shadow");
        let byte = |unit: f64| (unit * 255.0).round() as u8;
        let owed = values.shadow_color;
        assert_eq!(
            [
                byte(shadow.redComponent()),
                byte(shadow.greenComponent()),
                byte(shadow.blueComponent()),
            ],
            [owed.0, owed.1, owed.2],
            "shadow colour"
        );
        // The toast is a live node the core declares: the realizer tells it, once.
        let posted = crate::common::take_posted();
        assert_eq!(
            posted
                .iter()
                .filter(|text| text.contains(saved.trim_end_matches('.')))
                .count(),
            1,
            "the reader must be told {saved:?} exactly once: {posted:?}"
        );
        assert_eq!(
            window.firstResponder().map(|r| Retained::as_ptr(&r)),
            held,
            "the toast moved the keyboard focus"
        );
        // The core's lifetime ends the toast: the timer asks the state to expire it.
        spin_for(TOAST_LIFETIME.as_secs_f64() + 0.5);
        assert!(
            label(&content, &saved).is_none(),
            "the toast is gone when its lifetime ends"
        );
        window.close();
    }

    /// The real control and its inverse both reach the saved model.
    fn the_appearance_page_floats_the_saved_toast() {
        let adapter = session(Rc::default());
        let window = present(&adapter, SectionId::Spacing);
        let content = window.contentView().unwrap();
        flip(&window);
        let undo = Localizer::with_locale("en").text("ui-toast-undo");
        let action = button(&content, &undo).expect("a confirmed setting offers Undo");
        let pill = pill_of(&action);
        assert!(pill.frame().size.width >= action.frame().size.width);
        send(action.downcast_ref::<NSButton>().unwrap());
        settle(&window);
        assert!(button(&content, &undo).is_none());
        window.close();
    }

    /// The Undo of a move toast leaves the keyboard focus where it was and Tab reaches it.
    fn the_undo_toast_keeps_the_focus_and_tab_reaches_undo() {
        let adapter = session(Rc::default());
        let window = present(&adapter, SectionId::Session);
        let content = window.contentView().expect("the window has content");
        let menu = find(&content, &|view| {
            view.downcast_ref::<NSPopUpButton>().is_some()
                && view
                    .accessibilityLabel()
                    .is_some_and(|label| label.to_string() == "Move Firefox to")
        })
        .expect("the Firefox row offers \"Move to…\"");
        let menu = menu.downcast_ref::<NSPopUpButton>().expect("a pop-up");
        let held = window.firstResponder().map(|r| Retained::as_ptr(&r));
        crate::common::take_posted();
        menu.selectItemAtIndex(0);
        send(menu);
        settle(&window);
        let undo = button(
            &content,
            &Localizer::with_locale("en").text("ui-areas-undo"),
        )
        .expect("the toast offers Undo");
        // The toast of the page floats over the pane, centred, and holds its Undo whole.
        let pill = pill_of(&undo);
        pill.layoutSubtreeIfNeeded();
        // SAFETY: reading the superview of a view of the window, on the main thread.
        let pane = unsafe { pill.superview() }.expect("the pill floats over a pane");
        let (pill_frame, pane_frame) = (pill.frame(), pane.bounds());
        let window_frame = pill.convertRect_toView(pill.bounds(), Some(&content));
        assert!(
            (window_frame.origin.x + window_frame.size.width / 2.0
                - content.bounds().size.width / 2.0)
                .abs()
                < 1.0,
            "the toast is not centred in the window: {window_frame:?} in {:?}",
            content.bounds()
        );
        assert!(
            (pill_frame.origin.x + pill_frame.size.width / 2.0 - pane_frame.size.width / 2.0).abs()
                < 1.0,
            "the toast is not centred: {pill_frame:?} in {pane_frame:?}"
        );
        assert!(
            pill_frame.size.height < pane_frame.size.height / 2.0
                && pill_frame.size.width <= pane_frame.size.width,
            "the toast does not float as a pill: {pill_frame:?} in {pane_frame:?}"
        );
        let radius = pill
            .layer()
            .expect("the pill draws in a layer")
            .cornerRadius();
        assert!(
            (radius - f64::from(DRAWN.toast.pill_radius).min(pill_frame.size.height / 2.0)).abs()
                < 0.01,
            "the ends of the pill are {radius} pt round in {pill_frame:?}: past half its height they turn elliptical"
        );
        let action_frame = undo.convertRect_toView(undo.bounds(), Some(&pane));
        assert!(
            action_frame.origin.x >= pill_frame.origin.x - 0.5
                && action_frame.origin.x + action_frame.size.width
                    <= pill_frame.origin.x + pill_frame.size.width + 0.5,
            "Undo is cut off by the pill: {action_frame:?} in {pill_frame:?}"
        );
        // The text and the action stand the gap of the core apart, and the action keeps the
        // padding after it that the core declares.
        let text = find(&pill, &|view| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|field| !field.isHidden() && !field.stringValue().is_empty())
        })
        .expect("the pill shows its text");
        // AppKit spaces a label by its alignment rect, which is inside its frame.
        let text_frame =
            text.alignmentRectForFrame(text.convertRect_toView(text.bounds(), Some(&pane)));
        assert!(
            action_frame.origin.x - (text_frame.origin.x + text_frame.size.width)
                >= f64::from(DRAWN.toast.gap) - 0.5,
            "the text and Undo are closer than the gap of {} pt: {text_frame:?} and {action_frame:?}",
            DRAWN.toast.gap
        );
        assert!(
            pill_frame.origin.x + pill_frame.size.width
                - (action_frame.origin.x + action_frame.size.width)
                >= f64::from(DRAWN.toast.padding_end) - 0.5,
            "Undo has less than {} pt of the pill after it: {action_frame:?} in {pill_frame:?}",
            DRAWN.toast.padding_end
        );
        let action = undo.downcast_ref::<NSButton>().expect("Undo is a button");
        assert!(!action.isBordered(), "Undo keeps the bezel");
        // SAFETY: the title is not empty, the range pointer may be null, and AppKit defines the key.
        let style = unsafe {
            action.attributedTitle().attribute_atIndex_effectiveRange(
                objc2_app_kit::NSParagraphStyleAttributeName,
                0,
                std::ptr::null_mut(),
            )
        }
        .and_then(|style| style.downcast::<objc2_app_kit::NSParagraphStyle>().ok())
        .expect("the title has a paragraph style");
        assert_eq!(
            style.alignment(),
            objc2_app_kit::NSTextAlignment::Center,
            "the label starts at the edge of Undo"
        );
        let layer = undo.layer().expect("Undo draws in a layer");
        // A layer rounds across and down apart: the radius stops at half the height.
        assert_eq!(
            layer.cornerRadius(),
            f64::from(DRAWN.toast.pill_radius).min(undo.frame().size.height / 2.0)
        );
        assert!(undo.frame().size.height >= f64::from(DRAWN.toast.action_min_height));
        let label = action.intrinsicContentSize().width;
        assert!(
            undo.frame().size.width
                >= label + 2.0 * f64::from(DRAWN.toast.action_padding_inline) - 0.5,
            "Undo has no room of {} pt around its label",
            DRAWN.toast.action_padding_inline
        );
        let posted = crate::common::take_posted();
        assert!(!posted.is_empty(), "the reader was not told of the move");
        assert_eq!(
            window.firstResponder().map(|r| Retained::as_ptr(&r)),
            held,
            "the toast moved the keyboard focus"
        );
        let app = NSApplication::sharedApplication(MainThreadMarker::new().expect("main thread"));
        if app.isFullKeyboardAccessEnabled() {
            window.recalculateKeyViewLoop();
            let mut at = window
                .firstResponder()
                .and_then(|responder| responder.downcast::<NSView>().ok())
                .unwrap_or_else(|| content.clone());
            let mut first = None;
            loop {
                // SAFETY: a plain getter of a view of the window, on the main thread.
                let Some(next) = (unsafe { at.nextValidKeyView() }) else {
                    panic!("Tab does not reach Undo: the key view loop ended");
                };
                if next == undo {
                    break;
                }
                assert_ne!(first.as_ref(), Some(&next), "Tab does not reach Undo");
                first.get_or_insert_with(|| next.clone());
                at = next;
            }
            window.selectKeyViewFollowingView(&at);
        } else {
            assert!(window.makeFirstResponder(Some(&undo)), "Undo refused focus");
        }
        let offered = || {
            let name = Localizer::with_locale("en").text("ui-areas-undo");
            button(&content, &name).is_some()
        };
        assert!(
            window
                .firstResponder()
                .and_then(|responder| responder.downcast::<NSView>().ok())
                .is_some_and(|view| view == undo),
            "the step of Tab does not give Undo the focus"
        );
        spin_for(TOAST_ACTION_LIFETIME.as_secs_f64() + 0.5);
        assert!(offered(), "the toast went while Undo had the focus");
        assert!(window.makeFirstResponder(None));
        spin_for(TOAST_ACTION_LIFETIME.as_secs_f64() + 0.5);
        assert!(!offered(), "the undo toast is gone when its lifetime ends");
        window.close();
    }

    /// The toast of a refused edit keeps the distance its node declares from the sides of the
    /// window, whatever the window's width: a long text wraps and never runs past the window.
    fn the_failure_toast_stays_inside_a_narrow_window() {
        let refuse = Rc::new(Cell::new(true));
        let adapter = session(Rc::clone(&refuse));
        let window = present(&adapter, SectionId::Application);
        let width = window.contentMinSize().width.max(1.0);
        window.setContentSize(NSSize::new(width, 800.0));
        flip(&window);
        let content = window.contentView().expect("the window has content");
        let text = Localizer::with_locale("en").text("ui-feedback-not-saved-toast");
        let notice = label(&content, &text).expect("the refused edit floats its toast");
        let mut pill = notice.retain();
        while pill.layer().is_none_or(|layer| layer.cornerRadius() == 0.0) {
            // SAFETY: reading the superview of a view of the window, on the main thread.
            pill = unsafe { pill.superview() }.expect("the toast has a pill");
        }
        // SAFETY: as above.
        let pane = unsafe { pill.superview() }.expect("the pill floats over a pane");
        let edge = f64::from(DRAWN.toast.edge_gap);
        let (frame, bounds) = (pill.frame(), pane.bounds());
        assert!(
            frame.origin.x >= edge - 0.5
                && frame.origin.x + frame.size.width <= bounds.size.width - edge + 0.5,
            "the toast {frame:?} is closer than {edge} pt to a side of {bounds:?}"
        );
        // The core's lifetime ends the toast: the timer asks the state to expire it.
        spin_for(TOAST_LIFETIME.as_secs_f64() + 0.5);
        assert!(
            label(&content, &text).is_none(),
            "the toast is gone when its lifetime ends"
        );
        window.close();
    }

    /// A refused edit shows the failure band without a side bar.
    fn the_failure_band_has_no_side_bar() {
        let refuse = Rc::new(Cell::new(true));
        let adapter = session(Rc::clone(&refuse));
        let window = present(&adapter, SectionId::Application);
        flip(&window);
        let content = window.contentView().expect("the window has content");
        let bar = find(&content, &|view| {
            view.layer()
                // SAFETY: the sublayers of a view's own layer, read on the main thread.
                .and_then(|layer| unsafe { layer.sublayers() })
                .is_some_and(|subs| {
                    subs.iter()
                        .any(|sub| sub.name().is_some_and(|n| n.to_string() == "bar"))
                })
        });
        assert!(bar.is_none(), "unexpected side bar");
        let retry = button(
            &content,
            &Localizer::with_locale("en").text("ui-feedback-retry"),
        )
        .expect("the failure band has a retry button");
        let native = retry.downcast_ref::<NSButton>().expect("retry is a button");
        assert!(
            native.isEnabled() && native.action().is_some() && native.target().is_some(),
            "retry is enabled and wired"
        );
        let cell = native.cell().expect("retry has an accessibility cell");
        assert!(
            cell.isAccessibilityElement(),
            "retry is exposed to accessibility"
        );
        assert_eq!(
            cell.accessibilityRole()
                .map(|role| role.to_string())
                .as_deref(),
            Some("AXButton")
        );
        assert_eq!(
            cell.accessibilityTitle().map(|title| title.to_string()),
            Some(native.title().to_string())
        );
        let layer = native.layer().expect("retry has a drawn face");
        // SAFETY: both names are immutable AppKit appearance constants.
        for (name, scheme) in unsafe {
            [
                (NSAppearanceNameAqua, &DRAWN.light),
                (NSAppearanceNameDarkAqua, &DRAWN.dark),
            ]
        } {
            let appearance = NSAppearance::appearanceNamed(name).expect("a named appearance");
            native.setAppearance(Some(&appearance));
            let face = scheme.button_face;
            let expected = |spec| {
                let color = Cell::new(([0; 3], 0));
                appearance.performAsCurrentDrawingAppearance(&StackBlock::new(|| {
                    color.set(rgba(&tessera_ui_macos::peers::spec_color(spec)));
                }));
                color.get()
            };
            assert_eq!(
                fill(&retry),
                expected(face.fill),
                "retry face fill in {name}"
            );
            assert_eq!(
                layer.borderWidth(),
                face.border_width,
                "retry face border in {name}"
            );
            let border = layer
                .borderColor()
                .and_then(|color| NSColor::colorWithCGColor(&color))
                .expect("retry has a border color");
            assert_eq!(
                rgba(&border),
                expected(face.border),
                "retry face border color in {name}"
            );
            assert_eq!(
                layer.cornerRadius(),
                f64::from(DRAWN.control_radius),
                "retry face radius in {name}"
            );
        }
        window.close();
    }

    /// A failure note is red. The title of a band has the normal ink, and the lines under it are
    /// muted: the core declares the ink of each, the library maps it to the system colour.
    fn a_failure_note_is_red_and_the_text_of_a_band_is_not() {
        let mtm = MainThreadMarker::new().expect("the test owns the main thread");
        let localizer = Localizer::with_locale("en");
        let root = NodeId::root(Surface::Preferences);
        let note = TreeNode::new(root.child("refused"), NodeKind::Note)
            .with_level(Level::Failure)
            .with_text(TextRef::new(
                tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED_DETAIL_HINT,
            ));
        let failure = Failure {
            title: Some(TextRef::new(tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED)),
            lines: vec![TextRef::new(tessera_i18n::ids::UI_FEEDBACK_RETRY_SAVED)],
            retry: TextRef::new(tessera_i18n::ids::UI_FEEDBACK_RETRY),
        };
        let tree = Tree::new(
            TreeNode::new(root.clone(), NodeKind::Group)
                .with_child(note)
                .with_child(failure_band(&root, &failure)),
        )
        .expect("a note and a band under the root");
        let mut realizer = Realizer::new(AppKitFactory::new(
            mtm,
            Arc::new(UnsupportedOpener),
            Rc::new(|_| {}),
        ));
        realizer
            .realize(&tree, &DRAWN, &localizer, Placement::Containers)
            .expect("containers need no frame");
        let view = realizer
            .factory()
            .view_of(&root)
            .expect("the root has a peer");
        let ink = |id: &str| {
            let wanted = localizer.text(id);
            label(&view, &wanted)
                .and_then(|label| label.downcast_ref::<NSTextField>().map(|l| l.textColor()))
                .flatten()
                .unwrap_or_else(|| panic!("a coloured label shows {wanted}"))
        };
        // The failure ink is the drawn values' danger, which each appearance resolves to its own
        // value.
        // SAFETY: both are immutable AppKit string constants.
        let (aqua, dark_aqua) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
        for (name, dark, values) in [(aqua, false, &DRAWN.light), (dark_aqua, true, &DRAWN.dark)] {
            let appearance = NSAppearance::appearanceNamed(name).expect("a named appearance");
            let wanted = values.danger.role.srgb(dark);
            let color = ink("ui-feedback-not-saved-detail-hint");
            let got = Cell::new(([0; 3], 0));
            appearance.performAsCurrentDrawingAppearance(&StackBlock::new(|| {
                got.set(rgba(&color));
            }));
            assert_eq!(
                got.get(),
                (wanted, 100),
                "the failure note takes the drawn danger (dark: {dark})"
            );
        }
        assert_eq!(
            ink("ui-feedback-not-saved"),
            NSColor::labelColor(),
            "only the icon of a band has the colour of its level"
        );
        crate::common::assert_drawn_secondary_ink(
            &ink("ui-feedback-retry-saved"),
            "the line under the band's title",
        );
    }

    /// A retry that fails again says so through the reader's announcement, even though the
    /// band reads the same, and a retry that saves takes the band away without stranding
    /// the keyboard focus on the gone button.
    fn a_retry_says_what_it_did_even_when_the_band_reads_the_same() {
        let refuse = Rc::new(Cell::new(true));
        let adapter = session(Rc::clone(&refuse));
        let localizer = Localizer::with_locale("en");
        let retry_name = localizer.text("ui-feedback-retry");
        let failed = localizer.text("ui-feedback-retry-failed");
        let hint = localizer.text("ui-feedback-not-saved-detail-hint");
        let saved = localizer.text("ui-feedback-retry-saved");
        let window = present(&adapter, SectionId::Application);
        flip(&window);
        let content = window.contentView().expect("the window has content");
        assert!(
            label(&content, &hint).is_some(),
            "the refused edit shows the band"
        );
        let retry = button(&content, &retry_name).expect("the failure band has a retry button");
        let retry_ptr = Retained::as_ptr(&retry).cast::<()>();
        let held = window
            .firstResponder()
            .map(|r| Retained::as_ptr(&r).cast::<()>());
        crate::common::take_posted();
        send(retry.downcast_ref::<NSButton>().expect("retry is a button"));
        settle(&window);
        // The answer that fails again is announced, and only that: the same message floats
        // no new toast.
        let posted = crate::common::take_posted();
        assert_eq!(
            posted.len(),
            1,
            "the failed retry is the only new feedback: {posted:?}"
        );
        assert!(
            posted[0].contains(failed.trim_end_matches('.')),
            "a retry that fails again says so; heard {posted:?}"
        );
        assert!(label(&content, &hint).is_some(), "the band reads the same");
        assert!(
            button(&content, &retry_name).is_some(),
            "the retry button stands"
        );
        assert_eq!(
            window
                .firstResponder()
                .map(|r| Retained::as_ptr(&r).cast::<()>()),
            held,
            "the retry press preserves the keyboard focus"
        );
        // The answer that saves is announced and takes the band away; the focus leaves the
        // gone button.
        refuse.set(false);
        crate::common::take_posted();
        send(retry.downcast_ref::<NSButton>().expect("retry is a button"));
        settle(&window);
        let posted = crate::common::take_posted();
        assert!(
            posted
                .iter()
                .any(|text| text.contains(saved.trim_end_matches('.'))),
            "a retry that saves says so; heard {posted:?}"
        );
        assert!(
            button(&content, &retry_name).is_none(),
            "the saved retry takes the band away"
        );
        assert_ne!(
            window
                .firstResponder()
                .map(|r| Retained::as_ptr(&r).cast::<()>()),
            Some(retry_ptr),
            "the focus left the gone button"
        );
        window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let cases: [(&str, fn()); 8] = [
            (
                "a_retry_says_what_it_did_even_when_the_band_reads_the_same",
                a_retry_says_what_it_did_even_when_the_band_reads_the_same,
            ),
            (
                "the_saved_toast_has_the_drawn_form_and_is_heard_without_taking_focus",
                the_saved_toast_has_the_drawn_form_and_is_heard_without_taking_focus,
            ),
            (
                "the_appearance_page_floats_the_saved_toast",
                the_appearance_page_floats_the_saved_toast,
            ),
            (
                "the_toast_and_its_undo_are_legible_in_both_appearances",
                the_toast_and_its_undo_are_legible_in_both_appearances,
            ),
            (
                "the_undo_toast_keeps_the_focus_and_tab_reaches_undo",
                the_undo_toast_keeps_the_focus_and_tab_reaches_undo,
            ),
            (
                "the_failure_toast_stays_inside_a_narrow_window",
                the_failure_toast_stays_inside_a_narrow_window,
            ),
            (
                "the_failure_band_has_no_side_bar",
                the_failure_band_has_no_side_bar,
            ),
            (
                "a_failure_note_is_red_and_the_text_of_a_band_is_not",
                a_failure_note_is_red_and_the_text_of_a_band_is_not,
            ),
        ];
        for (name, run) in cases {
            objc2::rc::autoreleasepool(|_| run());
            println!("test {name} ... ok");
        }
        if !NSApplication::sharedApplication(mtm).isFullKeyboardAccessEnabled() {
            tessera_backend_test_support::live_session::unrun(
                "toast",
                "keyboard navigation",
                "the remaining toast assertions ran; Tab needs 1, have 0",
            );
        }
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
