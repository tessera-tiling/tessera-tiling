// SPDX-License-Identifier: GPL-3.0-or-later
use super::HudMessage;
use crate::preferences::layout_message;
use crate::toolkit::component::{Level, TextArg, TextRef};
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

/// What "Reorganize windows now" did; [`HudNotice::reorganized`] words it.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Reorganized {
    /// How many windows hold a tile now.
    pub tiled: usize,
    /// Whether a window had to move or return.
    pub moved: bool,
    /// The names of the windows that returned from a float for lack of space.
    pub returned: Vec<String>,
    /// The names of the windows that still float for lack of space.
    pub waiting: Vec<String>,
    /// The monitors whose layout cannot run: each name with the localized reason.
    pub blocked: Vec<(String, String)>,
}

/// A comparison picture is either a standard sample or geometry evaluated for the offer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HudPictureSource {
    BuiltIn(LayoutId),
    Evaluated {
        name: String,
        area: tessera_core::geometry::Rect,
        placements: Vec<tessera_core::layout::Placement>,
    },
}

/// One rendered announcement, owned until the HUD shows it. [`HudNotice::new`]
/// takes the layout from the message itself, so no caller has to pass it. The
/// strings are the texts of `refs` rendered once, in the language of the
/// localizer the notice was built with; the tree is built from `refs`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HudNotice {
    /// Use the card if posting would ask for permission.
    pub unasked: bool,
    /// The answer to a command that the user must see: the card shows it whatever the channel is,
    /// also in the presentation mode.
    pub always: bool,
    /// Primary button and optional second button; body activation is declared separately.
    pub actions: Option<(NoticeAction, Option<NoticeAction>)>,
    /// Whether activating the body is equivalent to the primary button.
    pub body_action: bool,
    /// Hold this notice for the action reading time even when it has no buttons.
    pub hold_longer: bool,
    /// The whole announcement on one line.
    pub text: String,
    /// A layout card's title, when it differs from `text`: the bare layout name.
    pub title: Option<String>,
    /// A layout card's second line.
    pub detail: Option<String>,
    pub layout: Option<LayoutId>,
    /// The current and proposed pictures in a swap offer.
    pub comparison: Option<(HudPictureSource, HudPictureSource)>,
    /// The applied sample for a native swap receipt.
    pub applied_picture: Option<HudPictureSource>,
    /// How bad the news is; the card shows a sign for a warning and for a failure.
    pub level: Level,
    pub(crate) refs: NoticeRefs,
}

/// A label and the session command it activates.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NoticeAction {
    pub label: TextRef,
    pub action: crate::tray::TrayAction,
}

impl From<&HudNotice> for HudNotice {
    fn from(notice: &HudNotice) -> Self {
        notice.clone()
    }
}

impl HudNotice {
    pub fn with_applied_picture(mut self, picture: HudPictureSource) -> Self {
        self.applied_picture = Some(picture);
        self
    }

    /// A notice that says `text`, the words of `summary`. Of several lines the first is the
    /// title of the card and the others are its text.
    fn worded(text: String, summary: TextRef) -> Self {
        let (title, detail) = text
            .split_once('\n')
            .map(|(title, detail)| (title.to_owned(), detail.to_owned()))
            .unzip();
        Self {
            refs: NoticeRefs {
                summary,
                title: title.clone().map(TextRef::verbatim),
                detail: detail.clone().map(TextRef::verbatim),
            },
            text,
            title,
            detail,
            layout: None,
            comparison: None,
            applied_picture: None,
            level: Level::Info,
            actions: None,
            body_action: true,
            hold_longer: false,
            unasked: false,
            always: false,
        }
    }

    /// A finished `text` that names no layout, carried verbatim: news of `level`.
    pub fn told(level: Level, text: impl Into<String>) -> Self {
        let text = text.into();
        let summary = TextRef::verbatim(text.clone());
        Self::worded(text, summary).with_level(level)
    }

    /// This notice as news of `level`.
    #[must_use]
    pub const fn with_level(mut self, level: Level) -> Self {
        self.level = level;
        self
    }

    /// Word both labels in the same language as this announcement.
    pub fn with_actions(
        mut self,
        first: NoticeAction,
        second: Option<NoticeAction>,
        localizer: &Localizer,
    ) -> Self {
        let word = |mut button: NoticeAction| {
            button.label = TextRef::verbatim(button.label.resolve(localizer));
            button
        };
        self.actions = Some((word(first), second.map(word)));
        self
    }

    /// Renders `message` and keeps the layout it names.
    pub fn new(message: HudMessage<'_>, localizer: &Localizer) -> Self {
        let summary = message_text(message);
        if let HudMessage::NewVersion { version, running } = message {
            use crate::preferences::updates::version_text;
            let title = version_text(tessera_i18n::ids::UI_NEW_VERSION_AVAILABLE, version);
            let detail = version_text(tessera_i18n::ids::HUD_NEW_VERSION, running);
            return Self {
                text: summary.resolve(localizer),
                title: Some(title.resolve(localizer)),
                detail: Some(detail.resolve(localizer)),
                actions: None,
                body_action: true,
                hold_longer: false,
                unasked: false,
                always: false,
                layout: None,
                comparison: None,
                applied_picture: None,
                level: message.level(),
                refs: NoticeRefs {
                    summary,
                    title: Some(title),
                    detail: Some(detail),
                },
            }
            .with_actions(
                NoticeAction {
                    label: TextRef::new(tessera_i18n::ids::UI_BUTTON_NEW_VERSION_NOTES),
                    action: crate::tray::TrayAction::NewVersionNotes(version.into()),
                },
                None,
                localizer,
            );
        }
        let notice = Self::worded(summary.resolve(localizer), summary);
        Self {
            layout: message.layout(),
            level: message.level(),
            always: false,
            unasked: matches!(
                message,
                HudMessage::TilingLeftOff | HudMessage::FirstArrangement { .. }
            ),
            ..notice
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
            comparison: None,
            applied_picture: None,
            level: Level::Info,
            actions: None,
            body_action: true,
            hold_longer: false,
            unasked: false,
            always: false,
            refs: NoticeRefs {
                summary,
                title: Some(title),
                detail,
            },
        }
    }

    /// The one card that answers "Reorganize windows now": what it arranged, then a line for
    /// the windows that returned, the ones without room and each monitor it could not arrange.
    pub fn reorganized(outcome: &Reorganized, localizer: &Localizer) -> Self {
        let first = if outcome.moved || !outcome.blocked.is_empty() {
            HudMessage::Reorganized(outcome.tiled)
        } else {
            HudMessage::ReorganizedNothing
        };
        let returned = outcome.returned.join(", ");
        let waiting = outcome.waiting.join(", ");
        let named = [
            HudMessage::ReorganizedReturned { windows: &returned },
            HudMessage::ReorganizedWaiting { windows: &waiting },
        ];
        let named = named
            .into_iter()
            .zip([&returned, &waiting])
            .filter(|(_, windows)| !windows.is_empty())
            .map(|(message, _)| message);
        let blocked = outcome
            .blocked
            .iter()
            .map(|(output, reason)| HudMessage::ReorganizedBlocked { output, reason });
        named
            .chain(blocked)
            .map(|message| message_text(message).resolve(localizer))
            .fold(Self::new(first, localizer), |notice, line| {
                notice.with_line(&line)
            })
            .with_level(if waiting.is_empty() && outcome.blocked.is_empty() {
                Level::Info
            } else {
                Level::Warning
            })
    }

    /// This notice with `line` (the reason the system channel failed, say) under
    /// the card's second line and the whole line alike. It is a finished string
    /// in the language it was worded in, so it is carried verbatim.
    pub fn with_line(&self, line: &str) -> Self {
        let text = format!("{}\n{line}", self.text);
        let detail = match &self.detail {
            Some(detail) => format!("{detail}\n{line}"),
            None => line.to_owned(),
        };
        Self {
            unasked: self.unasked,
            always: self.always,
            actions: self.actions.clone(),
            body_action: self.body_action,
            hold_longer: self.hold_longer,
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
            comparison: self.comparison.clone(),
            applied_picture: self.applied_picture.clone(),
            level: self.level,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreOutcome {
    Moved,
    Already,
    Empty,
}

impl HudNotice {
    pub fn restored(outcome: Option<RestoreOutcome>, localizer: &Localizer) -> Self {
        let key = match outcome {
            Some(RestoreOutcome::Moved) => HudMessage::WindowsRestored,
            Some(RestoreOutcome::Already) => HudMessage::WindowsAlready,
            Some(RestoreOutcome::Empty) => HudMessage::WindowsEmpty,
            None => HudMessage::WindowsUnavailable,
        };
        let notice = Self::new(key, localizer);
        notice.with_actions(
            NoticeAction {
                label: TextRef::new(tessera_i18n::ids::UI_ARRANGE_AGAIN),
                action: crate::tray::TrayAction::ArrangeAgain,
            },
            None,
            localizer,
        )
    }
}
