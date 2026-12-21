use crate::session_list_feed::feed_lock;
use crate::session_list_feed::BroadcastItem;
use crate::session_list_feed::FeedState;
use crate::session_list_feed::SessionListFeed;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tddy_service::proto::session::session_list_event::Event;
use tddy_service::proto::session::{
    SessionEntry, SessionListEvent, SessionRemoved, SessionStartEntry, SessionStartRemoved,
    UnreachableSessionHost, UnreachableSessionHosts,
};

use crate::session_list_starts::{any_start_running, starts_still_becoming_sessions};

pub(crate) struct PeerPacingState {
    pub(crate) next_due: tokio::time::Instant,
    pub(crate) interval: Duration,
}

fn key(entry: &SessionEntry) -> (String, String) {
    (entry.daemon_instance_id.clone(), entry.session_id.clone())
}

fn diff_events(old: &[SessionEntry], new: &[SessionEntry], is_peer: bool) -> Vec<BroadcastItem> {
    let old_map: HashMap<(String, String), &SessionEntry> =
        old.iter().map(|e| (key(e), e)).collect();
    let new_keys: std::collections::HashSet<(String, String)> = new.iter().map(key).collect();
    let mut events = Vec::new();
    for entry in new {
        match old_map.get(&key(entry)) {
            Some(prev) if *prev == entry => {}
            _ => events.push((
                SessionListEvent {
                    event: Some(Event::Upsert(entry.clone())),
                },
                is_peer,
            )),
        }
    }
    for entry in old {
        if !new_keys.contains(&key(entry)) {
            events.push((
                SessionListEvent {
                    event: Some(Event::Removed(SessionRemoved {
                        session_id: entry.session_id.clone(),
                        daemon_instance_id: entry.daemon_instance_id.clone(),
                    })),
                },
                is_peer,
            ));
        }
    }
    events
}

/// Whether `event` carries a start, which a watcher that did not ask for starts never sees.
pub(crate) fn is_start_event(event: &SessionListEvent) -> bool {
    matches!(
        event.event,
        Some(Event::StartUpsert(_) | Event::StartRemoved(_))
    )
}

fn start_key(entry: &SessionStartEntry) -> (String, String) {
    (entry.daemon_instance_id.clone(), entry.task_id.clone())
}

fn diff_start_events(
    old: &[SessionStartEntry],
    new: &[SessionStartEntry],
    is_peer: bool,
) -> Vec<BroadcastItem> {
    let old_map: HashMap<(String, String), &SessionStartEntry> =
        old.iter().map(|e| (start_key(e), e)).collect();
    let new_keys: std::collections::HashSet<(String, String)> = new.iter().map(start_key).collect();
    let mut events = Vec::new();
    for entry in new {
        match old_map.get(&start_key(entry)) {
            Some(prev) if *prev == entry => {}
            _ => events.push((
                SessionListEvent {
                    event: Some(Event::StartUpsert(entry.clone())),
                },
                is_peer,
            )),
        }
    }
    for entry in old {
        if !new_keys.contains(&start_key(entry)) {
            events.push((
                SessionListEvent {
                    event: Some(Event::StartRemoved(SessionStartRemoved {
                        task_id: entry.task_id.clone(),
                        daemon_instance_id: entry.daemon_instance_id.clone(),
                    })),
                },
                is_peer,
            ));
        }
    }
    events
}

fn send_all(feed: &SessionListFeed, events: Vec<BroadcastItem>) {
    for item in events {
        let _ = feed.tx.send(item);
    }
}

async fn list_own(feed: &Arc<SessionListFeed>) {
    // This host's starts, listed beside its sessions when the feed has a lister; a failed
    // start listing keeps the previous starts rather than dropping them from every list.
    let starts = match &feed.starts {
        Some(lister) => match lister.list_starts().await {
            Ok(starts) => Some(starts),
            Err(status) => {
                log::warn!(
                    target: "tddy_agent_launch::session_list_feed",
                    "WatchSessions: listing this host's starts failed: {status}"
                );
                None
            }
        },
        None => None,
    };
    match feed.own.list_own().await {
        Ok(new) => {
            feed.own_listing_failures
                .store(0, std::sync::atomic::Ordering::Release);
            feed.clear_broken();
            let mut state = feed_lock(&feed.state);
            let mut events = diff_events(&state.own, &new, false);
            if let Some(starts) = starts {
                let starts = starts_still_becoming_sessions(starts, &new);
                events.extend(diff_start_events(&state.starts, &starts, false));
                state.starts = starts;
            }
            state.own = new;
            // Broadcast while holding the lock so a snapshot cannot
            // interleave between the state update and its events. The listing's
            // generation is bumped under the same lock, so a watcher woken by it
            // snapshots the state this listing just wrote.
            send_all(feed, events);
            // Bind the generation before sending: a `borrow()` held across the
            // `send_replace` would hold the watch's read lock against its own write lock.
            let listed = *feed.listing_generation.borrow();
            feed.listing_generation.send_replace(listed + 1);
        }
        Err(status) => {
            log::warn!(
                target: "tddy_agent_launch::session_list_feed",
                "WatchSessions: listing this host's sessions failed: {status}"
            );
            let failures = feed
                .own_listing_failures
                .fetch_add(1, std::sync::atomic::Ordering::AcqRel)
                + 1;
            // One failed listing may be a passing hiccup — the next fallback retries it,
            // and the watchers' list only lags. A second consecutive failure means the
            // feed can no longer vouch for the list it pushed: the watchers are told,
            // instead of being left on a quiet stream showing a stale list.
            if failures >= CONSECUTIVE_FAILURES_THAT_BREAK_THE_WATCHERS {
                feed.break_watchers(&format!(
                    "the WatchSessions feed cannot list this host's sessions: {status}"
                ));
            }
        }
    }
}

/// Failed listings of this host in a row that break the feed's watchers: one may pass; a
/// second says the feed cannot list.
const CONSECUTIVE_FAILURES_THAT_BREAK_THE_WATCHERS: usize = 2;

fn peer_entries(state: &FeedState, peer: &str) -> Vec<SessionEntry> {
    state
        .peer_groups
        .iter()
        .find(|(id, _)| id == peer)
        .map(|(_, entries)| entries.clone())
        .unwrap_or_default()
}

fn set_peer_entries(state: &mut FeedState, peer: &str, entries: Vec<SessionEntry>) {
    if let Some((_, slot)) = state.peer_groups.iter_mut().find(|(id, _)| id == peer) {
        *slot = entries;
    } else {
        state.peer_groups.push((peer.to_string(), entries));
    }
}

fn peer_starts(state: &FeedState, peer: &str) -> Vec<SessionStartEntry> {
    state
        .peer_starts
        .iter()
        .find(|(id, _)| id == peer)
        .map(|(_, entries)| entries.clone())
        .unwrap_or_default()
}

fn set_peer_starts(state: &mut FeedState, peer: &str, entries: Vec<SessionStartEntry>) {
    if let Some((_, slot)) = state.peer_starts.iter_mut().find(|(id, _)| id == peer) {
        *slot = entries;
    } else {
        state.peer_starts.push((peer.to_string(), entries));
    }
}

/// List one peer once. Returns whether its answer changed, and whether it holds a running start.
async fn list_peer(feed: &Arc<SessionListFeed>, peer: &str) -> PeerOutcome {
    let include_starts = feed.start_watcher_count() > 0;
    match feed.peers.list_peer(peer, include_starts).await {
        Ok(listing) => {
            let new = listing.sessions;
            let mut state = feed_lock(&feed.state);
            let old = peer_entries(&state, peer);
            let mut changed = old != new;
            let mut events = diff_events(&old, &new, true);
            let mut has_running_start = false;
            if include_starts {
                let starts = starts_still_becoming_sessions(listing.starts, &new);
                let old_starts = peer_starts(&state, peer);
                changed |= old_starts != starts;
                has_running_start = any_start_running(&starts);
                events.extend(diff_start_events(&old_starts, &starts, true));
                set_peer_starts(&mut state, peer, starts);
            } else if !peer_starts(&state, peer).is_empty() {
                has_running_start = any_start_running(&peer_starts(&state, peer));
            }
            set_peer_entries(&mut state, peer, new);
            if let Some(pos) = state
                .unreachable
                .iter()
                .position(|h| h.daemon_instance_id == peer)
            {
                state.unreachable.remove(pos);
                events.push((
                    SessionListEvent {
                        event: Some(Event::Unreachable(UnreachableSessionHosts {
                            hosts: state.unreachable.clone(),
                        })),
                    },
                    true,
                ));
            }
            send_all(feed, events);
            PeerOutcome::Answered {
                changed,
                has_running_start,
            }
        }
        Err(reason) => {
            let mut state = feed_lock(&feed.state);
            let old_starts = peer_starts(&state, peer);
            let mut events = diff_start_events(&old_starts, &[], true);
            if !old_starts.is_empty() {
                set_peer_starts(&mut state, peer, Vec::new());
            }
            let already = state
                .unreachable
                .iter()
                .any(|h| h.daemon_instance_id == peer);
            if !already {
                state.unreachable.push(UnreachableSessionHost {
                    daemon_instance_id: peer.to_string(),
                    reason,
                });
                events.push((
                    SessionListEvent {
                        event: Some(Event::Unreachable(UnreachableSessionHosts {
                            hosts: state.unreachable.clone(),
                        })),
                    },
                    true,
                ));
            }
            send_all(feed, events);
            PeerOutcome::Failed
        }
    }
}

enum PeerOutcome {
    Answered {
        changed: bool,
        has_running_start: bool,
    },
    Failed,
}

pub(crate) async fn listing_task(feed: Arc<SessionListFeed>) {
    let pacing = feed.pacing;
    let mut peer_pacing: HashMap<String, PeerPacingState> = HashMap::new();

    // Initial listing: own, then peers while a watcher wants them.
    list_own(&feed).await;
    if feed.peer_watcher_count() > 0 {
        for peer in feed.peers.peers() {
            let _ = list_peer(&feed, &peer).await;
            peer_pacing.insert(
                peer,
                PeerPacingState {
                    next_due: tokio::time::Instant::now() + pacing.peer_first,
                    interval: pacing.peer_first,
                },
            );
        }
        feed_lock(&feed.state).peers_initialized = true;
    }
    {
        let mut state = feed_lock(&feed.state);
        state.initialized = true;
    }
    feed.ready_notify.notify_waiters();

    let mut own_deadline = tokio::time::Instant::now() + pacing.own_fallback;
    loop {
        // Next peer due, if peers are wanted right now.
        let peer_due = if feed.peer_watcher_count() > 0 {
            let now = tokio::time::Instant::now();
            let mut earliest: Option<tokio::time::Instant> = None;
            for peer in feed.peers.peers() {
                let due = peer_pacing.get(&peer).map(|p| p.next_due).unwrap_or(now);
                earliest = Some(earliest.map_or(due, |e: tokio::time::Instant| e.min(due)));
            }
            earliest
        } else {
            None
        };
        let peer_sleep = tokio::time::sleep_until(peer_due.unwrap_or(own_deadline));
        tokio::pin!(peer_sleep);
        let own_sleep = tokio::time::sleep_until(own_deadline);
        tokio::pin!(own_sleep);
        tokio::select! {
            _ = feed.nudge_notify.notified() => {
                list_own(&feed).await;
                own_deadline = tokio::time::Instant::now() + pacing.own_fallback;
            }
            _ = &mut own_sleep => {
                list_own(&feed).await;
                own_deadline = tokio::time::Instant::now() + pacing.own_fallback;
            }
            _ = &mut peer_sleep, if peer_due.is_some() => {}
        }
        // List every due peer (a wake may also make a new peer due).
        if feed.peer_watcher_count() > 0 {
            let now = tokio::time::Instant::now();
            for peer in feed.peers.peers() {
                let due = peer_pacing
                    .get(&peer)
                    .map(|p| p.next_due <= now)
                    .unwrap_or(true);
                if !due {
                    continue;
                }
                let outcome = list_peer(&feed, &peer).await;
                let now = tokio::time::Instant::now();
                let entry = peer_pacing.entry(peer).or_insert(PeerPacingState {
                    next_due: now + pacing.peer_first,
                    interval: pacing.peer_first,
                });
                match outcome {
                    PeerOutcome::Answered {
                        has_running_start: true,
                        ..
                    } => {
                        entry.interval = pacing.peer_first;
                    }
                    PeerOutcome::Answered { changed: true, .. } => {
                        entry.interval = pacing.peer_first;
                    }
                    PeerOutcome::Answered { changed: false, .. } => {
                        entry.interval = (entry.interval * 2).min(pacing.peer_max);
                    }
                    // A failed answer keeps its pacing.
                    PeerOutcome::Failed => {}
                }
                entry.next_due = now + entry.interval;
            }
            if !feed_lock(&feed.state).peers_initialized {
                feed_lock(&feed.state).peers_initialized = true;
                feed.ready_notify.notify_waiters();
            }
        }
    }
}
