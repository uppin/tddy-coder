//! `CreateSessionWatch`, `ListSessionWatches`, `RenewSessionWatch` and `CancelSessionWatch`
//! answered on this host (`#activity-wake` 2/3).
//!
//! The tools ([`tddy_tool_engine::project_home_watch_tools`]) keep this host's session watches,
//! `tddy_session_activity::session_watches`, for the caller's project and OS user. Before a watch is
//! created the caller's agent must be one a turn can be sent to, and every session it names must be
//! one it can see — on this host, or on another connected host (n5). A named session on another
//! host is followed there: that host is asked to relay the session's records here until the watch
//! expires (`tddy_session_activity::notification_relay`), and a renewal asks again. The sessions the
//! caller started on other hosts need no follow: their hosts relay them to it already.

use std::time::Duration;

use async_trait::async_trait;
use serde_json::{json, Map, Value};
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_session_activity::project_notification_log::ProjectNotificationLog;
use tddy_session_activity::session_watches::{
    SessionWatch, SessionWatchStore, WatchFilter, WatchKind, WatchOptions, WatchOwner,
};
use tddy_tool_engine::project_home_inbox_tools::NO_NOTIFICATION_LOG;
use tddy_tool_engine::project_home_watch_tools::{
    ProjectHomeWatchPort, WatchRequest, NO_SESSION_WATCHES,
};
use tddy_worktree_service_rules::session_target::{HomeCaller, SessionTarget};

use super::project_home::turn::terminal_submit_key;
use super::project_home_remote::PeerSessionLists;
use crate::exec_tool::project_home::daemon_home::DaemonProjectHome;

/// Where a watch's follow decision (who follows whom, who cannot be seen) is logged.
const LOG_WATCH_VISIBILITY: &str = "tddy_daemon::project_home_watches";

impl DaemonProjectHome {
    /// The watches this host keeps, or a refusal when none is installed.
    fn watches(&self) -> Result<&SessionWatchStore, String> {
        self.session_watches
            .as_deref()
            .ok_or_else(|| NO_SESSION_WATCHES.to_string())
    }

    /// The log the watches read, or a refusal when none is installed.
    fn watch_log(&self) -> Result<&ProjectNotificationLog, String> {
        self.notification_log
            .as_deref()
            .ok_or_else(|| NO_NOTIFICATION_LOG.to_string())
    }

    /// Whose watches `home`'s are on this host.
    fn owner_of(&self, home: &HomeCaller) -> WatchOwner {
        WatchOwner {
            project_id: home.project_id.clone(),
            session_id: home.session_id.clone(),
            os_user: self.os_user.clone(),
        }
    }

    /// Refuse a caller whose agent no turn can be sent to, worded as `SendSessionMessage` words
    /// it: a watch with `wake_when_idle` promises a wake, which such an agent cannot take.
    fn refuse_an_agent_that_takes_no_turn(&self, home: &HomeCaller) -> Result<(), String> {
        let caller = SessionTarget {
            session_id: home.session_id.clone(),
            project_id: home.project_id.clone(),
            worktree: None,
            branch: String::new(),
            base_ref: String::new(),
            is_active: true,
            codebase: None,
        };
        let slot = self.turn_input_of(&caller)?;
        terminal_submit_key(&home.session_id, slot)?;
        Ok(())
    }

    /// Refuse a session `home` cannot watch: its own, or one with no record under its sessions
    /// base in its project on this host. Saying what to do instead is the tool's answer's job;
    /// here the refusal names the session.
    fn refuse_an_unseen_session(&self, home: &HomeCaller, session_id: &str) -> Result<(), String> {
        if session_id == home.session_id {
            return Err(format!(
                "session {session_id} is your own session: a watch never delivers your own session's events — name another session, or set started_by_me for the sessions you started"
            ));
        }
        let session_dir = unified_session_dir_path(&self.sessions_base, session_id);
        let metadata = tddy_core::read_session_metadata_on(self.fs.as_ref(), &session_dir).map_err(|_| {
            format!(
                "session {session_id} cannot be seen on this host: it has no session record here — name a session of this project on this host (ListProjectSessions)"
            )
        })?;
        if metadata.project_id != home.project_id {
            return Err(format!(
                "session {session_id} belongs to another project: a watch sees only sessions of your own project on this host (ListProjectSessions)"
            ));
        }
        Ok(())
    }
}

/// The longest a watch tool waits for the other hosts to say which holds a session.
const HOST_LOOKUP_DEADLINE: Duration = Duration::from_secs(5);

impl DaemonProjectHome {
    /// Whether this host holds a record of `session_id` (of any project).
    fn holds_a_record_of(&self, session_id: &str) -> bool {
        tddy_core::read_session_metadata_on(
            self.fs.as_ref(),
            &unified_session_dir_path(&self.sessions_base, session_id),
        )
        .is_ok()
    }

    /// The other host holding `session_id` in the caller's project, as that host lists it — with
    /// the label it shows for the session; `None` when no connected host lists it, or for a caller
    /// held elsewhere (whose own host fans out).
    async fn host_holding(&self, session_id: &str) -> Option<(String, String)> {
        let peers = self.peers.as_ref()?;
        let listing = PeerSessionLists {
            routing: peers.routing.clone(),
            local_id: peers.local_id.clone(),
            request: tddy_service::proto::exec_tools::ExecuteToolRequest {
                tool_name: tddy_tool_engine::project_home_tools::LIST_PROJECT_SESSIONS.to_string(),
                args_json: "{}".to_string(),
                daemon_instance_id: String::new(),
                ..peers.request.clone()
            },
        };
        tokio::time::timeout(HOST_LOOKUP_DEADLINE, listing.list())
            .await
            .ok()?
            .sessions
            .into_iter()
            .find(|listed| listed.session_id == session_id)
            .map(|listed| {
                (
                    listed.daemon_instance_id,
                    listed
                        .display_name
                        .filter(|name| !name.trim().is_empty())
                        .unwrap_or_else(|| session_id.to_string()),
                )
            })
            .filter(|(host, _)| !host.is_empty())
    }

    /// Ask each host in `elsewhere` to relay its named session's records here, for `home`'s watch,
    /// until `until_unix_ms`. A host that cannot follow its session — a refusal or a timeout — is
    /// **recorded, not fatal**: `unreachable_host_activity` goes into the watch owner's log for
    /// that session, where the watch matches it as `codebase_connection`, and every other host's
    /// follow still runs. The follow is retried on the next renew; one that succeeds where the
    /// log holds the refusal is announced as `connected again`, with how long the host was away.
    /// The follow carries whether the watch asks for `activity`: that host publishes — and so
    /// records — the session's tool calls' ends only while something asks.
    async fn follow_elsewhere(
        &self,
        home: &HomeCaller,
        elsewhere: &[(String, String, String)],
        until_unix_ms: u64,
        wants_activity: bool,
    ) -> Result<(), String> {
        if elsewhere.is_empty() {
            return Ok(());
        }
        let peers = self
            .peers
            .as_ref()
            .ok_or("a watch over a session on another host is kept on the caller's own host")?;
        let github_user = self
            .github_user
            .clone()
            .ok_or("the caller's OS user maps to no GitHub login on this host")?;
        for (session_id, host, label) in elsewhere {
            let follow = tddy_session_activity::notification_relay::FollowRequest {
                follower_daemon_instance_id: peers.local_id.clone(),
                project_id: home.project_id.clone(),
                session_id: session_id.clone(),
                watcher_session_id: home.session_id.clone(),
                until_unix_ms,
                github_user: github_user.clone(),
                wants_activity,
            };
            match self.relay_credentials.follow_on(host, &follow).await {
                Ok(()) => {
                    self.record_follow_recovery(home, session_id, host);
                }
                Err(reason) => {
                    self.record_unreachable_follow(home, session_id, host, label, &reason);
                }
            }
        }
        Ok(())
    }

    /// The `codebase_connection` record of a follow that could not be made: the watched session's
    /// log says its host did not answer, instead of the create/renew failing whole.
    fn record_unreachable_follow(
        &self,
        home: &HomeCaller,
        session_id: &str,
        host: &str,
        label: &str,
        reason: &str,
    ) {
        let Ok(log) = self.watch_log() else {
            return;
        };
        // A refusal already recorded is not recorded again: every renew retries the follow, and
        // the log says the host is unreachable once — until a follow succeeds and says otherwise.
        let newest = log
            .newest_codebase_connection_record_for(
                &home.project_id,
                &self.os_user,
                session_id,
                host,
            )
            .map(|(text, _)| text);
        if !tddy_session_activity::codebase_connection::follow_refusal_needs_recording(
            newest.as_deref(),
        ) {
            return;
        }
        let notification = tddy_session_activity::codebase_connection::unreachable_host_activity(
            session_id,
            &self.os_user,
            label,
            host,
            reason,
            now_unix_ms(),
        );
        if let Err(e) = log.record_about_a_session_elsewhere(
            &home.project_id,
            &self.os_user,
            &notification,
            host,
        ) {
            log::warn!(
                "the unreachable codebase host {host} of session {session_id} was not recorded: {e}"
            );
        }
    }

    /// A follow that succeeds where the log holds a refusal it recorded is the host answering
    /// again: announced as `codebase host <host> connected again after <away>`, so the watch
    /// sees the recovery and stops reading the stale `disconnected`.
    fn record_follow_recovery(&self, home: &HomeCaller, session_id: &str, host: &str) {
        let Ok(log) = self.watch_log() else {
            return;
        };
        let Some((refusal_text, refused_at)) = log.newest_codebase_connection_record_for(
            &home.project_id,
            &self.os_user,
            session_id,
            host,
        ) else {
            return;
        };
        if !tddy_session_activity::codebase_connection::follow_recovery_needed(Some(
            refusal_text.as_str(),
        )) {
            return;
        }
        let notification = tddy_session_activity::codebase_connection::codebase_connection_activity(
            &tddy_session_activity_rules::codebase_connection::CodebaseHostSubscription {
                session_id: session_id.to_string(),
                os_user: self.os_user.clone(),
                project_id: home.project_id.clone(),
                label: String::new(),
                codebase_host: host.to_string(),
            },
            &tddy_session_activity::codebase_connection::CodebaseHostTransition::Connected {
                codebase_host: host.to_string(),
                away_ms: Some(now_unix_ms().saturating_sub(refused_at)),
            },
            now_unix_ms(),
        );
        if let Err(e) = log.record_about_a_session_elsewhere(
            &home.project_id,
            &self.os_user,
            &notification,
            host,
        ) {
            log::warn!(
                "the codebase host {host} of session {session_id} answering again was not recorded: {e}"
            );
        }
    }
}

/// A watch as the tools answer it, with how many matched events wait when listed. Shared with the
/// inbox watch a session that is not an orchestrator holds (`#activity-wake` 5/5).
pub(super) fn watch_json(watch: &SessionWatch, waiting: Option<usize>) -> Value {
    let mut answered = json!({
        "watch_id": watch.watch_id,
        "session_ids": watch.filter.session_ids,
        "started_by_me": watch.filter.started_by_me,
        "kinds": watch
            .filter
            .kinds
            .iter()
            .map(|kind| kind.as_str())
            .collect::<Vec<_>>(),
        "wake_when_idle": watch.wake_when_idle,
        "created_at_unix_ms": watch.created_at_unix_ms,
        "expires_at_unix_ms": watch.expires_at_unix_ms,
    });
    if let Some(activity) = &watch.filter.activity {
        answered["activity"] = activity_json(activity);
    }
    if let Some(waiting) = waiting {
        answered["waiting"] = json!(waiting);
    }
    answered
}

/// An activity filter as the tools' JSON takes it — the filter it was read from, statuses named as
/// the tools take them.
fn activity_json(
    activity: &tddy_session_activity::session_watches::activity::ActivityFilter,
) -> Value {
    let mut filter = Map::new();
    if !activity.tool_names.is_empty() {
        filter.insert("tool_names".to_string(), json!(activity.tool_names));
    }
    if !activity.statuses.is_empty() {
        filter.insert(
            "statuses".to_string(),
            json!(activity
                .statuses
                .iter()
                .map(|status| match status {
                    tddy_session_activity::session_watches::activity::ActivityStatus::Completed =>
                        "completed",
                    tddy_session_activity::session_watches::activity::ActivityStatus::Error =>
                        "error",
                })
                .collect::<Vec<_>>()),
        );
    }
    if let Some(text) = &activity.text {
        filter.insert("text".to_string(), json!(text));
    }
    if !activity.paths.is_empty() {
        filter.insert("paths".to_string(), json!(activity.paths));
    }
    Value::Object(filter)
}

/// This moment, as the store's injected clock takes it.
fn now_unix_ms() -> u64 {
    tddy_daemon_kernel::now_unix_ms()
}

#[async_trait]
impl ProjectHomeWatchPort for DaemonProjectHome {
    async fn create_watch(
        &self,
        home: &HomeCaller,
        request: WatchRequest,
    ) -> Result<Value, String> {
        if request.wake_when_idle {
            self.refuse_an_agent_that_takes_no_turn(home)?;
        }
        // The self-watches: the orchestrator's own trunk activity (`#orchestra` 5/9), its own
        // work queue's moves (`#workqueue` 8/14) and its own PR subscriptions' changes.
        let own_trunk_watch = request.kinds == [WatchKind::TrunkCommit.as_str()]
            || request.kinds == [WatchKind::WorkQueue.as_str()]
            || request.kinds == [WatchKind::GithubPr.as_str()];
        let mut elsewhere: Vec<(String, String, String)> = Vec::new();
        for session_id in &request.session_ids {
            if own_trunk_watch && session_id == &home.session_id {
                continue;
            }
            if let Err(refusal) = self.refuse_an_unseen_session(home, session_id) {
                if session_id == &home.session_id || self.holds_a_record_of(session_id) {
                    return Err(refusal);
                }
                let (host, label) = self
                    .host_holding(session_id)
                    .await
                    .ok_or_else(|| {
                        format!(
                            "session {session_id} cannot be seen on this host or on any connected host: name a session of this project ListProjectSessions lists"
                        )
                    })
                    .inspect_err(|refusal| {
                        log::info!(
                            target: LOG_WATCH_VISIBILITY,
                            "the watch cannot follow session {session_id}: {refusal}"
                        );
                    })?;
                log::info!(
                    target: LOG_WATCH_VISIBILITY,
                    "the watch follows session {session_id} on host {host}"
                );
                elsewhere.push((session_id.clone(), host, label));
            }
        }
        let kinds = request
            .kinds
            .iter()
            .map(|name| WatchKind::parse(name).ok_or_else(|| format!("unknown kind {name}")))
            .collect::<Result<Vec<_>, _>>()?;
        // A filter whose text is not a regular expression refuses the watch: it would narrow by
        // nothing, and a wait that narrowed by it would wait forever.
        let activity = match &request.activity {
            Some(value) => Some(
                tddy_session_activity::session_watches::activity::ActivityFilter::from_json(value)
                    .map_err(|refusal| format!("activity filter refused: {refusal}"))?,
            ),
            None => None,
        };
        let watch = self
            .watches()?
            .create(
                &self.owner_of(home),
                WatchFilter {
                    session_ids: request.session_ids,
                    started_by_me: request.started_by_me,
                    kinds,
                    activity,
                },
                WatchOptions {
                    wake_when_idle: request.wake_when_idle,
                },
                Duration::from_secs(request.ttl_seconds),
                self.watch_log()?,
                now_unix_ms(),
            )
            .await?;
        if let Err(refusal) = self
            .follow_elsewhere(
                home,
                &elsewhere,
                watch.expires_at_unix_ms,
                request
                    .kinds
                    .iter()
                    .any(|kind| WatchKind::parse(kind) == Some(WatchKind::Activity)),
            )
            .await
        {
            // A watch that cannot follow a session it names is not created half-working.
            let _ = self
                .watches()?
                .cancel(&self.owner_of(home), &watch.watch_id)
                .await;
            return Err(refusal);
        }
        Ok(watch_json(&watch, None))
    }

    async fn list_watches(&self, home: &HomeCaller) -> Result<Value, String> {
        let listed = self
            .watches()?
            .list(&self.owner_of(home), self.watch_log()?, now_unix_ms())
            .await;
        Ok(json!({
            "watches": listed
                .iter()
                .map(|listed| watch_json(&listed.watch, Some(listed.waiting)))
                .collect::<Vec<_>>(),
        }))
    }

    async fn renew_watch(
        &self,
        home: &HomeCaller,
        watch_id: &str,
        ttl_seconds: u64,
        wake_when_idle: Option<bool>,
    ) -> Result<Value, String> {
        let watch = self
            .watches()?
            .renew(
                &self.owner_of(home),
                watch_id,
                Duration::from_secs(ttl_seconds),
                wake_when_idle,
                now_unix_ms(),
            )
            .await?;
        // The named sessions on other hosts are followed for as long as the renewed watch lives; one
        // that cannot be followed again is named, never skipped silently.
        let mut elsewhere = Vec::new();
        for session_id in &watch.filter.session_ids {
            if session_id == &home.session_id || self.holds_a_record_of(session_id) {
                continue;
            }
            let (host, label) = self.host_holding(session_id).await.ok_or_else(|| {
                format!(
                    "watch {watch_id} was renewed, but session {session_id} is on no connected host that answered, so its events are not followed past the old expiry: renew again once its host is back"
                )
            })?;
            elsewhere.push((session_id.clone(), host, label));
        }
        self.follow_elsewhere(
            home,
            &elsewhere,
            watch.expires_at_unix_ms,
            watch.filter.kinds.contains(&WatchKind::Activity),
        )
        .await
        .map_err(|refusal| format!("watch {watch_id} was renewed, but {refusal}"))?;
        Ok(watch_json(&watch, None))
    }

    async fn cancel_watch(&self, home: &HomeCaller, watch_id: &str) -> Result<Value, String> {
        self.watches()?
            .cancel(&self.owner_of(home), watch_id)
            .await?;
        Ok(json!({ "watch_id": watch_id, "cancelled": true }))
    }
}
