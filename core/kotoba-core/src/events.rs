//! Events the core pushes to the UI through one foreign callback ([`CoreListener`]).
//!
//! The UI registers a listener with `KotobaCore::set_listener`; the core calls
//! [`CoreListener::on_event`] from whichever background thread produced the event, so the
//! platform code must hop to its main thread before touching UI state.

use std::sync::{Arc, RwLock};

use crate::model::UserSettings;
use crate::session::SessionState;
use crate::sync::SyncStatus;

/// Something the UI should react to.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum CoreEvent {
    /// Signed in / out, user or server changed. `state.session_expired` is set when the server
    /// rejected the refresh token (the login screen shows a notice).
    SessionChanged { state: SessionState },
    /// The user's settings changed (local edit, or a newer copy from /sync or /me).
    SettingsChanged { settings: UserSettings },
    /// Sync phase, pending review count, last sync time or last error changed.
    SyncStatusChanged { status: SyncStatus },
    /// Local review data changed (grading, undo, sync): review counts should be reloaded.
    ReviewDataChanged,
    /// Words, grammar or sources changed through this device (add / edit / delete / mark
    /// known): word, grammar, source and level lists should be reloaded.
    LibraryChanged,
}

/// Implemented by the platform (Kotlin / Swift) to receive [`CoreEvent`]s.
#[uniffi::export(with_foreign)]
pub trait CoreListener: Send + Sync {
    fn on_event(&self, event: CoreEvent);
}

/// Holds the registered listener; cheap to share.
#[derive(Default)]
pub struct EventHub {
    listener: RwLock<Option<Arc<dyn CoreListener>>>,
}

impl EventHub {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn set_listener(&self, listener: Option<Arc<dyn CoreListener>>) {
        *self.listener.write().unwrap_or_else(|p| p.into_inner()) = listener;
    }

    /// Delivers `event` to the listener, if any (never blocks on the UI).
    pub fn emit(&self, event: CoreEvent) {
        let listener = self.listener.read().unwrap_or_else(|p| p.into_inner()).clone();
        if let Some(l) = listener {
            l.on_event(event);
        }
    }
}

impl std::fmt::Debug for EventHub {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EventHub").finish_non_exhaustive()
    }
}
