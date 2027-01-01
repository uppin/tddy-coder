//! One pass over the log: where its records go, how they are batched per host, and how a
//! batch is taken — the cursors, the lost count and the destination groups. Split from
//! `notification_relay` by its file gate
//! (`docs/dev/changesets/2026-11-30-watch-any-activity.md`), and re-exported types keep their
//! paths through the parent.
//!
//! The methods are [`NotificationRelay`]'s — an `impl` of the parent's type; the parent's private
//! fields are visible here, a submodule seeing its ancestors' private items.

use std::collections::{BTreeMap, HashMap};
use std::sync::PoisonError;

use super::{
    Destination, HeldRecord, NotificationRelay, RelayRequest, RelayedRecord, MAX_RECORDS_PER_BATCH,
    RELAY_CALL_DEADLINE,
};

/// Where one record goes, and whose it is.
#[derive(Debug, Clone)]
pub(super) struct Route {
    os_user: String,
    destinations: Vec<Destination>,
}

impl Route {
    fn names(&self, host: &str) -> bool {
        self.destinations.iter().any(|(h, _)| h == host)
    }
}

/// The window one pass read: the `seq` of its oldest and newest records.
#[derive(Debug, Clone, Copy)]
struct Window {
    oldest_kept: Option<u64>,
    newest: Option<u64>,
}

/// `batch`'s records in the log's own JSON, each with the session it is relayed for.
fn relayed_records(batch: &[&(HeldRecord, String)]) -> Result<Vec<RelayedRecord>, String> {
    batch
        .iter()
        .map(|(held, anchor)| {
            crate::api::project_notifications::record_json(&held.record)
                .map(|json| RelayedRecord {
                    record_json: json.to_string(),
                    anchor_session_id: anchor.clone(),
                })
                .map_err(|e| format!("serialize a record: {e}"))
        })
        .collect()
}

/// What one pass over the logs left.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct PassOutcome {
    /// Some host did not take what it was sent: try again after the retry delay.
    pub(super) failed: bool,
    /// Some batch was taken and more may wait: pass again at once.
    pub(super) progressed: bool,
}

impl NotificationRelay {
    /// Note where `held`, just appended to `project_id`, must go.
    pub(super) fn note(&self, project_id: &str, held: &HeldRecord) {
        let destinations = self.destinations_of(project_id, held);
        if destinations.is_empty() {
            return;
        }
        self.lock_routes()
            .entry(project_id.to_string())
            .or_default()
            .insert(
                held.record.seq,
                Route {
                    os_user: held.os_user.clone(),
                    destinations,
                },
            );
    }

    pub(super) fn lock_routes(
        &self,
    ) -> std::sync::MutexGuard<'_, HashMap<String, BTreeMap<u64, Route>>> {
        self.routes.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// One pass: every project's pending records, batched per host.
    pub(super) async fn pass(&self) -> PassOutcome {
        let mut outcome = PassOutcome::default();
        for project_id in self.log.project_ids() {
            let (held, oldest_kept) = self.log.held_records(&project_id);
            let window = Window {
                oldest_kept,
                newest: held.last().map(|held| held.record.seq),
            };
            let by_host = self.route(&project_id, held);
            for (host, routed) in by_host.iter() {
                match self
                    .send_next_batch(&project_id, host, routed, window)
                    .await
                {
                    Ok(true) => outcome.progressed = true,
                    Ok(false) => {}
                    Err(reason) => {
                        log::info!(
                            target: "tddy_session_activity::notification_relay",
                            "host {host} did not take project {project_id}'s relayed records: {reason}"
                        );
                        outcome.failed = true;
                    }
                }
            }
            self.forget_taken_routes(&project_id);
        }
        outcome
    }

    /// The window's records grouped by the other host each was routed to, with the session there;
    /// and every host still owed an evicted record, with nothing to send.
    fn route(
        &self,
        project_id: &str,
        held: Vec<HeldRecord>,
    ) -> BTreeMap<String, Vec<(HeldRecord, String)>> {
        let routes = self.lock_routes();
        let Some(routes) = routes.get(project_id) else {
            return BTreeMap::new();
        };
        let mut by_host: BTreeMap<String, Vec<(HeldRecord, String)>> = BTreeMap::new();
        for route in routes.values() {
            for (host, _) in &route.destinations {
                by_host.entry(host.clone()).or_default();
            }
        }
        for record in held {
            let Some(route) = routes.get(&record.record.seq) else {
                continue;
            };
            for (host, anchor) in &route.destinations {
                by_host
                    .entry(host.clone())
                    .or_default()
                    .push((record.clone(), anchor.clone()));
            }
        }
        by_host
    }

    /// The records routed to `host` past `cursor` that the window evicted before they were sent:
    /// how many, and the OS user of the first.
    fn evicted_unsent(
        &self,
        project_id: &str,
        host: &str,
        cursor: u64,
        window: Window,
    ) -> (u64, Option<String>) {
        // An empty window evicted everything it ever held.
        let below = window.oldest_kept.unwrap_or(u64::MAX);
        self.lock_routes()
            .get(project_id)
            .map_or((0, None), |routes| {
                let from = cursor.saturating_add(1);
                if from >= below {
                    return (0, None);
                }
                let evicted: Vec<&Route> = routes
                    .range(from..below)
                    .map(|(_, route)| route)
                    .filter(|route| route.names(host))
                    .collect();
                (
                    evicted.len() as u64,
                    evicted.first().map(|route| route.os_user.clone()),
                )
            })
    }

    /// Drop the routes every host they name has taken.
    fn forget_taken_routes(&self, project_id: &str) {
        let cursors = self.lock_state().cursors.clone();
        if let Some(routes) = self.lock_routes().get_mut(project_id) {
            routes.retain(|seq, route| {
                route.destinations.iter().any(|(host, _)| {
                    cursors
                        .get(&(project_id.to_string(), host.clone()))
                        .is_none_or(|cursor| cursor < seq)
                })
            });
        }
    }

    /// The cursor of `key`, created at the first of `routed` for a host first concerned now.
    fn cursor_of(&self, key: &(String, String), routed: &[(HeldRecord, String)]) -> u64 {
        let mut state = self.lock_state();
        if let Some(cursor) = state.cursors.get(key) {
            return *cursor;
        }
        let (project_id, host) = key;
        let first_routed = self.lock_routes().get(project_id).and_then(|routes| {
            routes
                .iter()
                .find(|(_, route)| route.names(host))
                .map(|(seq, _)| *seq)
        });
        let start = first_routed
            .or_else(|| routed.first().map(|(held, _)| held.record.seq))
            .map_or(0, |seq| seq.saturating_sub(1));
        state.cursors.insert(key.clone(), start);
        drop(state);
        self.persist_best_effort();
        start
    }

    /// Move `key`'s cursor to `through`, never back; persisted when `persist`.
    fn advance(&self, key: (String, String), through: u64, persist: bool) {
        {
            let mut state = self.lock_state();
            let at = state.cursors.entry(key).or_insert(0);
            *at = (*at).max(through);
        }
        if persist {
            self.persist_best_effort();
        }
    }

    /// Send `host` the next batch of `routed` past its cursor; `Ok(true)` when one was taken (or
    /// skipped for good), so another may follow at once.
    async fn send_next_batch(
        &self,
        project_id: &str,
        host: &str,
        routed: &[(HeldRecord, String)],
        window: Window,
    ) -> Result<bool, String> {
        let key = (project_id.to_string(), host.to_string());
        let cursor = self.cursor_of(&key, routed);
        let pending: Vec<&(HeldRecord, String)> = routed
            .iter()
            .filter(|(held, _)| held.record.seq > cursor)
            .collect();
        let (lost, lost_os_user) = self.evicted_unsent(project_id, host, cursor, window);
        let os_user = pending
            .first()
            .map(|(held, _)| held.os_user.clone())
            .or(lost_os_user);
        // A destination off the roster cannot take anything: waited out, then reported to the
        // watches that follow its sessions, and retried after the delay a failed send takes.
        if !self.ports.on_roster(host) {
            if let Some(os_user) = os_user {
                self.note_host_failure(
                    project_id,
                    host,
                    &os_user,
                    super::reports::HostRelayFailure::Unreachable,
                );
            }
            return Err(format!("host {host} is on no roster of live hosts"));
        }
        self.note_host_reachable(host);
        let Some((first, _)) = pending.first() else {
            if let (true, Some(os_user)) = (lost > 0, os_user.as_deref()) {
                // Owed only records the window has evicted: say so, and move past them.
                return self
                    .report_only_lost(key, host, os_user, lost, window)
                    .await
                    .map(|()| true);
            }
            return Ok(false);
        };
        let os_user = first.os_user.clone();
        let batch: Vec<&(HeldRecord, String)> = pending
            .iter()
            .copied()
            .take_while(|(held, _)| held.os_user == os_user)
            .take(MAX_RECORDS_PER_BATCH)
            .collect();
        let through_seq = batch.last().map_or(cursor, |(held, _)| held.record.seq);
        let Some(github_user) = self.ports.github_user_of(&os_user) else {
            // Nobody on any host can be this user's: there is no one to deliver these to.
            log::warn!(
                target: "tddy_session_activity::notification_relay",
                "OS user {os_user} maps to no GitHub login here; {} of its records for host {host} are not relayed",
                batch.len()
            );
            self.advance(key, through_seq, true);
            return Ok(true);
        };
        let request = RelayRequest {
            origin_daemon_instance_id: self.ports.local_instance_id(),
            project_id: project_id.to_string(),
            github_user,
            records: relayed_records(&batch)?,
            // What the window evicted, owed to this host, before it was relayed: counted, never
            // skipped silently.
            lost,
            through_seq,
        };
        let answer = tokio::time::timeout(RELAY_CALL_DEADLINE, self.ports.relay(host, &request))
            .await
            .map_err(|_| format!("host {host} did not answer within {RELAY_CALL_DEADLINE:?}"));
        match answer {
            Ok(Ok(_ack)) => {
                self.note_host_reachable(host);
                // A send of this host's succeeded: it can relay, and a later `unknown tool`
                // answer is a new episode, reported again.
                self.unreachable
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .cannot_relay_reported
                    .remove(host);
                self.advance(key, through_seq, true);
                Ok(true)
            }
            Ok(Err(reason)) => {
                // An answer naming the internal tool as unknown is a peer built before the relay
                // existed: told to the watches that follow its sessions, once per episode.
                if reason.contains("unknown tool") {
                    self.note_host_failure(
                        project_id,
                        host,
                        &os_user,
                        super::reports::HostRelayFailure::CannotRelay {
                            answered: reason.clone(),
                        },
                    );
                }
                Err(reason)
            }
            Err(timeout) => Err(timeout),
        }
    }

    /// Tell `host` that `lost` of its records were evicted before they could be relayed, when it is
    /// owed nothing the window still holds.
    async fn report_only_lost(
        &self,
        key: (String, String),
        host: &str,
        os_user: &str,
        lost: u64,
        window: Window,
    ) -> Result<(), String> {
        let through_seq = match window.oldest_kept {
            Some(oldest) => oldest.saturating_sub(1),
            None => window.newest.unwrap_or(0),
        };
        let Some(github_user) = self.ports.github_user_of(os_user) else {
            self.advance(key, through_seq, true);
            return Ok(());
        };
        let request = RelayRequest {
            origin_daemon_instance_id: self.ports.local_instance_id(),
            project_id: key.0.clone(),
            github_user,
            records: Vec::new(),
            lost,
            through_seq,
        };
        tokio::time::timeout(RELAY_CALL_DEADLINE, self.ports.relay(host, &request))
            .await
            .map_err(|_| format!("host {host} did not answer within {RELAY_CALL_DEADLINE:?}"))??;
        self.advance(key, through_seq, true);
        Ok(())
    }
}
