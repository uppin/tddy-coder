//! Which daemon serves an addressed request, and the common room a request for a peer is forwarded
//! through — beside the [`EligibleDaemonSource`] it routes by. LiveKit-free: the room forwards
//! through whatever transport it was built with. A value and its routing rules; carrying a call to
//! the peer is the implementation's (`tddy_host_service::peer_forwarding`).
//!
//! Shared by the session host and the RPC families served above this crate (`tddy-daemon-rpc`),
//! so a session RPC and an exec-tool RPC addressed at the same daemon cannot disagree about who
//! owns the call.

use std::sync::Arc;

use tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config;
use tddy_daemon_kernel_api::api::peer_forwarding::{classify_peer_route, CommonRoom, PeerRoute};
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_rpc::Status;

use crate::api::multi_host::{
    DaemonInstanceId, EligibleDaemonSource, LocalOnlyEligibleDaemonSource,
};

/// This daemon's routing identity, the peers it may route to, and the common-room slot a forward
/// travels through.
///
/// Shared, not copied: `Clone` hands out the same roster and the same room, so a handler holding
/// one routes against the peers the host sees. `config` is the host's own configuration, which
/// never changes once the host is built.
#[derive(Clone)]
pub struct PeerRouting {
    config: DaemonConfig,
    eligible_daemon_source: Arc<dyn EligibleDaemonSource>,
    /// The common room a forward to a peer travels through, when this process has one.
    common_room: Option<CommonRoom>,
}

impl PeerRouting {
    /// Routing for the daemon `config` names, among the peers `eligible_daemon_source` lists.
    #[must_use]
    pub fn new(
        config: DaemonConfig,
        eligible_daemon_source: Arc<dyn EligibleDaemonSource>,
        common_room: Option<CommonRoom>,
    ) -> Self {
        Self {
            config,
            eligible_daemon_source,
            common_room,
        }
    }

    /// Routing for a daemon with no peers and no common room: this machine is the only host, named
    /// the way `config` names it — not by its hostname, which is merely the default when no
    /// `daemon_instance_id` is set.
    #[must_use]
    pub fn local_only(config: &DaemonConfig) -> Self {
        Self::new(
            config.clone(),
            Arc::new(LocalOnlyEligibleDaemonSource::for_config(config)),
            None,
        )
    }

    /// The peer daemons this one may route a request to, and their project rows.
    #[must_use]
    pub fn eligible_daemon_source(&self) -> &Arc<dyn EligibleDaemonSource> {
        &self.eligible_daemon_source
    }

    /// The common room a request is forwarded to a peer through, when configured; it carries the
    /// deadline `config.peer_forward_timeout_secs` names.
    #[must_use]
    pub fn common_room_livekit_room(&self) -> Option<&CommonRoom> {
        self.common_room.as_ref()
    }

    pub fn set_eligible_daemon_source(
        &mut self,
        eligible_daemon_source: Arc<dyn EligibleDaemonSource>,
    ) {
        self.eligible_daemon_source = eligible_daemon_source;
    }

    pub fn eligible_instance_ids(&self) -> Vec<String> {
        self.eligible_daemon_source
            .list_eligible_daemons()
            .into_iter()
            .map(|e| e.instance_id.0)
            .collect()
    }

    /// The name the eligible-daemon roster gives `instance_id`, the one a host badge shows; `None`
    /// for a daemon the roster does not list.
    ///
    /// The label is this host's to give: a row another daemon lists is labelled from this roster,
    /// never from what that daemon says about itself.
    #[must_use]
    pub fn host_label(&self, instance_id: &str) -> Option<String> {
        self.eligible_daemon_source
            .list_eligible_daemons()
            .into_iter()
            .find(|e| e.instance_id.0 == instance_id)
            .map(|e| e.label)
    }

    /// `Local` for this daemon (or no daemon named), `Forward` for an eligible peer; an unknown id
    /// is refused.
    pub fn classify_daemon_route(&self, requested_daemon: &str) -> Result<PeerRoute, Status> {
        let local_id = local_instance_id_for_config(&self.config);
        classify_peer_route(
            &local_id,
            &self.addressed_as(requested_daemon),
            &self.eligible_instance_ids(),
        )
        .map_err(|msg| {
            log::info!("daemon routing rejected: {msg}");
            Status::failed_precondition(msg)
        })
    }

    /// Route a session-scoped RPC by the daemon its `daemon_instance_id` addresses, before any
    /// session lookup — a relay holds no sessions of its own and must still be able to forward.
    ///
    /// An unaddressed request (empty id) is this daemon's to serve: that is the protocol's other
    /// spelling for "the daemon this call arrived on".
    ///
    /// Unlike [`Self::classify_daemon_route`], an unroutable id is `InvalidArgument`: the caller
    /// named a daemon that cannot serve the call, which is a bad request rather than a deployment
    /// that is not ready. Shared by every handler that routes this way — the exec tools, the
    /// worktree snapshot and the roster RPCs — so they cannot diverge over which daemon owns a
    /// session's files or its roster.
    pub fn classify_addressed_daemon_route(
        &self,
        rpc_name: &str,
        requested_daemon: &str,
    ) -> Result<PeerRoute, Status> {
        let requested_daemon = requested_daemon.trim();
        if requested_daemon.is_empty() {
            return Ok(PeerRoute::Local);
        }
        let route = classify_peer_route(
            &local_instance_id_for_config(&self.config),
            &self.addressed_as(requested_daemon),
            &self.eligible_instance_ids(),
        )
        .map_err(|msg| {
            log::info!("{rpc_name}: rejected daemon routing: {msg}");
            Status::invalid_argument(msg)
        })?;
        // A `Forward` classification is **not** a forward. One caller refuses instead of
        // forwarding — `refuse_if_addressed_at_a_peer`, which answers the two long-lived activity
        // streams `unimplemented` — so a line logged here would report a forward the daemon never
        // makes, and would double up wherever the caller logs its own. Each caller that actually
        // forwards logs it at the point it does.
        Ok(route)
    }

    /// The id a request naming `requested` is classified under: the id itself when the roster
    /// lists it, else the routing id the live host filed under it answers on.
    ///
    /// A record that outlives a process — a child's changeset naming its orchestrator's host above
    /// all — holds the **durable** id (`tddy_daemon_kernel_api::api::daemon_identity::
    /// local_base_instance_id_for_config`), while a call is
    /// addressed at the **routing** id the host's current run answers under
    /// (`local_instance_id_for_config`, suffixed when the config mints one per run). The roster
    /// knows both spellings, so a call addressed by the durable one still reaches the host that
    /// owns it — the message a child sent its orchestrator arrives after the orchestrator's daemon
    /// restarted, rather than dying as "unknown or not connected daemon_instance_id" forever. An
    /// id the roster answers neither way is kept as asked, so the refusal names what was asked for.
    fn addressed_as(&self, requested_daemon: &str) -> String {
        let requested = requested_daemon.trim();
        if self
            .eligible_instance_ids()
            .iter()
            .any(|id| id == requested)
        {
            return requested.to_string();
        }
        self.eligible_daemon_source
            .routing_instance_id_of(&DaemonInstanceId(requested.to_string()))
            .map(|routed| routed.0)
            .unwrap_or_else(|| requested.to_string())
    }

    /// The common room a forward for `rpc_name` travels through, or a precondition failure without
    /// one.
    pub fn common_room_slot(&self, rpc_name: &str) -> Result<&CommonRoom, Status> {
        self.common_room.as_ref().ok_or_else(|| {
            Status::failed_precondition(format!(
                "cannot forward {rpc_name}: this process has no LiveKit common-room connection (configure livekit.common_room with url, api_key, api_secret)"
            ))
        })
    }
}
