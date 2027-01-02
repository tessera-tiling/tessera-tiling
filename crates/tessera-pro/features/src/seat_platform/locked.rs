// SPDX-License-Identifier: Elastic-2.0
//! A locked Secret Service: what a read of it means, and how many prompts it opens.

use std::collections::HashSet;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};

use keyring_core::api::{Credential, CredentialApi};
use rstest::rstest;
use tessera_backend_test_support::assert_eq;

use super::secret_service::{Found, Service, native, reach};
use super::*;

/// What a service tells about the records of a locked collection.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Search {
    /// It names them (GNOME, KDE).
    Lists,
    /// It leaves them out, and asks to open a collection while none is open (KeePassXC).
    Hides,
}
use Search::{Hides, Lists};

/// Whether each access to a record needs a permission, which belongs to one connection (KeePassXC).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Access {
    Free,
    /// The user allows it for as long as the connection lives.
    Remembered,
    /// The user allows one read or write.
    Once,
}

/// A collection, open or not, and its records: an account and a secret each.
struct Collection {
    open: bool,
    records: Vec<(String, Vec<u8>)>,
}

/// A service, and the user who answers its prompts.
struct Desktop {
    search: Search,
    access: Access,
    /// Whether the first collection is the default one.
    default: bool,
    collections: Mutex<Vec<Collection>>,
    accepts: AtomicBool,
    prompts: AtomicUsize,
    /// How often the service started again.
    restarts: AtomicUsize,
}

impl Desktop {
    fn prompt(&self) -> Result<(), SeatStoreError> {
        self.prompts.fetch_add(1, Ordering::SeqCst);
        if self.accepts.load(Ordering::SeqCst) {
            Ok(())
        } else {
            Err(SeatStoreError::Locked)
        }
    }

    /// Opens the collection at `index`, or closes it, as another program does.
    fn set_open(&self, index: usize, open: bool) {
        self.collections.lock().unwrap()[index].open = open;
    }

    /// Another program adds a collection.
    fn add(&self, collection: (bool, usize)) {
        self.collections.lock().unwrap().push(holding(collection));
    }

    fn is_open(&self, index: usize) -> bool {
        self.collections.lock().unwrap()[index].open
    }

    fn unlock(&self, index: usize) -> Result<(), SeatStoreError> {
        if !self.is_open(index) {
            self.prompt()?;
            self.set_open(index, true);
        }
        Ok(())
    }
}

/// One connection to a desktop, with the records it may use.
struct Connection {
    desktop: Arc<Desktop>,
    allowed: Mutex<HashSet<String>>,
    /// The session: the start of the service that knows it, and how many collections its first
    /// look found. No later look sees more, as KeePassXC tells nobody.
    session: Mutex<Option<(usize, usize)>>,
}

impl Connection {
    fn new(desktop: &Arc<Desktop>) -> Self {
        Self {
            desktop: Arc::clone(desktop),
            allowed: Mutex::default(),
            session: Mutex::default(),
        }
    }

    /// How many collections the session knows.
    fn listed(&self) -> Result<usize, SeatStoreError> {
        let start = self.desktop.restarts.load(Ordering::SeqCst);
        let collections = self.desktop.collections.lock().unwrap().len();
        let mut session = self.session.lock().unwrap();
        match *session.get_or_insert((start, collections)) {
            (known, listed) if known == start => Ok(listed),
            _ => Err(SeatStoreError::Denied),
        }
    }

    fn may_use(&self, record: &str) -> bool {
        self.desktop.is_open(place(record).0)
            && (self.desktop.access == Access::Free
                || self.allowed.lock().unwrap().contains(record))
    }

    /// Runs `work` on the secret of `record`, which uses up a permission for one time.
    fn with<T>(
        &self,
        record: &str,
        work: impl FnOnce(&mut Vec<u8>) -> T,
    ) -> Result<T, SeatStoreError> {
        self.listed()?;
        if !self.may_use(record) {
            return Err(SeatStoreError::Locked);
        }
        if self.desktop.access == Access::Once {
            self.allowed.lock().unwrap().remove(record);
        }
        let (collection, index) = place(record);
        Ok(work(
            &mut self.desktop.collections.lock().unwrap()[collection].records[index].1,
        ))
    }
}

/// The collection and the index that a path names.
fn place(record: &str) -> (usize, usize) {
    let (collection, index) = record.split_once('/').unwrap();
    (collection.parse().unwrap(), index.parse().unwrap())
}

impl Service for Connection {
    fn renew(&self) {
        *self.session.lock().unwrap() = None;
    }

    fn any_open(&self) -> Result<bool, SeatStoreError> {
        let listed = self.listed()?;
        let collections = self.desktop.collections.lock().unwrap();
        Ok(collections[..listed]
            .iter()
            .any(|collection| collection.open))
    }

    fn default_locked(&self) -> Result<Option<bool>, SeatStoreError> {
        let collections = self.desktop.collections.lock().unwrap();
        let default = collections.first().filter(|_| self.desktop.default);
        Ok(default.map(|collection| !collection.open))
    }

    fn search(&self, account: &str) -> Result<Found, SeatStoreError> {
        if self.desktop.search == Hides && !self.any_open()? && self.desktop.unlock(0).is_err() {
            return Ok(Found::default());
        }
        let mut paths = Vec::new();
        for (at, collection) in self.desktop.collections.lock().unwrap().iter().enumerate() {
            if collection.open || self.desktop.search == Lists {
                for (index, (name, _)) in collection.records.iter().enumerate() {
                    if name == account {
                        paths.push(format!("{at}/{index}"));
                    }
                }
            }
        }
        let (unlocked, locked) = paths.into_iter().partition(|path| self.may_use(path));
        Ok(Found { unlocked, locked })
    }

    fn unlock_default(&self) -> Result<(), SeatStoreError> {
        self.desktop.unlock(0)
    }

    fn unlock(&self, records: &[String]) -> Result<(), SeatStoreError> {
        for record in records {
            self.desktop.unlock(place(record).0)?;
            if !self.may_use(record) {
                self.desktop.prompt()?;
                self.allowed.lock().unwrap().insert(record.clone());
            }
        }
        Ok(())
    }

    fn read(&self, record: &str) -> Result<Vec<u8>, SeatStoreError> {
        self.with(record, |secret| secret.clone())
    }

    fn replace(&self, record: &str, secret: &[u8]) -> Result<(), SeatStoreError> {
        self.with(record, |held| *held = secret.to_vec())
    }

    fn create(&self, account: &str, secret: &[u8]) -> Result<String, SeatStoreError> {
        self.listed()?;
        assert!(self.desktop.is_open(0), "a prompt opens");
        let records = &mut self.desktop.collections.lock().unwrap()[0].records;
        records.push((account.to_owned(), secret.to_vec()));
        let path = format!("0/{}", records.len() - 1);
        self.allowed.lock().unwrap().insert(path.clone());
        Ok(path)
    }

    fn delete(&self, _: &str) -> Result<(), SeatStoreError> {
        unreachable!("no test deletes a record")
    }
}

/// A collection, open or not, with that many seats.
fn holding((open, seats): (bool, usize)) -> Collection {
    Collection {
        open,
        records: vec![(ACCOUNT.to_owned(), b"state".to_vec()); seats],
    }
}

/// A desktop whose user accepts; each collection is open or not and holds that many seats.
fn desktop(search: Search, default: bool, collections: &[(bool, usize)]) -> Desktop {
    let collections = collections.iter().copied().map(holding);
    Desktop {
        search,
        access: Access::Free,
        default,
        collections: Mutex::new(collections.collect()),
        accepts: AtomicBool::new(true),
        prompts: AtomicUsize::new(0),
        restarts: AtomicUsize::new(0),
    }
}

/// A session on a desktop, whose first use of the store has `turn`.
struct Session {
    desktop: Arc<Desktop>,
    store: KeyringStore,
}

impl Session {
    fn new(desktop: Desktop, turn: Turn) -> Self {
        let desktop = Arc::new(desktop);
        let store = KeyringStore::new(native(Connection::new(&desktop)), ACCOUNT, turn).unwrap();
        Self { desktop, store }
    }

    /// Loads the seat as the retry timer does, and checks the answer and the prompts so far.
    #[track_caller]
    fn retried(&self, answer: Load, prompts: usize) {
        for _ in 0..3 {
            self.loaded(answer, prompts);
        }
    }

    #[track_caller]
    fn loaded(&self, answer: Load, prompts: usize) {
        assert_eq!(
            self.store.load(),
            answer.map(|bytes| bytes.map(<[u8]>::to_vec))
        );
        assert_eq!(self.desktop.prompts.load(Ordering::SeqCst), prompts);
    }
}

type Load = Result<Option<&'static [u8]>, SeatStoreError>;
const SEAT: Load = Ok(Some(b"state"));
const NO_SEAT: Load = Ok(None);
const LOCKED: Load = Err(SeatStoreError::Locked);
const UNUSABLE: Load = Err(SeatStoreError::Unavailable);

/// Each place of the seat: a read by itself never asks, and an action asks for what is locked.
/// The first collection is the default one where there is a default.
#[rstest]
#[case::in_the_open_default(Lists, true, &[(true, 1)], SEAT, SEAT, 0)]
#[case::in_the_locked_default(Lists, true, &[(false, 1)], LOCKED, SEAT, 1)]
#[case::hidden_in_the_locked_default(Hides, true, &[(false, 1)], LOCKED, SEAT, 1)]
#[case::in_another_open_one(Lists, true, &[(false, 0), (true, 1)], SEAT, SEAT, 0)]
#[case::in_another_locked_one(Lists, true, &[(true, 0), (false, 1)], LOCKED, SEAT, 1)]
#[case::hidden_in_another_locked_one(Hides, true, &[(true, 0), (false, 1)], NO_SEAT, NO_SEAT, 0)]
#[case::in_another_with_both_locked(Lists, true, &[(false, 0), (false, 1)], LOCKED, SEAT, 2)]
#[case::hidden_with_both_locked(Hides, true, &[(false, 0), (false, 1)], LOCKED, NO_SEAT, 1)]
#[case::open_without_a_default(Lists, false, &[(true, 1)], SEAT, SEAT, 0)]
#[case::locked_without_a_default(Lists, false, &[(true, 0), (false, 1)], LOCKED, SEAT, 1)]
#[case::nothing_open_without_a_default(Lists, false, &[(false, 1)], UNUSABLE, SEAT, 1)]
#[case::nowhere_without_a_default(Lists, false, &[(true, 0)], UNUSABLE, UNUSABLE, 0)]
#[case::nowhere(Lists, true, &[(true, 0)], NO_SEAT, NO_SEAT, 0)]
#[case::nowhere_and_locked(Lists, true, &[(false, 0)], LOCKED, NO_SEAT, 1)]
#[case::one_open_and_one_locked(Lists, true, &[(true, 1), (false, 1)], LOCKED, UNUSABLE, 1)]
#[case::two_open(Lists, true, &[(true, 1), (true, 1)], UNUSABLE, UNUSABLE, 0)]
fn only_an_action_opens_what_keeps_the_seat(
    #[case] search: Search,
    #[case] default: bool,
    #[case] collections: &[(bool, usize)],
    #[case] by_itself: Load,
    #[case] by_the_user: Load,
    #[case] prompts: usize,
) {
    let session = Session::new(desktop(search, default, collections), Turn::Quiet);
    session.retried(by_itself, 0);
    session.store.allow_prompt();
    session.retried(by_the_user, prompts);
}

#[test]
fn a_record_is_in_reach_only_without_a_prompt() {
    let locked = Err(SeatStoreError::Locked);
    for default_locked in [None, Some(false), Some(true)] {
        for unlocked in 0..3 {
            for behind in 1..3 {
                assert_eq!(reach(unlocked, behind, default_locked), locked);
            }
        }
        assert_eq!(reach(1, 0, default_locked), Ok(()));
        assert_eq!(reach(2, 0, default_locked), Ok(()));
    }
    assert_eq!(reach(0, 0, Some(false)), Ok(()));
    assert_eq!(reach(0, 0, Some(true)), locked);
    assert_eq!(reach(0, 0, None), Err(SeatStoreError::Unavailable));
}

#[rstest]
#[case::listed(Lists, &[(false, 1)], 1)]
#[case::hidden(Hides, &[(false, 1)], 1)]
#[case::in_another_one(Lists, &[(true, 0), (false, 1)], 1)]
#[case::no_seat(Lists, &[(false, 0)], 0)]
fn a_refused_prompt_comes_back_only_after_an_action(
    #[case] search: Search,
    #[case] collections: &[(bool, usize)],
    #[case] at_start: usize,
) {
    let session = Session::new(desktop(search, true, collections), Turn::Start);
    session.desktop.accepts.store(false, Ordering::SeqCst);
    session.retried(LOCKED, at_start);
    session.store.allow_prompt();
    session.retried(LOCKED, at_start + 1);
    session.desktop.accepts.store(true, Ordering::SeqCst);
    session.store.allow_prompt();
    let found = if at_start == 0 { NO_SEAT } else { SEAT };
    session.retried(found, at_start + 2);
}

#[rstest]
#[case::listed(Lists)]
#[case::hidden(Hides)]
fn a_collection_opened_elsewhere_is_read_without_a_prompt(#[case] search: Search) {
    let session = Session::new(desktop(search, true, &[(false, 1)]), Turn::Start);
    session.desktop.accepts.store(false, Ordering::SeqCst);
    session.retried(LOCKED, 1);
    session.desktop.set_open(0, true);
    session.retried(SEAT, 1);
    // The store locks itself again, as after a pause of the user.
    session.desktop.set_open(0, false);
    session.retried(LOCKED, 1);
}

/// KeePassXC gives access to one connection. The seat stays in reach after the first read, and
/// after a renewal.
#[test]
fn an_access_the_user_gave_lasts_for_the_session() {
    let kept = desktop(Hides, true, &[(true, 1)]);
    let access = Access::Remembered;
    let session = Session::new(Desktop { access, ..kept }, Turn::Start);
    session.retried(SEAT, 1);
    assert_eq!(session.store.save(b"renewed"), Ok(()));
    session.retried(Ok(Some(b"renewed")), 1);
}

/// The seat that an activation stored is in reach of the session that stored it.
#[test]
fn a_new_seat_stays_in_reach() {
    let empty = desktop(Hides, true, &[(true, 0)]);
    let access = Access::Remembered;
    let session = Session::new(Desktop { access, ..empty }, Turn::Start);
    session.retried(NO_SEAT, 0);
    session.store.allow_prompt();
    assert_eq!(session.store.save(b"state"), Ok(()));
    session.retried(SEAT, 0);
}

/// An access for one time is used up by the read, so a renewal waits, and an action asks again.
#[test]
fn an_access_for_one_time_is_asked_for_again_only_after_an_action() {
    let once = desktop(Hides, true, &[(true, 1)]);
    let access = Access::Once;
    let session = Session::new(Desktop { access, ..once }, Turn::Start);
    session.loaded(SEAT, 1);
    session.retried(LOCKED, 1);
    assert_eq!(session.store.save(b"renewed"), Err(SeatStoreError::Locked));
    session.store.allow_prompt();
    session.loaded(SEAT, 2);
    session.store.allow_prompt();
    assert_eq!(session.store.save(b"asked"), Ok(()));
    session.store.allow_prompt();
    session.loaded(Ok(Some(b"asked")), 4);
}

#[test]
fn a_save_by_itself_opens_no_prompt() {
    let session = Session::new(desktop(Lists, true, &[(false, 1)]), Turn::Quiet);
    assert_eq!(session.store.save(b"renewed"), Err(SeatStoreError::Locked));
    session.retried(LOCKED, 0);
    session.store.allow_prompt();
    session.loaded(SEAT, 1);
    session.desktop.set_open(0, false);
    session.store.allow_prompt();
    assert_eq!(session.store.save(b"asked"), Ok(()));
    session.retried(Ok(Some(b"asked")), 2);
}

/// KeePassXC starts without a database, and the user opens one while Tessera runs.
#[test]
fn a_collection_that_comes_after_the_first_look_is_read() {
    let session = Session::new(desktop(Lists, true, &[]), Turn::Start);
    session.retried(UNUSABLE, 0);
    session.desktop.add((true, 1));
    session.retried(SEAT, 0);
    assert_eq!(session.store.save(b"renewed"), Ok(()));
    session.retried(Ok(Some(b"renewed")), 0);
}

/// Between the read and the save of an activation, another program can bring a record.
#[test]
fn a_record_that_no_read_showed_is_not_written_over() {
    let session = Session::new(desktop(Lists, true, &[(true, 0)]), Turn::Start);
    session.loaded(NO_SEAT, 0);
    session.desktop.add((true, 1));
    let unread = Err(SeatStoreError::Unavailable);
    assert_eq!(session.store.save(b"second"), unread);
    session.loaded(SEAT, 0);
    assert_eq!(session.store.save(b"renewed"), Ok(()));
    session.retried(Ok(Some(b"renewed")), 0);
}

#[test]
fn a_service_that_starts_again_is_used_at_once() {
    let session = Session::new(desktop(Lists, true, &[(true, 1)]), Turn::Start);
    session.loaded(SEAT, 0);
    session.desktop.restarts.fetch_add(1, Ordering::SeqCst);
    session.loaded(SEAT, 0);
    session.desktop.restarts.fetch_add(1, Ordering::SeqCst);
    assert_eq!(session.store.save(b"renewed"), Ok(()));
    session.loaded(Ok(Some(b"renewed")), 0);
}

/// A question to the user, shown until the test answers it.
struct Question {
    shown: Sender<()>,
    answers: Mutex<Receiver<Result<(), SeatStoreError>>>,
}

impl Question {
    fn ask(&self) -> Result<(), SeatStoreError> {
        self.shown.send(()).unwrap();
        self.answers.lock().unwrap().recv().unwrap()
    }
}

/// An entry that holds the seat, behind a question or not.
struct Seat(Option<Arc<Question>>);

impl CredentialApi for Seat {
    fn get_secret(&self) -> keyring_core::Result<Vec<u8>> {
        if let Some(question) = &self.0 {
            question.ask().map_err(prompt::failed)?;
        }
        Ok(b"state".to_vec())
    }

    fn set_secret(&self, _: &[u8]) -> keyring_core::Result<()> {
        unreachable!("the test only reads")
    }

    fn delete_credential(&self) -> keyring_core::Result<()> {
        unreachable!("the test only reads")
    }

    fn get_credential(&self) -> keyring_core::Result<Option<Arc<Credential>>> {
        Ok(None)
    }

    fn get_specifiers(&self) -> Option<(String, String)> {
        None
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// The user acts while a prompt is open: its answer counts, and no second one opens.
#[rstest]
fn an_action_during_an_open_prompt_opens_no_second_one(
    #[values(true, false)] asks_by_itself: bool,
    #[values(true, false)] accepts: bool,
) {
    let (shown, prompts) = channel();
    let (answer, answers) = channel();
    let question = Arc::new(Question {
        shown,
        answers: Mutex::new(answers),
    });
    // The Keychain asks at a read; a Secret Service is asked before it.
    let (at_read, before) = if asks_by_itself {
        (Some(question), None)
    } else {
        (None, Some(question))
    };
    let native = Native {
        entries: Box::new(move |_| Ok(Entry::new_with_credential(Arc::new(Seat(at_read.clone()))))),
        ask: before.map(|question| -> Box<Ask> { Box::new(move |_, _| question.ask()) }),
    };
    let store = KeyringStore::new(native, ACCOUNT, Turn::Start).unwrap();
    assert_eq!(store.load(), Err(SeatStoreError::Waiting));
    prompts.recv().unwrap();

    store.allow_prompt();
    let user = if accepts {
        Ok(())
    } else {
        Err(SeatStoreError::Locked)
    };
    answer.send(user).unwrap();
    let limit = std::time::Instant::now() + Duration::from_secs(5);
    let loaded = loop {
        match store.load() {
            Err(SeatStoreError::Waiting) if std::time::Instant::now() < limit => {
                std::thread::yield_now();
            }
            answer => break answer,
        }
    };

    assert_eq!(loaded, user.map(|()| Some(b"state".to_vec())));
    assert!(prompts.try_recv().is_err(), "a second prompt opened");
}
