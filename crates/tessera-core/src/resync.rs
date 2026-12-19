// SPDX-License-Identifier: GPL-3.0-or-later
//! Whether the session may act on its last snapshot.

/// A validade do snapshot da sessão.
///
/// Esta máquina tem dois estados e duas transições, e nada varia por estado.
///
/// Uma sessão invalidada não deve despachar nenhuma mutação a partir de um
/// snapshot desatualizado. Ela continua observando e espera um snapshot
/// completo e validado da época atual.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SessionValidity {
    /// The last snapshot is current state.
    #[default]
    Current,
    /// The session was invalidated and no validated snapshot has arrived since.
    ResyncRequired,
}

impl SessionValidity {
    /// The backend invalidated the session.
    pub fn invalidate(&mut self) {
        *self = Self::ResyncRequired;
    }

    /// A validated snapshot of the current epoch arrived, or the backend was re-opened.
    pub fn validate(&mut self) {
        *self = Self::Current;
    }

    /// Whether nothing may be dispatched until the next validated snapshot.
    pub const fn resync_required(self) -> bool {
        matches!(self, Self::ResyncRequired)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalidation_holds_until_a_validated_snapshot() {
        let mut validity = SessionValidity::default();
        assert!(!validity.resync_required());
        validity.invalidate();
        validity.invalidate();
        assert!(validity.resync_required());
        validity.validate();
        assert!(!validity.resync_required());
    }
}
