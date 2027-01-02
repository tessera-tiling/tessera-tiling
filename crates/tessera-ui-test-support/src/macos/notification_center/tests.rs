// SPDX-License-Identifier: GPL-3.0-or-later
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
