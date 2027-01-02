// SPDX-License-Identifier: Elastic-2.0
//! The primary connection from NetworkManager on the system bus. The source
//! reads it once, then again on every NetworkManager property change or owner
//! change of its bus name; it never polls. No bus or no NetworkManager reads
//! as `Unknown(ServiceAbsent)`.

use std::sync::{Arc, Mutex, PoisonError};

use futures_lite::StreamExt;
use tessera_core::profiles::{Fact, NetworkFacts, NetworkSource, UnknownReason};
use zbus::connection::Builder;
use zbus::message::Type;
use zbus::proxy::CacheProperties;
use zbus::{Connection, MatchRule, MessageStream, OwnedObjectPath, Proxy};

const SERVICE: &str = "org.freedesktop.NetworkManager";
const ROOT: &str = "/org/freedesktop/NetworkManager";
/// `NM_DEVICE_TYPE_WIFI`.
const WIFI: u32 = 2;

type Shared = Arc<Mutex<Fact<NetworkFacts>>>;

/// Follows NetworkManager from its own thread; `current` answers the last
/// value read.
pub struct NetworkManagerSource {
    facts: Shared,
}

impl NetworkManagerSource {
    /// Connects through `bus` and calls `on_change` each time the facts change.
    pub fn start(bus: Builder<'static>, on_change: impl Fn() + Send + 'static) -> Self {
        let facts: Shared = Arc::new(Mutex::new(Fact::Unknown(UnknownReason::NotYetObserved)));
        let shared = Arc::clone(&facts);
        let publish = move |next: Fact<NetworkFacts>| {
            let mut facts = shared.lock().unwrap_or_else(PoisonError::into_inner);
            if *facts != next {
                *facts = next;
                drop(facts);
                on_change();
            }
        };
        let spawned = std::thread::Builder::new()
            .name("tessera-network".into())
            .spawn(move || zbus::block_on(follow(bus, publish)));
        if let Err(error) = spawned {
            tracing::warn!(%error, "network source thread did not start");
            *facts.lock().unwrap_or_else(PoisonError::into_inner) =
                Fact::Unknown(UnknownReason::ServiceAbsent);
        }
        Self { facts }
    }
}

impl NetworkSource for NetworkManagerSource {
    fn current(&self) -> Fact<NetworkFacts> {
        self.facts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

const ABSENT: Fact<NetworkFacts> = Fact::Unknown(UnknownReason::ServiceAbsent);

async fn follow(bus: Builder<'static>, publish: impl Fn(Fact<NetworkFacts>)) {
    let Ok(connection) = bus.build().await else {
        publish(ABSENT);
        return;
    };
    let Ok(mut changes) = subscribe(&connection).await else {
        publish(ABSENT);
        return;
    };
    loop {
        publish(read(&connection).await.unwrap_or(ABSENT));
        if changes.next().await.is_none() {
            publish(ABSENT);
            return;
        }
    }
}

/// NetworkManager's property changes and its bus name coming and going.
async fn subscribe(
    connection: &Connection,
) -> zbus::Result<impl futures_lite::Stream<Item = zbus::Result<zbus::Message>> + Unpin> {
    let properties = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(SERVICE)
        .interface("org.freedesktop.DBus.Properties")
        .member("PropertiesChanged")
        .path_namespace(ROOT)
        .build()?;
    let owner = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender("org.freedesktop.DBus")
        .interface("org.freedesktop.DBus")
        .member("NameOwnerChanged")
        .arg(0, SERVICE)
        .build()?;
    let properties = MessageStream::for_match_rule(properties, connection, None).await?;
    let owner = MessageStream::for_match_rule(owner, connection, None).await?;
    Ok(properties.or(owner))
}

async fn proxy<'a>(
    connection: &Connection,
    path: OwnedObjectPath,
    interface: &'static str,
) -> zbus::Result<Proxy<'a>> {
    zbus::proxy::Builder::new(connection)
        .destination(SERVICE)
        .path(path)
        .interface(interface)
        .cache_properties(CacheProperties::No)
        .build()
        .await
}

/// The interface and, on Wi-Fi, the SSID of the device behind the primary
/// connection.
async fn read(connection: &Connection) -> zbus::Result<Fact<NetworkFacts>> {
    let disconnected = Fact::Known(NetworkFacts {
        interface: None,
        ssid: Fact::Known(None),
    });
    let root = proxy(connection, OwnedObjectPath::try_from(ROOT)?, SERVICE).await?;
    let primary: OwnedObjectPath = root.get_property("PrimaryConnection").await?;
    if primary.as_str() == "/" {
        return Ok(disconnected);
    }
    let active = proxy(
        connection,
        primary,
        "org.freedesktop.NetworkManager.Connection.Active",
    )
    .await?;
    let devices: Vec<OwnedObjectPath> = active.get_property("Devices").await?;
    let Some(path) = devices.into_iter().next() else {
        return Ok(disconnected);
    };
    let device = proxy(
        connection,
        path.clone(),
        "org.freedesktop.NetworkManager.Device",
    )
    .await?;
    let interface: String = device.get_property("Interface").await?;
    let kind: u32 = device.get_property("DeviceType").await?;
    let ssid = if kind == WIFI {
        let wireless = proxy(
            connection,
            path,
            "org.freedesktop.NetworkManager.Device.Wireless",
        )
        .await?;
        let access_point: OwnedObjectPath = wireless.get_property("ActiveAccessPoint").await?;
        if access_point.as_str() == "/" {
            None
        } else {
            let access_point = proxy(
                connection,
                access_point,
                "org.freedesktop.NetworkManager.AccessPoint",
            )
            .await?;
            let ssid: Vec<u8> = access_point.get_property("Ssid").await?;
            Some(String::from_utf8_lossy(&ssid).into_owned())
        }
    } else {
        None
    };
    Ok(Fact::Known(NetworkFacts {
        interface: Some(interface),
        ssid: Fact::Known(ssid),
    }))
}
