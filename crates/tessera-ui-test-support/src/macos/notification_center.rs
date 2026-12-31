// SPDX-License-Identifier: GPL-3.0-or-later
//! The notices of the signed `app.tesseratiling.Smoke` bundle in the real Notification Center: what
//! the center holds, what it draws, and one press on a notice that the case names.
//!
//! Nothing here asks for a permission. Of a notice from another sender only the sender is read: it
//! is counted, never printed, pressed or removed. No call needs the main thread, but one notice is
//! read and pressed on one thread.

use std::ptr::NonNull;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2_app_kit::NSRunningApplication;
use objc2_application_services::{AXError, AXUIElement};
use objc2_core_foundation::{CFArray, CFRetained, CFString, CFType, CGSize};
use objc2_foundation::{NSArray, NSString};
use objc2_user_notifications::{UNNotification, UNUserNotificationCenter};

/// The only sender whose notices are read.
pub const BUNDLE: &str = "app.tesseratiling.Smoke";

/// The identifier of every notice that Tessera posts: a newer one replaces the older.
pub const NOTICE: &str = "tessera.notice";

/// What `read` takes from each delivered notice of the bundle of this process, `None` when the
/// center does not answer.
pub fn delivered<T: Send + 'static>(read: fn(&UNNotification) -> T) -> Option<Vec<T>> {
    let (tx, rx) = mpsc::channel();
    let on_notices = RcBlock::new(move |notices: NonNull<NSArray<UNNotification>>| {
        // SAFETY: the center passes a live array for the duration of the call.
        let notices = unsafe { notices.as_ref() };
        let _ = tx.send(notices.iter().map(|notice| read(&notice)).collect());
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .getDeliveredNotificationsWithCompletionHandler(&on_notices);
    rx.recv_timeout(Duration::from_secs(5)).ok()
}

/// The delivered notices of one bundle.
pub trait Notices {
    /// Their identifiers, `None` when the center does not answer.
    fn held(&self) -> Option<Vec<String>>;
    fn remove(&self, identifier: &str);
}

/// Notification Center, which shows a process only the notices of its own bundle.
pub struct System;

impl Notices for System {
    fn held(&self) -> Option<Vec<String>> {
        delivered(|notice| notice.request().identifier().to_string())
    }
    fn remove(&self, identifier: &str) {
        UNUserNotificationCenter::currentNotificationCenter()
            .removeDeliveredNotificationsWithIdentifiers(&NSArray::from_slice(&[
                &*NSString::from_str(identifier),
            ]));
    }
}

/// Removes the notice of the case when it ends, also by a panic: the test process ends before
/// Tessera's own timer.
pub struct Cleanup<N: Notices>(N);

impl<N: Notices> Cleanup<N> {
    /// Refuses a bundle that already holds notices: the case would replace or remove them.
    pub fn claim(center: N) -> Result<Self, String> {
        match center.held() {
            Some(held) if held.is_empty() => Ok(Self(center)),
            Some(held) => Err(format!(
                "UNRUN: this bundle already holds {} notices, which stay",
                held.len()
            )),
            None => Err("UNRUN: Notification Center does not answer".into()),
        }
    }
}

impl<N: Notices> Drop for Cleanup<N> {
    fn drop(&mut self) {
        self.0.remove(NOTICE);
        // The center removes it later, and the next case refuses a notice that is still there.
        let deadline = Instant::now() + Duration::from_secs(2);
        while (self.0.held()).is_some_and(|held| held.iter().any(|one| one == NOTICE)) {
            if Instant::now() >= deadline {
                eprintln!("the notice of this case is still in Notification Center");
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// One element that Notification Center draws, with the actions a person can run on it.
pub struct Drawn {
    element: CFRetained<AXUIElement>,
    pub role: String,
    pub subrole: String,
    /// Its title, description and value.
    pub words: [String; 3],
    pub size: Option<(f64, f64)>,
    pub actions: Vec<String>,
}

impl Drawn {
    pub fn says(&self, text: &str) -> bool {
        self.words.iter().any(|words| words.contains(text))
    }
}

impl std::fmt::Display for Drawn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self {
            role,
            subrole,
            words,
            size,
            actions,
            ..
        } = self;
        write!(f, "{role} {subrole} {words:?} {size:?} {actions:?}")
    }
}

// The bindings are used without their `AXValue` feature, and only this reader needs it.
unsafe extern "C-unwind" {
    fn AXValueGetValue(value: &CFType, kind: u32, out: NonNull<std::ffi::c_void>) -> u8;
}
/// `kAXValueCGSizeType` of `AXValue.h`.
const SIZE_KIND: u32 = 2;

/// The value of an attribute, or why macOS gives none.
fn ask(element: &AXUIElement, name: &str) -> Result<CFRetained<CFType>, AXError> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: `out` outlives the call.
    let code =
        unsafe { element.copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut out)) };
    // SAFETY: "Copy" rule: a value that is there comes with one retain count.
    let value = NonNull::new(out.cast_mut()).map(|value| unsafe { CFRetained::from_raw(value) });
    match code {
        AXError::Success => value.ok_or(AXError::NoValue),
        _ => Err(code),
    }
}

fn attribute(element: &AXUIElement, name: &str) -> Option<CFRetained<CFType>> {
    ask(element, name).ok()
}

fn members(array: CFRetained<CFArray>) -> Vec<CFRetained<CFType>> {
    // SAFETY: the arrays of the Accessibility API hold CF objects.
    let array = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(array) };
    array.iter().collect()
}

fn text(element: &AXUIElement, name: &str) -> String {
    attribute(element, name)
        .and_then(|value| value.downcast_ref::<CFString>().map(ToString::to_string))
        .unwrap_or_default()
}

fn elements(element: &AXUIElement, name: &str) -> Vec<CFRetained<AXUIElement>> {
    attribute(element, name)
        .and_then(|value| value.downcast::<CFArray>().ok())
        .map(members)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|member| member.downcast::<AXUIElement>().ok())
        .collect()
}

fn collect(element: CFRetained<AXUIElement>, drawn: &mut Vec<Drawn>) {
    let size = attribute(&element, "AXSize").and_then(|value| {
        let mut size = CGSize::default();
        // SAFETY: the value of `AXSize` is an `AXValue`; `size` has the layout that the kind names
        // and outlives the call.
        let read = unsafe { AXValueGetValue(&value, SIZE_KIND, NonNull::from(&mut size).cast()) };
        (read != 0).then_some((size.width, size.height))
    });
    let mut names: *const CFArray = std::ptr::null();
    // SAFETY: `names` outlives the call.
    let _ = unsafe { element.copy_action_names(NonNull::from(&mut names)) };
    let actions = NonNull::new(names.cast_mut())
        // SAFETY: "Copy" rule, as above.
        .map(|names| members(unsafe { CFRetained::from_raw(names) }))
        .unwrap_or_default()
        .iter()
        .filter_map(|name| name.downcast_ref::<CFString>().map(ToString::to_string))
        .collect();
    let children = elements(&element, "AXChildren");
    drawn.push(Drawn {
        role: text(&element, "AXRole"),
        subrole: text(&element, "AXSubrole"),
        words: ["AXTitle", "AXDescription", "AXValue"].map(|name| text(&element, name)),
        size,
        actions,
        element,
    });
    for child in children {
        collect(child, drawn);
    }
}

/// The subroles of one notice, or of the notices of one sender stacked together.
const NOTICES: [&str; 4] = [
    "AXNotificationCenterBanner",
    "AXNotificationCenterAlert",
    "AXNotificationCenterBannerStack",
    "AXNotificationCenterAlertStack",
];

/// What the search asks an element of Notification Center.
trait Node: Sized {
    fn subrole(&self) -> String;
    /// The stacking identifier, `None` when the answer is not text.
    fn sender(&self) -> Result<Option<String>, AXError>;
    fn children(&self) -> Vec<Self>;
    /// The element and everything in it, words included: only for a notice of [`BUNDLE`].
    fn read(&self) -> Vec<Drawn>;
}

impl Node for CFRetained<AXUIElement> {
    fn subrole(&self) -> String {
        text(self, "AXSubrole")
    }
    fn sender(&self) -> Result<Option<String>, AXError> {
        ask(self, "AXStackingIdentifier")
            .map(|value| value.downcast_ref::<CFString>().map(ToString::to_string))
    }
    fn children(&self) -> Vec<Self> {
        elements(self, "AXChildren")
    }
    fn read(&self) -> Vec<Drawn> {
        let mut drawn = Vec::new();
        collect(self.clone(), &mut drawn);
        drawn
    }
}

/// Who sent a notice, as far as macOS says.
#[derive(Debug, PartialEq)]
enum Sender {
    Ours,
    Other,
    /// macOS names no sender for the notice.
    Unnamed,
    /// The question failed. Holds the answer.
    Unread(String),
}

impl Sender {
    /// Only the exact name of [`BUNDLE`] is ours: the identifier of another application can hold
    /// that name too. macOS does not document this value, so anything else stays unread.
    fn of(answer: Result<Option<String>, AXError>) -> Self {
        match answer {
            Ok(Some(name)) if name == BUNDLE => Self::Ours,
            Ok(Some(name)) if !name.is_empty() => Self::Other,
            Ok(Some(_)) | Err(AXError::AttributeUnsupported | AXError::NoValue) => Self::Unnamed,
            Ok(None) => Self::Unread("an answer that is not text".into()),
            Err(code) => Self::Unread(format!("error {}", code.0)),
        }
    }
}

/// The sender of a notice. It is ours only when every notice inside it, as in a stack, is ours too.
fn attributed(notice: &impl Node) -> Sender {
    let sender = Sender::of(notice.sender());
    if sender != Sender::Ours {
        return sender;
    }
    notice
        .children()
        .iter()
        .find_map(stranger)
        .unwrap_or(Sender::Ours)
}

/// The sender of the first notice in `element` that is not ours.
fn stranger<E: Node>(element: &E) -> Option<Sender> {
    if NOTICES.contains(&element.subrole().as_str()) {
        let sender = Sender::of(element.sender());
        if sender != Sender::Ours {
            return Some(sender);
        }
    }
    element.children().iter().find_map(stranger)
}

/// What one look at the screen met.
#[derive(Default)]
struct Search {
    /// Every notice of [`BUNDLE`] that says the mark.
    marked: Vec<Vec<Drawn>>,
    /// Notices of [`BUNDLE`] with other words.
    unmarked: usize,
    /// Notices of other senders, left unread.
    others: usize,
    /// Notices without a sender, left unread.
    unnamed: usize,
    /// Why the sender of a notice is not known, when the question failed. It was left unread.
    unread: Option<String>,
}

/// Reads only the shape of the tree until a notice names this bundle as its sender.
fn search<E: Node>(element: &E, mark: &str, found: &mut Search) {
    if !NOTICES.contains(&element.subrole().as_str()) {
        for child in element.children() {
            search(&child, mark, found);
        }
        return;
    }
    match attributed(element) {
        Sender::Ours => {
            let drawn = element.read();
            if drawn.iter().any(|one| one.says(mark)) {
                found.marked.push(drawn);
            } else {
                found.unmarked += 1;
            }
        }
        Sender::Other => found.others += 1,
        Sender::Unnamed => found.unnamed += 1,
        Sender::Unread(why) => found.unread = Some(why),
    }
}

/// Only the windows of Notification Center are searched: its menu bar names files of the person.
fn on_screen(mark: &str) -> Search {
    let id = NSString::from_str("com.apple.notificationcenterui");
    let mut found = Search::default();
    for app in NSRunningApplication::runningApplicationsWithBundleIdentifier(&id) {
        // SAFETY: a valid pid.
        let root = unsafe { AXUIElement::new_application(app.processIdentifier()) };
        // SAFETY: a live element and a positive timeout.
        let _ = unsafe { root.set_messaging_timeout(1.0) };
        for window in elements(&root, "AXWindows") {
            search(&window, mark, &mut found);
        }
    }
    found
}

/// Whether macOS wrote in its log that a Focus mode held back a notice of this bundle just now. No
/// public call answers that without one more permission. An unknown answer is `false`.
fn held_back_by_focus() -> bool {
    std::process::Command::new("/usr/bin/log")
        .args(["show", "--last", "20s", "--info", "--style", "compact"])
        .args([
            "--predicate",
            &format!(
                "subsystem == \"com.apple.donotdisturb\" AND eventMessage CONTAINS \"{BUNDLE}\""
            ),
        ])
        .output()
        .is_ok_and(|out| {
            String::from_utf8_lossy(&out.stdout).contains("interruptionSuppression: delay_delivery")
        })
}

/// Why a notice, or its target, was not used.
#[derive(Debug)]
pub enum Unseen {
    /// A Focus mode is on, so macOS put the notice in the history without a banner.
    HeldByFocus,
    /// macOS names no sender for this many notices, so none of them was read.
    Unnamed(usize),
    /// The question for the sender of a notice failed, so it was not read. Holds the answer.
    Unread(String),
    /// The notice was there, and right before the press it was no longer the same.
    Changed,
    /// More than one notice, or more than one target in it, fits. Holds what was read.
    Ambiguous(String),
    /// No notice of [`BUNDLE`] says the mark. Holds how many other notices stood there.
    Absent(String),
    /// The notice is there without what the case looked for. Holds what was read.
    NoTarget(String),
}

impl std::fmt::Display for Unseen {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::HeldByFocus => f.write_str(
                "UNRUN: a Focus mode is on, so macOS put the notice in the history without a banner",
            ),
            Self::Unnamed(count) => write!(
                f,
                "UNRUN: macOS names no sender for {count} notices, so none of them was read"
            ),
            Self::Unread(why) => write!(
                f,
                "UNRUN: macOS did not say who sent a notice ({why}), so it was not read"
            ),
            Self::Changed => {
                f.write_str("UNRUN: the notice changed before the press, so nothing was pressed")
            }
            Self::Ambiguous(read) => write!(f, "more than one fits:\n{read}"),
            Self::Absent(read) => write!(f, "UNRUN: the notice was not seen, only {read}"),
            Self::NoTarget(read) => write!(f, "the notice does not have it:\n{read}"),
        }
    }
}

fn listed(drawn: &[Drawn]) -> String {
    let all: Vec<String> = drawn.iter().map(ToString::to_string).collect();
    all.join("\n")
}

impl Search {
    fn unseen(&self, held_back: impl Fn() -> bool) -> Unseen {
        match self.marked.as_slice() {
            [] if held_back() => Unseen::HeldByFocus,
            [] => match &self.unread {
                Some(why) => Unseen::Unread(why.clone()),
                None if self.unnamed > 0 => Unseen::Unnamed(self.unnamed),
                None => Unseen::Absent(format!(
                    "{} notices of this bundle with other words, {} of other senders",
                    self.unmarked, self.others
                )),
            },
            [one] => Unseen::NoTarget(listed(one)),
            more => Unseen::Ambiguous(
                more.iter()
                    .map(|one| listed(one))
                    .collect::<Vec<_>>()
                    .join("\n--\n"),
            ),
        }
    }
}

/// Waits up to `limit` for the first thing that `find` picks from the one notice of [`BUNDLE`] that
/// says `mark`. Give each notice its own words, so that no look can meet the one before.
pub fn look<T>(
    mark: &str,
    limit: Duration,
    find: impl Fn(&[Drawn]) -> Option<T>,
) -> Result<T, Unseen> {
    let deadline = Instant::now() + limit;
    loop {
        let found = on_screen(mark);
        if let [one] = found.marked.as_slice()
            && let Some(picked) = find(one)
        {
            return Ok(picked);
        }
        if Instant::now() >= deadline {
            return Err(found.unseen(held_back_by_focus));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Whether the notice shows the picture of a swap offer whole, 364 by 180 as Tessera sends it, and
/// not the compact cut of it. `None` while no image is drawn. A press on [`Press::Expand`] alone
/// does not prove that the notice grew.
pub fn whole_comparison(drawn: &[Drawn]) -> Option<bool> {
    let shapes: Vec<f64> = drawn
        .iter()
        .filter(|one| one.role == "AXImage")
        .filter_map(|one| one.size)
        // An image without a layout yet has no size.
        .filter(|&(width, height)| width > 0. && height > 0.)
        .map(|(width, height)| width / height)
        .collect();
    (!shapes.is_empty()).then(|| {
        shapes
            .iter()
            .any(|shape| (shape - 364. / 180.).abs() < 0.05)
    })
}

/// Whether the offer that says `mark` stays compact for a second after its first image. The icon of
/// the application can be that image, so one look could take a picture that is still to come for one
/// that only an expansion shows.
pub fn stays_compact(mark: &str, limit: Duration) -> Result<bool, Unseen> {
    let mut whole = look(mark, limit, whole_comparison)?;
    let until = Instant::now() + Duration::from_secs(1);
    while !whole && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
        whole = look(mark, limit, whole_comparison)?;
    }
    Ok(!whole)
}

/// What a case presses on a notice.
#[derive(Clone, Copy, Debug)]
pub enum Press<'a> {
    /// The notice itself, outside its buttons. A stack does not count: a press only opens it.
    Text,
    /// The button with exactly this label.
    Button(&'a str),
    /// The action of macOS that shows the whole notice.
    Expand,
}

/// The names of [`Press::Expand`] in the languages of the test Macs.
const EXPAND: [&str; 2] = ["show details", "mostrar detalhes"];

/// The name of an action as a person hears it. macOS writes a named action on several lines, the
/// first of them `Name:<name>`.
fn spoken(action: &str) -> &str {
    let first = action.lines().next().unwrap_or_default();
    first.strip_prefix("Name:").unwrap_or(first)
}

/// Every element of one notice that takes `press`, by index, with the action to run on it.
fn targets(drawn: &[Drawn], press: Press) -> Vec<(usize, String)> {
    let all = |wanted: &dyn Fn(&Drawn, &str) -> bool| -> Vec<(usize, String)> {
        drawn
            .iter()
            .enumerate()
            .flat_map(|(index, one)| one.actions.iter().map(move |action| (index, one, action)))
            .filter(|(_, one, action)| wanted(one, action))
            .map(|(index, _, action)| (index, action.clone()))
            .collect()
    };
    match press {
        Press::Text => {
            all(&|one, action| action == "AXPress" && NOTICES[..2].contains(&one.subrole.as_str()))
        }
        Press::Expand => all(&|_, action| EXPAND.contains(&spoken(action).to_lowercase().as_str())),
        Press::Button(label) => {
            // The notice can name the button as an action of its own and draw it too: that is one
            // button, and the named action needs no pointer over the notice.
            let named = all(&|_, action| spoken(action) == label);
            if !named.is_empty() {
                return named;
            }
            all(&|one, action| {
                action == "AXPress"
                    && one.role == "AXButton"
                    && one.words.iter().any(|words| words == label)
            })
        }
    }
}

/// The one target of `press` in a notice, with the action to run on it. Two candidates are refused.
fn target(
    drawn: &[Drawn],
    press: Press,
) -> Option<Result<(CFRetained<AXUIElement>, String), Unseen>> {
    match targets(drawn, press).as_slice() {
        [] => None,
        [(index, action)] => Some(Ok((drawn[*index].element.clone(), action.clone()))),
        more => Some(Err(Unseen::Ambiguous(format!(
            "{press:?} can be any of {more:?} in\n{}",
            listed(drawn)
        )))),
    }
}

/// The target of `press`, only while `notice` still is of [`BUNDLE`] and still says `mark`.
fn confirmed(
    notice: &impl Node,
    mark: &str,
    press: Press,
) -> Result<(CFRetained<AXUIElement>, String), Unseen> {
    if attributed(notice) != Sender::Ours {
        return Err(Unseen::Changed);
    }
    let drawn = notice.read();
    if !drawn.iter().any(|one| one.says(mark)) {
        return Err(Unseen::Changed);
    }
    target(&drawn, press).unwrap_or(Err(Unseen::Changed))
}

/// Presses the notice that says `mark`, once, and gives the answer of macOS: see [`ran`]. Right
/// before the press the notice is asked again for its sender, its words and the target.
pub fn press(mark: &str, press: Press, limit: Duration) -> Result<AXError, Unseen> {
    let notice = look(mark, limit, |drawn| {
        // The first element is the notice itself.
        Some(target(drawn, press)?.map(|_| drawn[0].element.clone()))
    })??;
    let (element, action) = confirmed(&notice, mark, press)?;
    // SAFETY: a live element and one of its own actions.
    Ok(unsafe { element.perform_action(&CFString::from_str(&action)) })
}

/// Whether macOS ran the action. `None`: it did not say, or the notice left before the press, so the
/// case needs another proof.
pub fn ran(code: AXError) -> Option<bool> {
    match code {
        AXError::Success => Some(true),
        AXError::CannotComplete | AXError::InvalidUIElement => None,
        _ => Some(false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(role: &str, subrole: &str, words: &str, actions: &[&str]) -> Drawn {
        Drawn {
            // SAFETY: a valid pid; the element is never asked anything.
            element: unsafe { AXUIElement::new_application(std::process::id().cast_signed()) },
            role: role.into(),
            subrole: subrole.into(),
            words: [String::new(), words.into(), String::new()],
            size: None,
            actions: actions.iter().map(|&action| action.to_owned()).collect(),
        }
    }

    #[test]
    fn a_press_takes_what_the_case_names_and_no_neighbour() {
        let group = |subrole: &str, actions: &[&str]| drawn("AXGroup", subrole, "check", actions);
        let button = |label: &str| drawn("AXButton", "", label, &["AXPress"]);
        let named = |label: &str| format!("Name:{label}\nTarget:0x0\nSelector:(null)");
        let (close, details, undo) = (named("Close"), named("Show Details"), named("Undo"));
        let at = |index: usize, action: &str| vec![(index, action.to_owned())];

        // The close button comes first and can be pressed too.
        let own = [close.as_str(), details.as_str(), "AXPress"];
        let notice = [
            button("Close"),
            button("Undo"),
            button("Undo all"),
            group(NOTICES[0], &own),
        ];
        assert_eq!(targets(&notice, Press::Text), at(3, "AXPress"));
        assert_eq!(targets(&notice, Press::Expand), at(3, &details));
        assert_eq!(targets(&notice, Press::Button("Undo")), at(1, "AXPress"));
        assert_eq!(targets(&notice, Press::Button("Und")), []);

        // A button that is named and drawn is one button.
        let both = [button("Undo"), group(NOTICES[1], &["AXPress", &undo])];
        assert_eq!(targets(&both, Press::Button("Undo")), at(1, &undo));

        // A stack opens at a press, and a notice without the action takes none.
        for silent in [
            group(NOTICES[2], &["AXPress"]),
            group(NOTICES[0], &own[..2]),
        ] {
            assert_eq!(targets(&[button("Close"), silent], Press::Text), []);
        }

        let two = || group(NOTICES[0], &["AXPress", &details]);
        let doubt = [two(), two(), button("Undo"), button("Undo")];
        for press in [Press::Text, Press::Expand, Press::Button("Undo")] {
            assert_eq!(targets(&doubt, press).len(), 2, "{press:?}");
        }
    }

    #[test]
    fn a_missing_picture_is_not_a_cut_one() {
        let image = |width, height| Drawn {
            size: Some((width, height)),
            ..drawn("AXImage", "", "", &[])
        };
        let words = || drawn("AXStaticText", "", "check", &[]);
        assert_eq!(whole_comparison(&[words()]), None);
        assert_eq!(whole_comparison(&[words(), image(0., 0.)]), None);
        assert_eq!(whole_comparison(&[words(), image(64., 64.)]), Some(false));
        assert_eq!(
            whole_comparison(&[image(64., 64.), image(728., 360.)]),
            Some(true)
        );
    }

    /// One element of a center without a screen. Clones share the count of reads.
    #[derive(Clone)]
    struct Fake {
        subrole: &'static str,
        sender: Result<Option<&'static str>, AXError>,
        words: &'static str,
        children: Vec<Self>,
        reads: std::rc::Rc<std::cell::Cell<usize>>,
    }

    const OURS: Result<Option<&str>, AXError> = Ok(Some(BUNDLE));

    impl Fake {
        fn notice(sender: Result<Option<&'static str>, AXError>, words: &'static str) -> Self {
            Self {
                subrole: NOTICES[0],
                sender,
                words,
                children: Vec::new(),
                reads: std::rc::Rc::default(),
            }
        }
        /// A stack of notices, whose own sender is ours.
        fn stack(children: Vec<Self>) -> Self {
            Self {
                subrole: NOTICES[2],
                children,
                ..Self::notice(OURS, "check")
            }
        }
    }

    impl Node for Fake {
        fn subrole(&self) -> String {
            self.subrole.into()
        }
        fn sender(&self) -> Result<Option<String>, AXError> {
            self.sender.map(|name| name.map(str::to_owned))
        }
        fn children(&self) -> Vec<Self> {
            self.children.clone()
        }
        fn read(&self) -> Vec<Drawn> {
            self.reads.set(self.reads.get() + 1);
            vec![drawn("AXGroup", self.subrole, self.words, &["AXPress"])]
        }
    }

    /// One look for "check" at a window with these notices.
    fn seen(notices: &[Fake]) -> Search {
        let window = Fake {
            subrole: "AXSystemDialog",
            children: notices.to_vec(),
            ..Fake::notice(Err(AXError::AttributeUnsupported), "")
        };
        let mut found = Search::default();
        search(&window, "check", &mut found);
        found
    }

    #[test]
    fn an_unknown_sender_keeps_its_reason_and_its_words() {
        let unseen = |sender| {
            let notice = Fake::notice(sender, "check");
            let unseen = seen(std::slice::from_ref(&notice)).unseen(|| false);
            assert_eq!(notice.reads.get(), 0, "{sender:?}");
            assert!(unseen.to_string().starts_with("UNRUN"), "{sender:?}");
            unseen
        };
        for nobody in [
            Err(AXError::AttributeUnsupported),
            Err(AXError::NoValue),
            Ok(Some("")),
        ] {
            assert!(matches!(unseen(nobody), Unseen::Unnamed(1)), "{nobody:?}");
        }
        for failed in [
            Err(AXError::CannotComplete),
            Err(AXError::InvalidUIElement),
            Err(AXError::Failure),
            Ok(None),
        ] {
            assert!(matches!(unseen(failed), Unseen::Unread(_)), "{failed:?}");
        }
    }

    #[test]
    fn only_a_notice_of_the_exact_bundle_is_read() {
        let strangers = [
            "com.example.other",
            "app.tesseratiling.SmokeNoGrant",
            "app.tesseratiling.Smoke.quiet",
            // The conversation of another application can have any name.
            "com.example.other;app.tesseratiling.Smoke",
        ]
        .map(|name| Fake::notice(Ok(Some(name)), "check"));
        let unnamed = Fake::notice(Err(AXError::AttributeUnsupported), "check");
        let ours = Fake::notice(OURS, "check");

        let mut all = strangers.to_vec();
        all.extend([unnamed.clone(), ours.clone()]);
        let found = seen(&all);
        assert_eq!((found.marked.len(), found.unmarked), (1, 0));
        assert_eq!((found.others, found.unnamed), (4, 1));
        assert_eq!(ours.reads.get(), 1);
        for unread in strangers.iter().chain([&unnamed]) {
            assert_eq!(unread.reads.get(), 0, "{:?}", unread.sender);
        }
    }

    #[test]
    fn a_stack_with_a_notice_of_unknown_sender_is_not_read() {
        let ours = || Fake::notice(OURS, "check");
        for stranger in [Ok(Some("com.example.other")), Err(AXError::NoValue)] {
            let mixed = Fake::stack(vec![ours(), Fake::notice(stranger, "check")]);
            assert!(seen(std::slice::from_ref(&mixed)).marked.is_empty());
            assert_eq!(mixed.reads.get(), 0, "{stranger:?}");
        }
        assert_eq!(seen(&[Fake::stack(vec![ours(), ours()])]).marked.len(), 1);
    }

    #[test]
    fn a_verified_notice_that_is_wrong_is_a_failure_and_not_unrun() {
        let ours = || Fake::notice(OURS, "check");
        let wrong = seen(&[ours()]).unseen(|| false);
        assert!(matches!(wrong, Unseen::NoTarget(_)), "{wrong}");
        assert!(!wrong.to_string().contains("UNRUN"), "{wrong}");
        let twice = seen(&[ours(), ours()]).unseen(|| false);
        assert!(matches!(twice, Unseen::Ambiguous(_)), "{twice}");
    }

    #[test]
    fn a_notice_that_changed_before_the_press_is_not_pressed() {
        let same = Fake::notice(OURS, "check");
        let (_, action) = confirmed(&same, "check", Press::Text).unwrap();
        assert_eq!(action, "AXPress");

        for sender in [
            Ok(Some("com.example.other")),
            Err(AXError::NoValue),
            Err(AXError::InvalidUIElement),
        ] {
            let changed = Fake::notice(sender, "check");
            let refused = confirmed(&changed, "check", Press::Text).err();
            assert!(matches!(refused, Some(Unseen::Changed)), "{sender:?}");
            assert_eq!(changed.reads.get(), 0, "{sender:?}");
        }
        let replaced = confirmed(&Fake::notice(OURS, "newer"), "check", Press::Text).err();
        assert!(matches!(replaced, Some(Unseen::Changed)));
        let without_it = confirmed(&same, "check", Press::Button("Undo")).err();
        assert!(matches!(without_it, Some(Unseen::Changed)));
    }

    #[test]
    fn a_press_counts_only_when_macos_says_that_it_ran() {
        assert_eq!(ran(AXError::Success), Some(true));
        for unsaid in [AXError::CannotComplete, AXError::InvalidUIElement] {
            assert_eq!(ran(unsaid), None, "{}", unsaid.0);
        }
        for refused in [AXError::ActionUnsupported, AXError::Failure] {
            assert_eq!(ran(refused), Some(false), "{}", refused.0);
        }
    }

    /// A center in memory; clones share its notices.
    #[derive(Clone, Default)]
    struct Memory(std::rc::Rc<std::cell::RefCell<Vec<String>>>);

    impl Memory {
        fn add(&self, identifier: &str) {
            self.0.borrow_mut().push(identifier.into());
        }
    }

    impl Notices for Memory {
        fn held(&self) -> Option<Vec<String>> {
            Some(self.0.borrow().clone())
        }
        fn remove(&self, identifier: &str) {
            self.0.borrow_mut().retain(|held| held != identifier);
        }
    }

    #[test]
    fn an_earlier_notice_of_the_bundle_stops_the_case_and_stays() {
        // The earlier notice can have the very identifier that Tessera posts under.
        for earlier in [NOTICE, "another.check"] {
            let center = Memory::default();
            center.add(earlier);
            let refused = Cleanup::claim(center.clone()).err();
            assert!(refused.is_some_and(|reason| reason.starts_with("UNRUN")));
            assert_eq!(center.held().unwrap(), [earlier]);
        }
    }

    #[test]
    fn a_case_that_panics_removes_its_own_notice_and_no_other() {
        let center = Memory::default();
        let shared = center.clone();
        let case = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _cleanup = Cleanup::claim(shared.clone()).unwrap();
            shared.add(NOTICE);
            shared.add("another.check");
            std::panic::resume_unwind(Box::new("the case failed"));
        }));
        assert!(case.is_err());
        assert_eq!(center.held().unwrap(), ["another.check"]);
    }
}
