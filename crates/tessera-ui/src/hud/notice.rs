// SPDX-License-Identifier: GPL-3.0-or-later
use super::HudMessage;
use crate::preferences::layout_message;
use crate::toolkit::component::{TextArg, TextRef};
use crate::toolkit::tray::message_text;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;

/// A window of this process the session's window-control backend can move.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeWindow {
    /// The window id as the session's backend names it.
    pub id: u64,
    /// Size in device pixels the toolkit gives the surface.
    pub width: u32,
    pub height: u32,
}

/// How a HUD surface gets to the output that holds the focus.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HudPlacement {
    /// The session's window-control backend moves this window.
    WindowManager(NativeWindow),
    /// The surface places itself, on the area [`HudSurface::place_within`] hands it
    /// or by its own means.
    Surface,
    /// Nothing can place the surface in this session: it appears where the
    /// compositor puts it.
    Unsupported,
}

impl HudPlacement {
    /// The window the backend moves, when the placement is one.
    pub const fn window(self) -> Option<NativeWindow> {
        match self {
            Self::WindowManager(window) => Some(window),
            Self::Surface | Self::Unsupported => None,
        }
    }
}

/// What the tree of a notice is built from: the catalog text of each line, so a language
/// switch resolves the same tree again. A text that is already a finished string (an error, a
/// place the user named) is carried verbatim by [`TextRef::verbatim`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct NoticeRefs {
    /// The whole announcement on one line.
    pub summary: TextRef,
    /// A layout card's title; `None` where the title is the whole announcement.
    pub title: Option<TextRef>,
    pub detail: Option<TextRef>,
}

/// One rendered announcement, owned until the HUD shows it. [`HudNotice::new`]
/// takes the layout from the message itself, so no caller has to pass it. The
/// strings are the texts of `refs` rendered once, in the language of the
/// localizer the notice was built with; the tree is built from `refs`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HudNotice {
    /// The whole announcement on one line.
    pub text: String,
    /// A layout card's title, when it differs from `text`: the bare layout name.
    pub title: Option<String>,
    /// A layout card's second line.
    pub detail: Option<String>,
    pub layout: Option<LayoutId>,
    pub(crate) refs: NoticeRefs,
}

impl HudNotice {
    /// Renders `message` and keeps the layout it names.
    pub fn new(message: HudMessage<'_>, localizer: &Localizer) -> Self {
        let summary = message_text(message);
        Self {
            text: summary.resolve(localizer),
            title: None,
            detail: None,
            layout: message.layout(),
            refs: NoticeRefs {
                summary,
                title: None,
                detail: None,
            },
        }
    }

    /// The card a layout change shows: the layout name, then `place` (the area
    /// or monitor it applies to) and the count of `windows`, each when given.
    /// The one line a reader hears keeps the `Layout:` the thumbnail says to
    /// everyone else, so the name never reads as a bare phrase.
    pub fn layout_card(
        layout: LayoutId,
        place: Option<&str>,
        windows: Option<usize>,
        localizer: &Localizer,
    ) -> Self {
        let place = place.filter(|place| !place.trim().is_empty());
        let count = windows.map(|count| message_text(HudMessage::WindowCount(count)));
        let detail = match (place, count) {
            (Some(place), Some(count)) => Some(
                TextRef::new(HudMessage::CardDetail { place, windows: "" }.message())
                    .arg("place", TextArg::Data(place.to_owned()))
                    .arg("windows", TextArg::Text(count)),
            ),
            (Some(place), None) => Some(TextRef::verbatim(place)),
            (None, count) => count,
        };
        let summary = match &detail {
            Some(detail) => {
                TextRef::new(HudMessage::LayoutChangedIn { layout, detail: "" }.message())
                    .arg("name", TextArg::Text(TextRef::new(layout_message(layout))))
                    .arg("detail", TextArg::Text(detail.clone()))
            }
            None => message_text(HudMessage::LayoutChanged(layout)),
        };
        let title = TextRef::new(layout_message(layout));
        Self {
            text: summary.resolve(localizer),
            title: Some(title.resolve(localizer)),
            detail: detail.as_ref().map(|detail| detail.resolve(localizer)),
            layout: Some(layout),
            refs: NoticeRefs {
                summary,
                title: Some(title),
                detail,
            },
        }
    }

    /// This notice with `refusal`, the reason the system channel failed, under
    /// the card's second line and the whole line alike. It is a finished string
    /// in the language it was worded in, so it is carried verbatim.
    pub fn refused(&self, refusal: &str) -> Self {
        let text = format!("{}\n{refusal}", self.text);
        let detail = match &self.detail {
            Some(detail) => format!("{detail}\n{refusal}"),
            None => refusal.to_owned(),
        };
        Self {
            refs: NoticeRefs {
                // A plain notice's title is its whole line: keep it as it was.
                title: self
                    .refs
                    .title
                    .clone()
                    .or_else(|| Some(self.refs.summary.clone())),
                summary: TextRef::verbatim(text.clone()),
                detail: Some(TextRef::verbatim(detail.clone())),
            },
            title: self.title.clone().or_else(|| Some(self.text.clone())),
            text,
            detail: Some(detail),
            layout: self.layout,
        }
    }
}

/// A text that names no layout (an error, a warning): a finished string, carried verbatim.
impl From<String> for HudNotice {
    fn from(text: String) -> Self {
        Self {
            refs: NoticeRefs {
                summary: TextRef::verbatim(text.clone()),
                title: None,
                detail: None,
            },
            text,
            title: None,
            detail: None,
            layout: None,
        }
    }
}
