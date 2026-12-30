//! Session-action extension point: the process-wide slot for the [`SessionActionEngine`] that
//! answers the relay's `list-actions` and `invoke-action` verbs.
//!
//! The port is the session store's interface; the program that hosts a relay registers an engine.

use std::sync::{Arc, OnceLock};

use tddy_session_store_api::api::session_actions::SessionActionEngine;

static REGISTERED: OnceLock<Arc<dyn SessionActionEngine>> = OnceLock::new();

/// Register the process-wide session-action engine. The first registration wins.
pub fn register_session_action_engine(engine: Arc<dyn SessionActionEngine>) {
    let _ = REGISTERED.set(engine);
}

/// The registered engine, if any.
pub fn session_action_engine() -> Option<Arc<dyn SessionActionEngine>> {
    REGISTERED.get().cloned()
}
