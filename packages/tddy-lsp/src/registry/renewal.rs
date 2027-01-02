//! Replacing a running server by one that is told what its root is now.
//!
//! A server takes the description of its root when it starts. It could be given another one, and
//! would load it, but rust-analyzer keeps everything it ever analysed: what it knew of the old
//! description stays in memory beside the new. A fresh server loads the same description and holds
//! nothing else, and the old one's memory is the system's again before the fresh one starts.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

use serde_json::Value;
use tddy_lsp_api::api::LspKey;
use tddy_task_api::api::Tasks;
use tokio::sync::Mutex;

use super::{LspRegistry, LspService, ServiceEntry, SpawnGate};
use crate::allowlist::{LaunchSpec, LspAllowList};
use crate::client::LspClient;
use crate::error::LspError;
use crate::spawn_observer::SpawnObserver;

/// What a client needs to have its server replaced.
pub(crate) struct Renewal {
    registry: HeldRegistry,
    key: LspKey,
    /// The `initializationOptions` the server was started with.
    told: Value,
    /// Whether another server has been put in its place.
    replaced: AtomicBool,
}

/// A registry as its own clients hold it: it holds them, so they do not keep it.
struct HeldRegistry {
    allow: LspAllowList,
    tasks: Weak<dyn Tasks>,
    services: Weak<Mutex<HashMap<LspKey, ServiceEntry>>>,
    spawn_gates: Weak<Mutex<HashMap<LspKey, SpawnGate>>>,
    idle_timeout: Duration,
    spawn_observer: Option<Arc<dyn SpawnObserver>>,
}

impl HeldRegistry {
    fn of(registry: &LspRegistry) -> Self {
        Self {
            allow: registry.allow.clone(),
            tasks: Arc::downgrade(&registry.tasks),
            services: Arc::downgrade(&registry.services),
            spawn_gates: Arc::downgrade(&registry.spawn_gates),
            idle_timeout: registry.idle_timeout,
            spawn_observer: registry.spawn_observer.clone(),
        }
    }

    fn registry(&self) -> Option<LspRegistry> {
        Some(LspRegistry {
            allow: self.allow.clone(),
            tasks: self.tasks.upgrade()?,
            services: self.services.upgrade()?,
            spawn_gates: self.spawn_gates.upgrade()?,
            idle_timeout: self.idle_timeout,
            spawn_observer: self.spawn_observer.clone(),
        })
    }
}

impl LspClient {
    /// Keep what replaces this client's server: `registry`, which started it for `key`, having
    /// `told` it that.
    pub(super) fn renewed_through(&self, registry: &LspRegistry, key: LspKey, told: Value) {
        // Set once, before the client is handed out.
        let _ = self.renewal.set(Renewal {
            registry: HeldRegistry::of(registry),
            key,
            told,
            replaced: false.into(),
        });
    }

    /// Make the root's settings again and, when they are not the ones this server was started with,
    /// stop it and start another with them. Returns the client of the server that took its place, or
    /// `None` where this one stays: nothing changed, or its settings are the same for every root.
    ///
    /// The old server has ended when this returns, and with it every request still put to it. The new
    /// one has answered its handshake and is loading.
    ///
    /// # Errors
    ///
    /// [`LspError::ServerNotStarted`] when the settings cannot be made, which leaves this server
    /// running, or the new server does not start; [`LspError::Protocol`] when the registry that
    /// started this one is gone.
    pub async fn renew(&self) -> Result<Option<Arc<LspClient>>, LspError> {
        let Some(renewal) = self.renewal.get() else {
            return Ok(None);
        };
        let registry = renewal.registry.registry().ok_or_else(|| {
            LspError::Protocol(
                "the registry that started this server is gone, so nothing can replace it"
                    .to_string(),
            )
        })?;
        let launch = registry.launch_at(&renewal.key).await?;
        if launch.initialization_options == renewal.told {
            return Ok(None);
        }
        renewal.replaced.store(true, Ordering::SeqCst);
        // A task of its own, so that a caller that stops waiting leaves either server registered,
        // never one that is running and that nothing would ever stop.
        let key = renewal.key.clone();
        let started = tokio::spawn(async move { registry.replace(key, launch).await })
            .await
            .map_err(|ended| LspError::Io(format!("replacing the server ended early: {ended}")))?;
        let fresh = Arc::clone(&started?.client);
        fresh.set_request_timeout(self.request_timeout());
        Ok(Some(fresh))
    }

    /// Whether [`Self::renew`] has put another server in this one's place, which is then why a
    /// request to this one failed.
    pub fn was_replaced(&self) -> bool {
        self.renewal
            .get()
            .is_some_and(|renewal| renewal.replaced.load(Ordering::SeqCst))
    }
}

impl LspRegistry {
    /// Stop `key`'s server, then start one with `launch`. Whoever asks for `key` meanwhile waits for
    /// the new one.
    async fn replace(&self, key: LspKey, launch: LaunchSpec) -> Result<Arc<LspService>, LspError> {
        let gate = self.spawn_gate(&key).await;
        let spawning = gate.lock().await;
        self.stop(&key).await;
        let started = self.spawn_settled(key.clone(), launch).await;
        drop(spawning);
        self.release_spawn_gate(&key, gate).await;
        started
    }

    /// Stop `key`'s server and wait until its process has ended.
    async fn stop(&self, key: &LspKey) {
        let Some((service, _)) = self.services.lock().await.remove(key) else {
            return;
        };
        let LspService { task_id, .. } = &*service;
        let running = self.tasks.get(task_id).await;
        self.tasks.cancel_task(task_id).await;
        if let Some(running) = running {
            // An error means the task's own end of this is gone, so the task is too.
            let _ = running
                .status_watch()
                .wait_for(|status| status.is_terminal())
                .await;
        }
    }
}
