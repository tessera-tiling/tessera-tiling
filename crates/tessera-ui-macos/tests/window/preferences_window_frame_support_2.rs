// SPDX-License-Identifier: GPL-3.0-or-later

    /// Every switch under `view`, of whatever private subclass AppKit gives it.
    fn all_switches(view: &NSView, out: &mut Vec<Retained<NSView>>) {
        if view.downcast_ref::<NSSwitch>().is_some() {
            out.push(view.retain());
        }
        for child in view.subviews() {
            all_switches(&child, out);
        }
    }

    /// The text box under `view` whose placeholder is `placeholder`.
    fn field_with_placeholder(
        view: &NSView,
        placeholder: &str,
    ) -> Option<Retained<objc2_app_kit::NSTextField>> {
        if let Some(field) = view.downcast_ref::<objc2_app_kit::NSTextField>()
            && field
                .placeholderString()
                .is_some_and(|text| text.to_string() == placeholder)
        {
            return Some(field.retain());
        }
        view.subviews()
            .iter()
            .find_map(|child| field_with_placeholder(&child, placeholder))
    }

    /// The window open on the Session page in pt-BR, laid out.
    fn open_shell(session: &Session, app: &NSApplication) -> Retained<NSWindow> {
        session.switch_to("pt-BR");
        show(session, SectionId::Session);
        let window = visible_window(app);
        settle(&window);
        window
    }

    fn close(window: &NSWindow) {
        window.close();
        spin();
    }
