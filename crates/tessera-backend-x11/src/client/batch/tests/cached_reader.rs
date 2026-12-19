// SPDX-License-Identifier: GPL-3.0-or-later
//! The cached reader the work area reads dock struts through.

use super::*;

/// A live source for the reader: answers from canned values and counts
/// what it was asked.
#[derive(Default)]
struct LiveSource {
    properties: std::cell::RefCell<HashMap<(Window, Atom), Property>>,
    failing: std::cell::RefCell<HashSet<Window>>,
    sizes: std::cell::RefCell<HashMap<Window, (u16, u16)>>,
    positions: std::cell::RefCell<HashMap<Window, (i16, i16)>>,
    reads: std::cell::Cell<usize>,
}

impl ewmh::PropertySource for LiveSource {
    fn property(&self, window: Window, property: Atom) -> Result<Option<Property>, BackendError> {
        self.reads.set(self.reads.get() + 1);
        if self.failing.borrow().contains(&window) {
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowInspect,
                "BadWindow",
            ));
        }
        Ok(self.properties.borrow().get(&(window, property)).cloned())
    }

    fn atom_name(&self, _atom: Atom) -> Result<String, BackendError> {
        Ok(String::new())
    }
}

impl ewmh::FrameSource for LiveSource {
    fn geometry(&self, window: Window) -> Result<Option<(u16, u16)>, BackendError> {
        self.reads.set(self.reads.get() + 1);
        if self.failing.borrow().contains(&window) {
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowGeometryRead,
                "BadAlloc",
            ));
        }
        Ok(self.sizes.borrow().get(&window).copied())
    }

    fn translate(&self, window: Window, _root: Window) -> Result<Option<(i16, i16)>, BackendError> {
        self.reads.set(self.reads.get() + 1);
        if self.failing.borrow().contains(&window) {
            return Err(BackendError::protocol(
                tessera_backend::BackendOperation::WindowGeometryRead,
                "BadAlloc",
            ));
        }
        Ok(self.positions.borrow().get(&window).copied())
    }
}

/// A cache holding clients 100 and 101, as a tick leaves it.
fn warm_cache(count: usize) -> ReadCache {
    let (mut transport, clients, _) = world(count);
    let mut cache = ReadCache::default();
    cached_tick(
        &mut transport,
        &mut cache,
        &mut HashMap::new(),
        &clients,
        Instant::now(),
    );
    cache
}

/// A property the tick does not read, as the work area asks for.
const STRUT: Atom = 700;

#[test]
fn a_reader_asks_the_live_source_once_per_property() {
    use ewmh::PropertySource as _;
    let live = LiveSource::default();
    live.properties
        .borrow_mut()
        .insert((100, STRUT), cardinals(&[0, 0, 30, 0]));
    let atoms = atoms();
    let reader = CachedReader::new(&live, warm_cache(2));
    // A property of the tick is already there: no read.
    assert!(
        reader
            .property(100, atoms.net_wm_window_type)
            .expect("type")
            .is_some()
    );
    assert_eq!(live.reads.get(), 0);
    // One the tick never read costs one read, once.
    for _ in 0..3 {
        assert_eq!(
            reader.property(100, STRUT).expect("strut"),
            Some(cardinals(&[0, 0, 30, 0]))
        );
    }
    assert_eq!(live.reads.get(), 1);
    // An absent property is an answer too.
    for _ in 0..3 {
        assert_eq!(reader.property(101, STRUT).expect("absent"), None);
    }
    assert_eq!(live.reads.get(), 2);
}

#[test]
fn a_reader_asks_again_after_the_property_event() {
    use ewmh::PropertySource as _;
    let live = LiveSource::default();
    live.properties
        .borrow_mut()
        .insert((100, STRUT), cardinals(&[0, 0, 30, 0]));
    let reader = CachedReader::new(&live, warm_cache(2));
    reader.property(100, STRUT).expect("first");
    live.properties
        .borrow_mut()
        .insert((100, STRUT), cardinals(&[0, 0, 60, 0]));
    let mut cache = reader.into_cache();
    cache.observe(&property_event(100, STRUT));
    let reader = CachedReader::new(&live, cache);
    assert_eq!(
        reader.property(100, STRUT).expect("second"),
        Some(cardinals(&[0, 0, 60, 0]))
    );
}

#[test]
fn a_reader_keeps_nothing_for_a_client_the_session_does_not_listen_to() {
    use ewmh::PropertySource as _;
    let live = LiveSource::default();
    let reader = CachedReader::new(&live, warm_cache(1));
    // Window 555 is not a client of the last tick: no event would tell
    // the reader that it changed.
    for _ in 0..2 {
        reader.property(555, STRUT).expect("read");
    }
    assert_eq!(live.reads.get(), 2);
}

#[test]
fn a_reader_does_not_keep_a_failed_read() {
    use ewmh::PropertySource as _;
    let live = LiveSource::default();
    live.failing.borrow_mut().insert(100);
    let reader = CachedReader::new(&live, warm_cache(2));
    assert!(reader.property(100, STRUT).is_err());
    live.failing.borrow_mut().clear();
    assert_eq!(reader.property(100, STRUT).expect("recovered"), None);
    assert_eq!(live.reads.get(), 2);
}

#[test]
fn a_reader_asks_the_size_and_position_again_after_a_configure_event() {
    use ewmh::FrameSource as _;
    let live = LiveSource::default();
    live.sizes.borrow_mut().insert(100, (300, 200));
    live.positions.borrow_mut().insert(100, (5, 6));
    // The tick cached 800x600 at (10, 20) for window 100.
    let reader = CachedReader::new(&live, warm_cache(2));
    assert_eq!(reader.geometry(100), Ok(Some((800, 600))));
    assert_eq!(reader.translate(100, ROOT), Ok(Some((10, 20))));
    assert_eq!(live.reads.get(), 0);
    let mut cache = reader.into_cache();
    cache.observe(&configure_event(100));
    let reader = CachedReader::new(&live, cache);
    for _ in 0..2 {
        assert_eq!(reader.geometry(100), Ok(Some((300, 200))));
        assert_eq!(reader.translate(100, ROOT), Ok(Some((5, 6))));
    }
    assert_eq!(live.reads.get(), 2, "one read each, then served");
}

/// A refusal other than `BadWindow` reaches the caller (it is not an absent window) and
/// nothing is cached for it.
#[test]
fn a_reader_propagates_a_refused_size_or_position_read() {
    use ewmh::FrameSource as _;
    let live = LiveSource::default();
    live.failing.borrow_mut().insert(100);
    let reader = CachedReader::new(&live, ReadCache::default());
    assert!(matches!(
        reader.geometry(100),
        Err(BackendError::Protocol { .. })
    ));
    assert!(matches!(
        reader.translate(100, ROOT),
        Err(BackendError::Protocol { .. })
    ));
}
