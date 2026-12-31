// SPDX-License-Identifier: GPL-3.0-or-later
//! A notice with buttons and the wait for its answer, and what the server says about itself.
//!
//! `notify-rust` runs an answer of any program on the bus. Here one connection sends the notice and
//! hears the answer, and only the server that took the notice is believed: the bus stamps the
//! unique name of the sender on each message, and it never gives that name twice. The bus also says
//! who the server is, because another program can answer in its place.

use tessera_ui::notification::{DELIVERY_REPLY_TIMEOUT, PictureDelivery, retry_without_picture};

use dbus::arg::PropMap;
use dbus::channel::{BusType, Channel};
use dbus::message::MessageType;
use dbus::{Error, Message};

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";
const BUS: &str = "org.freedesktop.DBus";
const BUS_PATH: &str = "/org/freedesktop/DBus";

fn call(
    bus: &Channel,
    name: &str,
    path: &str,
    method: &str,
    append: &dyn Fn(&mut Message),
) -> Result<Message, Error> {
    let mut message = Message::new_method_call(name, path, name, method)
        .map_err(|detail| Error::new_failed(&detail))?;
    append(&mut message);
    bus.send_with_reply_and_block(message, DELIVERY_REPLY_TIMEOUT)
}

/// The answer of the notification server to `method`, and the unique name of the server.
fn ask(
    bus: &Channel,
    method: &str,
    append: &dyn Fn(&mut Message),
) -> Result<(Message, String), Error> {
    let reply = call(bus, NAME, PATH, method, append)?;
    let server = reply
        .sender()
        .ok_or_else(|| Error::new_failed("the reply names no sender"))?
        .to_string();
    // libdbus takes a reply from any program that guesses its serial. Only the bus sends as `BUS`.
    let owner = call(bus, BUS, BUS_PATH, "GetNameOwner", &|message| {
        message.append_all((NAME,));
    })?;
    if owner.sender().as_deref() != Some(BUS) || owner.read1::<&str>()? != server {
        return Err(Error::new_failed(
            "a program that is not the server answered",
        ));
    }
    Ok((reply, server))
}

/// What the notification server can do.
pub(super) fn capabilities() -> Result<Vec<String>, Error> {
    let bus = Channel::get_private(BusType::Session)?;
    Ok(ask(&bus, "GetCapabilities", &|_| {})?.0.read1()?)
}

/// The product name of the notification server.
pub(super) fn server_name() -> Result<String, Error> {
    let bus = Channel::get_private(BusType::Session)?;
    Ok(ask(&bus, "GetServerInformation", &|_| {})?.0.read1()?)
}

/// A notice on the screen of `server`.
pub(super) struct Shown {
    bus: Channel,
    /// The unique name that answered `Notify`.
    server: String,
    id: u32,
}

impl Shown {
    /// Sends `card` to the notification server. A server that refuses the picture gets the same
    /// notice once more without it.
    pub(super) fn send(
        card: &notify_rust::Notification,
        picture: Option<&tessera_ui::thumbnail::Thumbnail>,
    ) -> Result<Self, Error> {
        match Self::post(card, picture) {
            Err(error) if picture.is_some() && retry_without_picture(delivery(&error)) => {
                Self::post(card, None)
            }
            sent => sent,
        }
    }

    /// One `Notify` call. It listens first, so no answer is lost.
    fn post(
        card: &notify_rust::Notification,
        picture: Option<&tessera_ui::thumbnail::Thumbnail>,
    ) -> Result<Self, Error> {
        let bus = Channel::get_private(BusType::Session)?;
        for rule in [
            format!("type='signal',sender='{NAME}',interface='{NAME}'"),
            format!("type='signal',sender='{BUS}',member='NameOwnerChanged',arg0='{NAME}'"),
        ] {
            call(&bus, BUS, BUS_PATH, "AddMatch", &|message| {
                message.append_all((&*rule,));
            })?;
        }
        let (reply, server) = ask(&bus, "Notify", &|message| {
            let mut hints = PropMap::new();
            if let Some(data) = picture.and_then(image_data) {
                hints.insert("image-data".to_owned(), dbus::arg::Variant(Box::new(data)));
            }
            message.append_all((
                &*card.appname,
                0u32,
                &*card.icon,
                &*card.summary,
                &*card.body,
                &card.actions,
                hints,
                i32::from(card.timeout),
            ));
        })?;
        let id = reply.read1()?;
        Ok(Self { bus, server, id })
    }

    /// Blocks until the server says which button was pressed. `None` once the notice closed or its
    /// server went away: nothing can press it any more.
    pub(super) fn answer(&self, deadline: Option<std::time::Instant>) -> Option<String> {
        loop {
            while let Some(message) = self.bus.pop_message() {
                if let Some(end) = self.end(&message) {
                    return end;
                }
            }
            let timeout =
                deadline.map(|until| until.saturating_duration_since(std::time::Instant::now()));
            if timeout.is_some_and(|duration| duration.is_zero()) {
                return None;
            }
            self.bus.read_write(timeout).ok()?;
        }
    }

    /// How `message` ends the wait, `None` when it does not.
    fn end(&self, message: &Message) -> Option<Option<String>> {
        if message.msg_type() != MessageType::Signal {
            return None;
        }
        let (sender, member) = (message.sender()?, message.member()?);
        if &*sender == BUS && &*member == "NameOwnerChanged" {
            let (name, old, _new) = message.read3::<&str, &str, &str>().ok()?;
            return (name == NAME && old == self.server).then_some(None);
        }
        if *sender != *self.server || *message.interface()? != *NAME {
            return None;
        }
        match &*member {
            "ActionInvoked" => {
                let (id, key) = message.read2::<u32, &str>().ok()?;
                (id == self.id).then(|| Some(key.to_owned()))
            }
            "NotificationClosed" => {
                let (id, _reason) = message.read2::<u32, u32>().ok()?;
                (id == self.id).then_some(None)
            }
            _ => None,
        }
    }
}

/// An error that refuses the message itself proves that nothing was shown. After any other one the
/// server may have the notice.
fn delivery(error: &Error) -> PictureDelivery {
    match error.name() {
        Some(
            "org.freedesktop.DBus.Error.InvalidArgs"
            | "org.freedesktop.DBus.Error.LimitsExceeded"
            | "org.freedesktop.DBus.Error.NotSupported",
        ) => PictureDelivery::RejectedBeforeDelivery,
        _ => PictureDelivery::Uncertain,
    }
}

type ImageData = (i32, i32, i32, bool, i32, i32, Vec<u8>);

fn image_data(image: &tessera_ui::thumbnail::Thumbnail) -> Option<ImageData> {
    let width = i32::try_from(image.width).ok().filter(|value| *value > 0)?;
    let height = i32::try_from(image.height)
        .ok()
        .filter(|value| *value > 0)?;
    let stride = width.checked_mul(4)?;
    let len = image.width.checked_mul(image.height)?.checked_mul(4)?;
    (image.rgba.len() == len).then(|| (width, height, stride, true, 8, 4, image.rgba.clone()))
}

#[cfg(test)]
mod picture_tests {
    #[test]
    fn swap_picture_native_image_data_has_rgba_stride_and_bytes() {
        let image = tessera_ui::thumbnail::Thumbnail {
            width: 2,
            height: 1,
            rgba: vec![1, 2, 3, 4, 5, 6, 7, 8],
        };
        let result = super::image_data(&image).expect("valid image");
        assert_eq!(result, (2, 1, 8, true, 8, 4, vec![1, 2, 3, 4, 5, 6, 7, 8]));
        let invalid = tessera_ui::thumbnail::Thumbnail {
            rgba: vec![1, 2],
            ..image
        };
        assert!(super::image_data(&invalid).is_none());
    }
}
