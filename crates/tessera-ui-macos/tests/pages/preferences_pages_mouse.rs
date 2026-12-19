// SPDX-License-Identifier: GPL-3.0-or-later
//! The Mouse page: its banner keeps the core weights and its buttons their natural width.
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread, which
//! libtest never gives a test. The window is opened through the application's own preferences
//! action, then made fully transparent and click-through before the run loop can draw it, so
//! it never shows in the logged-in session; it is closed at the end. Needs a macOS session with
//! a window server. Each case builds its own session; a name on the command line runs only the
//! cases it matches.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {

    use crate::common::settle;

    use crate::new_pages::*;

    use objc2_app_kit::{NSButton, NSView};

    use tessera_ui::preferences::navigation::SectionId;

    /// The native-tiling banner of the Mouse page: its title has the weight the core declares
    /// and its detail the (lighter) weight the core declares for it, not one bold block.
    fn the_tiling_banner_keeps_the_weights_the_core_declares(adapter: &Session) {
        use objc2_app_kit::{NSFont, NSTextField};
        use tessera_ui::preferences::pages::mouse;
        use tessera_ui::preferences::{BackendFacts, NATIVE_DRAG_TILING};
        use tessera_ui::toolkit::component::NodeKind;
        use tessera_ui::toolkit::id::{NodeId, Surface};
        use tessera_ui::view_model::PreferencesDraft;
        use tessera_ui_macos::profile::AppKitProfile;
        use tessera_ui_tables::macos::{font_size, font_weight_scale};

        // What the core declares for the two lines of the banner.
        let localizer = tessera_i18n::Localizer::with_locale("en");
        let mut draft = PreferencesDraft::for_locale("en");
        draft.model.preferences.debug.backend = Some(BackendFacts {
            id: "macos".to_owned(),
            experimental: false,
            capabilities: vec![(NATIVE_DRAG_TILING.to_owned(), "native")],
        });
        let page = draft
            .pages(&localizer)
            .into_iter()
            .find(|page| page.section == SectionId::Mouse)
            .expect("the Mouse section is offered");
        let content = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content");
        let tree = mouse::page::<AppKitProfile>(&content, &page, &draft.model.preferences)
            .expect("the page builds");
        let banner = tree
            .children
            .iter()
            .find(|node| node.kind == NodeKind::Banner)
            .expect("the page leads with the banner");
        let [title, detail] = banner.children[0].children.as_slice() else {
            panic!("the banner has a title and a detail");
        };
        assert_ne!(
            title.layout.weight, detail.layout.weight,
            "the core makes the title heavier than the detail"
        );

        adapter.state.native_tiling.set(true);
        adapter.switch_to("en");
        let window = present(adapter, SectionId::Mouse);
        settle(&window);
        let root = window.contentView().expect("the window has content");
        let face = |line: &tessera_ui::toolkit::component::TreeNode| {
            let text = line
                .text
                .as_ref()
                .expect("a line has text")
                .resolve(&localizer);
            let field = find(&root, &|view: &NSView| {
                view.downcast_ref::<NSTextField>()
                    .is_some_and(|field| field.stringValue().to_string() == text)
            })
            .unwrap_or_else(|| panic!("the banner shows no \"{text}\" line"));
            let field = field.downcast_ref::<NSTextField>().expect("a text field");
            let wanted = NSFont::systemFontOfSize_weight(
                font_size(line.layout.text.expect("the core sizes the line")),
                font_weight_scale(u32::from(line.layout.weight.css())),
            );
            (text, field.font(), wanted)
        };
        for line in [title, detail] {
            let (text, font, wanted) = face(line);
            assert_eq!(
                font.as_deref(),
                Some(&*wanted),
                "\"{text}\" is {font:?}, the core declares {:?}",
                line.layout.weight
            );
        }
        window.close();
    }

    /// Wide, where a stretched button shows: the button of the
    /// notification banner is as wide as their title asks.
    fn the_buttons_stay_natural_on_a_wide_window(adapter: &Session) {
        let section = SectionId::Application;
        let key = tessera_i18n::ids::UI_BUTTON_OPEN_NOTIFICATION_SETTINGS;
        adapter.state.access_band.set(true);
        adapter.switch_to("pt-BR");
        let window = present(adapter, section);
        window.setContentSize(objc2_foundation::NSSize::new(1100.0, 900.0));
        settle(&window);
        let root = window.contentView().expect("the window has content");
        let title = adapter.localizer().text(key);
        let button = find(&root, &|view: &NSView| {
            view.downcast_ref::<NSButton>()
                .is_some_and(|button| button.title().to_string() == title)
        })
        .unwrap_or_else(|| panic!("{section:?} has no \"{title}\" button"));
        let (natural, width) = (button.fittingSize().width, button.frame().size.width);
        assert!(
            width <= natural + 2.0,
            "\"{title}\" is {width} wide, its natural width is {natural}"
        );
        window.close();
    }

    pub fn main() {
        let cases: [Case; 2] = [
            (
                "the_tiling_banner_keeps_the_weights_the_core_declares",
                the_tiling_banner_keeps_the_weights_the_core_declares,
            ),
            (
                "the_buttons_stay_natural_on_a_wide_window",
                the_buttons_stay_natural_on_a_wide_window,
            ),
        ];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
