// SPDX-License-Identifier: GPL-3.0-or-later
//! A UI provider emits open requests; the composition root owns the desktop handler.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Mutex;
use tessera_i18n::Localizer;
use tessera_ui::preferences::WindowSession;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::view_model::UiModel;
use tessera_ui::{OpenError, OpenRequest, OpenTarget, Opener};

#[derive(Default)]
struct Recording(Mutex<Vec<OpenRequest>>);

impl Opener for Recording {
    fn open(&self, request: OpenRequest) -> Result<(), OpenError> {
        self.0.lock().unwrap().push(request);
        Ok(())
    }
}

#[test]
fn the_window_opener_receives_open_requests() {
    let model = UiModel::for_locale("en").preferences;
    let window = NodeId::root(Surface::Preferences).child("window");
    let opener = Rc::new(Recording::default());
    let context = WindowSession::new(
        Rc::new(Localizer::with_locale("en")),
        Rc::new(|_| Ok(())),
        Rc::new(move || model.clone()),
        NoticesState::new(window.clone(), window.child("content"), false, false),
    )
    .with_opener(opener.clone());

    context
        .opener
        .open(OpenRequest {
            target: OpenTarget::Url(tessera_ui::preferences::LICENSE_URL.to_owned()),
        })
        .unwrap();
    context
        .opener
        .open(OpenRequest {
            target: OpenTarget::Folder(PathBuf::from("/tmp/layouts")),
        })
        .unwrap();

    assert_eq!(
        *opener.0.lock().unwrap(),
        [
            OpenRequest {
                target: OpenTarget::Url(tessera_ui::preferences::LICENSE_URL.to_owned()),
            },
            OpenRequest {
                target: OpenTarget::Folder(PathBuf::from("/tmp/layouts")),
            },
        ]
    );
}
