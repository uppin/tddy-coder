//! Telling a running server its root's settings again, after the files they are made from changed.
//!
//! A server takes its `initializationOptions` once. It takes them again the way it takes any change
//! of configuration: told that it changed, it asks for its settings with `workspace/configuration`.

use std::path::Path;
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use tokio::sync::watch;

use super::LspClient;
use crate::allowlist::LaunchSpec;
use crate::error::LspError;
use crate::root_settings::RootDescription;
use crate::spawn_observer::SpawnObserver;

/// What the server's `workspace/configuration` requests are answered from.
pub(super) struct Configuration {
    settings: Mutex<Value>,
    /// How many of those requests have been answered.
    answered: watch::Sender<u64>,
}

impl Configuration {
    pub(super) fn new(settings: Value) -> Arc<Self> {
        Arc::new(Self {
            settings: Mutex::new(settings),
            answered: watch::Sender::new(0),
        })
    }

    pub(super) fn settings(&self) -> Value {
        self.settings.lock().unwrap().clone()
    }

    /// An answer has been written to the server.
    pub(super) fn note_answered(&self) {
        self.answered.send_modify(|answered| *answered += 1);
    }
}

impl LspClient {
    /// Keep what made this server's settings for `root`, so they can be made again.
    pub(crate) fn follow_root(
        &self,
        spec: &LaunchSpec,
        root: &Path,
        observer: Option<Arc<dyn SpawnObserver>>,
    ) {
        if let Some(description) = RootDescription::of(spec, root, observer) {
            // Set once, by the server's own body, before the client is handed out.
            let _ = self.root_description.set(description);
        }
    }

    /// Make the root's settings again, and give them to the server when they differ from what it
    /// holds. Returns whether it was told: `false` where the launch's settings are the same for every
    /// root, or nothing changed.
    ///
    /// Returning means the server has been answered, so a request made next is read after its new
    /// settings. It does not mean the server has finished loading what they describe.
    ///
    /// # Errors
    ///
    /// [`LspError::Protocol`] when the settings cannot be made, or the server does not ask for them
    /// within the request timeout; a notification the server can no longer be sent is refused as
    /// [`Self::notify_raw`] refuses it.
    pub async fn describe_root_again(&self) -> Result<bool, LspError> {
        let Some(description) = self.root_description.get() else {
            return Ok(false);
        };
        let described = description.again().await.map_err(|reason| {
            LspError::Protocol(format!(
                "the server's settings for this workspace could not be made again: {reason}"
            ))
        })?;
        let Some(described) = described else {
            return Ok(false);
        };
        *self.configuration.settings.lock().unwrap() = described.configuration.clone();
        let mut answered = self.configuration.answered.subscribe();
        self.notify(
            "workspace/didChangeConfiguration",
            json!({ "settings": Value::Null }),
        )?;
        match tokio::time::timeout(self.request_timeout(), answered.changed()).await {
            Ok(Ok(())) => {
                description.now_holds(described);
                Ok(true)
            }
            // This client holds the sender, so the wait only ever ends at its bound.
            Ok(Err(_)) | Err(_) => Err(LspError::Protocol(format!(
                "the server was told its configuration changed and did not ask for it within {:?}",
                self.request_timeout()
            ))),
        }
    }
}
