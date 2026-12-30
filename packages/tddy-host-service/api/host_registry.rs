//! What is remembered about the hosts a daemon has seen, and the port that records them.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::api::multi_host::{DaemonInstanceId, EligibleDaemonInfo};

/// What is remembered about a host between sightings.
///
/// Field names are the persisted JSON keys — renaming one silently drops that column for every
/// already-recorded host, which reads as "tddy forgot", so treat them as a format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KnownHost {
    /// The durable host id (the un-suffixed one), not the per-process instance id.
    pub instance_id: String,
    pub label: String,
    /// First sighting. Never re-stamped — that is what makes "known since" meaningful.
    pub first_seen_unix_ms: i64,
    /// Most recent sighting that changed anything, or the moment of departure.
    pub last_seen_unix_ms: i64,
    #[serde(default)]
    pub repos_base_path: String,
    #[serde(default)]
    pub max_attachment_bytes: u64,
}

/// A host as the Hosts screen reads it: what was remembered, plus liveness resolved at call time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnownHostView {
    pub host: KnownHost,
    /// Present in the live roster at the moment of the call. Never persisted.
    pub online: bool,
    /// This entry is the daemon serving the call.
    pub is_local: bool,
}

/// Everything a sighting can tell us about a host.
///
/// The optional columns say *not observed* in the type rather than in a comment: a roster row
/// carries an id and a label and nothing else, and an absent `repos_base_path` must never blank one
/// a richer sighting already recorded. It also leaves `Some(0)` free to mean a genuine zero.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostSighting {
    /// The durable host id this sighting is recorded under.
    pub instance_id: DaemonInstanceId,
    pub label: String,
    pub repos_base_path: Option<String>,
    pub max_attachment_bytes: Option<u64>,
}

impl HostSighting {
    /// A sighting carrying only what a roster row knows: the host's id and its label.
    #[must_use]
    pub fn named(instance_id: DaemonInstanceId, label: impl Into<String>) -> Self {
        Self {
            instance_id,
            label: label.into(),
            repos_base_path: None,
            max_attachment_bytes: None,
        }
    }
}

/// Records sightings durably and reports what has been seen.
///
/// A trait so the RPC layer can be handed a deterministic double, the way `HostStats` is — see
/// `DaemonSessionHost::with_host_stats`.
pub trait HostRegistry: Send + Sync {
    /// Record one whole snapshot: everyone visible now, and everyone who has stopped being visible.
    ///
    /// The batch is the primitive rather than a convenience over the singular calls, because the
    /// discovery path produces snapshots — recording a three-peer room one peer at a time would be
    /// three read-modify-write-fsync cycles for one observation, several times a second, forever.
    ///
    /// Returns the write failure rather than swallowing it: a registry that cannot persist is
    /// misreporting its own contract, and the caller decides how loudly to say so.
    fn record_snapshot(
        &self,
        seen: &[HostSighting],
        departed: &[DaemonInstanceId],
        now_unix_ms: i64,
    ) -> Result<(), String>;

    /// Record that `sighting` is present now.
    ///
    /// Creates the entry on first sight (stamping both timestamps) or refreshes the mutable columns
    /// on a later one. `first_seen_unix_ms` is never re-stamped.
    fn record_sighting(&self, sighting: &HostSighting, now_unix_ms: i64) -> Result<(), String> {
        self.record_snapshot(std::slice::from_ref(sighting), &[], now_unix_ms)
    }

    /// Stamp `last_seen` for a host that has stopped being visible. **Never removes the entry.**
    ///
    /// A host absent from the registry is ignored: forgetting is the one thing this type does not do,
    /// and inventing an entry for a departure we never saw arrive would be a fabricated sighting.
    fn record_departure(
        &self,
        instance_id: &DaemonInstanceId,
        now_unix_ms: i64,
    ) -> Result<(), String> {
        self.record_snapshot(&[], std::slice::from_ref(instance_id), now_unix_ms)
    }

    /// Every host ever recorded, with liveness resolved against `live_roster`.
    ///
    /// `live_roster` is the authority on `online`; the registry is the authority on existence. A host
    /// in the roster but not yet recorded still appears — the roster is a sighting in its own right,
    /// and omitting it would hide a reachable machine. `live_roster` rows are keyed by **durable**
    /// host id, the same key the registry stores, so the intersection is a straight comparison.
    ///
    /// `local` is the serving daemon's own account of itself, and the row for it is guaranteed: it
    /// is, demonstrably, right here answering, so it can never legitimately be missing however
    /// little the file has managed to record. Building that row here rather than in the handler
    /// keeps the whole registry-plus-roster join in one place.
    fn known_hosts(
        &self,
        live_roster: &[EligibleDaemonInfo],
        local: &HostSighting,
        now_unix_ms: i64,
    ) -> Vec<KnownHostView>;
}

/// Milliseconds since the Unix epoch as the `i64` a sighting row is stamped with.
///
/// The value itself comes from [`tddy_daemon_kernel_api::api::now_unix_ms`]; only the two things the shared
/// helper deliberately does not carry are here. The registry's rows are `i64`, not `u64` — so a
/// clock past `i64::MAX` saturates rather than wrapping into a negative "last seen". And the
/// pre-1970 refusal stays at this call site because it is a *diagnostic*, not a value: a clock
/// before 1970 stamps every row "20000 days ago", which reads as data loss rather than as the
/// misconfigured clock it is, and only the registry has the context to say so. That diagnostic costs
/// a second read of the clock, because the shared helper reports a pre-1970 clock as `0` rather than
/// as an error and there is nothing left to diagnose by the time it returns.
#[must_use]
pub fn now_unix_ms() -> i64 {
    if let Err(e) = SystemTime::now().duration_since(UNIX_EPOCH) {
        log::warn!("host registry: the system clock is before the Unix epoch ({e}); stamping 0");
        return 0;
    }
    i64::try_from(tddy_daemon_kernel_api::api::now_unix_ms()).unwrap_or(i64::MAX)
}
