// SPDX-License-Identifier: Elastic-2.0
//! The primary interface from the System Configuration dynamic store. A
//! thread of its own runs the store's run loop source and re-reads the key on
//! each change notification; it never polls. The SSID needs Location
//! authorization, which Tessera does not request, so it reads as
//! `Unknown(PermissionMissing)`.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::{Arc, Mutex, PoisonError, mpsc};

use objc2_core_foundation::{
    CFArray, CFDictionary, CFRetained, CFRunLoop, CFString, CFType, kCFRunLoopDefaultMode,
};
use objc2_system_configuration::{SCDynamicStore, SCDynamicStoreContext};
use tessera_core::profiles::{Fact, NetworkFacts, NetworkSource, UnknownReason};

const PRIMARY_IPV4: &str = "State:/Network/Global/IPv4";

type Shared = Arc<Mutex<Fact<NetworkFacts>>>;

/// Follows the dynamic store from its own thread; `current` answers the last
/// value read.
pub struct SystemConfigurationSource {
    facts: Shared,
}

/// What the store's callback needs; it lives as long as the thread's run loop,
/// that is, the process.
struct Watch {
    facts: Shared,
    on_change: Box<dyn Fn() + Send>,
}

impl Watch {
    fn publish(&self, next: Fact<NetworkFacts>) {
        let mut facts = self.facts.lock().unwrap_or_else(PoisonError::into_inner);
        if *facts != next {
            *facts = next;
            drop(facts);
            (self.on_change)();
        }
    }
}

impl SystemConfigurationSource {
    /// Reads the primary interface, then calls `on_change` from the store's
    /// thread each time it changes.
    pub fn start(on_change: impl Fn() + Send + 'static) -> Self {
        let facts: Shared = Arc::new(Mutex::new(Fact::Unknown(UnknownReason::NotYetObserved)));
        let watch = Watch {
            facts: Arc::clone(&facts),
            on_change: Box::new(on_change),
        };
        let (read, first_read) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("tessera-network".into())
            .spawn(move || follow(watch, &read));
        match spawned {
            Ok(_) => {
                let _ = first_read.recv();
            }
            Err(error) => {
                tracing::warn!(%error, "network source thread did not start");
                *facts.lock().unwrap_or_else(PoisonError::into_inner) =
                    Fact::Unknown(UnknownReason::ServiceAbsent);
            }
        }
        Self { facts }
    }
}

impl NetworkSource for SystemConfigurationSource {
    fn current(&self) -> Fact<NetworkFacts> {
        self.facts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

fn follow(watch: Watch, read: &mpsc::Sender<()>) {
    let watch: &'static Watch = Box::leak(Box::new(watch));
    let mut context = SCDynamicStoreContext {
        version: 0,
        info: std::ptr::from_ref(watch).cast_mut().cast::<c_void>(),
        retain: None,
        release: None,
        copyDescription: None,
    };
    let name = CFString::from_static_str("app.tesseratiling.Tessera.network");
    // SAFETY: `context` outlives the call, which copies it; its `info` is the
    // leaked `Watch` that `changed` reads, valid for the rest of the process.
    let store = unsafe { SCDynamicStore::new(None, &name, Some(changed), &mut context) };
    let Some(store) = store else {
        watch.publish(Fact::Unknown(UnknownReason::ServiceAbsent));
        let _ = read.send(());
        return;
    };
    let key = CFString::from_static_str(PRIMARY_IPV4);
    let keys = CFArray::from_objects(&[&*key]);
    // SAFETY: `keys` is an array of `CFString` keys, as the call requires.
    let watching = unsafe { store.set_notification_keys(Some(keys.as_opaque()), None) };
    watch.publish(primary(&store));
    let _ = read.send(());
    let source = SCDynamicStore::new_run_loop_source(None, &store, 0);
    let (true, Some(source), Some(run_loop)) = (watching, source, CFRunLoop::current()) else {
        tracing::warn!("network source cannot follow changes");
        return;
    };
    // SAFETY: the default mode is a constant the framework defines.
    run_loop.add_source(Some(&source), unsafe { kCFRunLoopDefaultMode });
    CFRunLoop::run();
}

/// Called on the store's run loop when the watched key changes.
unsafe extern "C-unwind" fn changed(
    store: NonNull<SCDynamicStore>,
    _keys: NonNull<CFArray>,
    info: *mut c_void,
) {
    // SAFETY: `info` is the leaked `Watch` registered with this store, and
    // `store` is the live store the framework calls back for.
    let (watch, store) = unsafe { (&*info.cast::<Watch>(), store.as_ref()) };
    watch.publish(primary(store));
}

/// The primary interface of the global IPv4 state; no state is no connection.
fn primary(store: &SCDynamicStore) -> Fact<NetworkFacts> {
    let interface = SCDynamicStore::value(Some(store), &CFString::from_static_str(PRIMARY_IPV4))
        .and_then(|value| primary_interface(&value));
    Fact::Known(NetworkFacts {
        ssid: match interface {
            Some(_) => Fact::Unknown(UnknownReason::PermissionMissing),
            None => Fact::Known(None),
        },
        interface,
    })
}

fn primary_interface(state: &CFRetained<CFType>) -> Option<String> {
    let state = state.downcast_ref::<CFDictionary>()?;
    // SAFETY: the System Configuration state dictionaries have string keys.
    let state = unsafe { state.cast_unchecked::<CFString, CFType>() };
    let name = state.get(&CFString::from_static_str("PrimaryInterface"))?;
    Some(name.downcast_ref::<CFString>()?.to_string())
}
