// SPDX-License-Identifier: GPL-3.0-or-later
//! The `app.tesseratiling.Tessera.KWin1` D-Bus interface the KWin script calls.

use super::*;

#[zbus::interface(name = "app.tesseratiling.Tessera.KWin1")]
impl KWinService {
    /// Opens a new session epoch, superseding any previous one.
    pub(super) async fn hello(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(connection)] connection: &zbus::Connection,
        frame: &str,
    ) -> String {
        let observed_epoch = self.shared.state().epoch;
        let owner = compositor_owner(connection).await;
        encode(&self.open_session(
            sender(&header),
            OwnerAnswer::new(owner, observed_epoch),
            frame,
        ))
    }

    /// Long-poll for the next command. Answers `Idle` when none arrives within the poll interval.
    pub(super) async fn poll(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(connection)] connection: &zbus::Connection,
        frame: &str,
    ) -> String {
        if let Some(reply) = self.precheck_session_call(sender(&header).as_deref(), frame) {
            return self.answer(&reply);
        }
        let observed_epoch = self.shared.state().epoch;
        let owner = compositor_owner(connection).await;
        self.answer(
            &self
                .next_command(
                    sender(&header),
                    OwnerAnswer::new(owner, observed_epoch),
                    frame,
                )
                .await,
        )
    }

    /// Delivers a script response or an event.
    pub(super) async fn push(
        &self,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(connection)] connection: &zbus::Connection,
        frame: &str,
    ) -> String {
        if let Some(reply) = self.precheck_session_call(sender(&header).as_deref(), frame) {
            return self.answer(&reply);
        }
        let observed_epoch = self.shared.state().epoch;
        let owner = compositor_owner(connection).await;
        self.answer(&self.ingest(
            sender(&header),
            OwnerAnswer::new(owner, observed_epoch),
            frame,
        ))
    }

    /// The operations the connected script announced in its `Hello`, as canonical operation ids
    /// (a JSON array; empty while no script session is open). Read-only like [`Self::inspect`]:
    /// it is how a process that only inspects learns what the session can do.
    pub(super) fn inspect_operations(&self) -> String {
        let announced = self.shared.state().announced;
        let names: Vec<&str> = BackendOperation::ALL
            .into_iter()
            .filter(|operation| announced.contains(*operation))
            .map(BackendOperation::as_str)
            .collect();
        serde_json::to_string(&names).unwrap_or_else(|_| ENCODE_FAILED.to_owned())
    }

    /// The window inventory of the latest complete snapshot. Read-only: it answers from what the
    /// daemon already holds and never asks the script, opens or closes a session, or sends a
    /// command, so a process that only inspects can call it while the daemon runs.
    pub(super) fn inspect(&self) -> String {
        let state = self.shared.state();
        let reply = if state.latest_pages.is_empty() {
            KWinInspectReply::NoSnapshot
        } else {
            KWinInspectReply::Pages(state.latest_pages.clone())
        };
        drop(state);
        serde_json::to_string(&reply).unwrap_or_else(|_| ENCODE_FAILED.to_owned())
    }
}
