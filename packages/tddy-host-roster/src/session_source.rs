//! Automatic entries from the sessions dir: the session's own `.session.yaml` (its agent daemon,
//! codebase daemon, SSH / Coder target), every session whose `changeset.yaml` names it as
//! `orchestrator_session_id`, and its `work-queue.yaml` items (`session_id`, `linked_sessions`).
//!
//! A session's daemon is not persisted (`SessionEntry.daemon_instance_id` is stamped at read
//! time): a session found in this daemon's sessions dir runs on `local_daemon_instance_id` unless
//! its metadata names an agent daemon or a target. A linked session on another daemon contributes
//! that daemon only — its metadata is not readable here.

use std::path::Path;

use async_trait::async_trait;
use tddy_changeset_api::api::session_lifecycle::unified_session_dir_path;
use tddy_changeset_api::api::session_metadata::{read_session_metadata_on, SessionMetadata};
use tddy_changeset_api::api::session_target::SessionTarget;
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_changeset_api::api::store::read_changeset_on;
use tddy_host_roster_api::api::roster_values::{RosterError, RosterHostKind};

use crate::model::AutoHost;
use crate::ports::RosterSessionSource;

/// [`RosterSessionSource`] over a sessions dir on this daemon.
pub struct SessionDirRosterSource {
    local_daemon_instance_id: String,
    /// Where the sessions' files are read.
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl SessionDirRosterSource {
    pub fn new(
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
        local_daemon_instance_id: impl Into<String>,
    ) -> Self {
        Self {
            fs,
            local_daemon_instance_id: local_daemon_instance_id.into(),
        }
    }

    /// The session's own metadata names its host; without it there is nothing to attribute.
    fn own_hosts(
        &self,
        sessions_base: &Path,
        session_id: &str,
    ) -> Result<Vec<AutoHost>, RosterError> {
        let own_dir = unified_session_dir_path(sessions_base, session_id);
        let own = read_session_metadata_on(&*self.fs, &own_dir)
            .map_err(|why| RosterError::Source(why.to_string()))?;
        Ok(hosts_of_metadata(
            self.local_daemon_instance_id.as_str(),
            session_id,
            &own,
        ))
    }

    /// Children are the sessions whose changeset names this session as their orchestrator.
    /// Anything unreadable here belongs to nobody's roster: a session without a changeset is
    /// not a child, and one whose metadata cannot be read names no host.
    fn children_hosts(
        &self,
        sessions_base: &Path,
        session_id: &str,
    ) -> Result<Vec<AutoHost>, RosterError> {
        let local = self.local_daemon_instance_id.as_str();
        let mut hosts = Vec::new();
        let sessions_dir = sessions_base.join("sessions");
        match self.fs.read_dir(&sessions_dir) {
            Ok(entries) => {
                for dir in entries {
                    let Some(name) = dir
                        .file_name()
                        .map(|name| name.to_string_lossy().into_owned())
                    else {
                        continue;
                    };
                    if name == session_id || !crate::is_dir(&*self.fs, &dir) {
                        continue;
                    }
                    let Ok(changeset) = read_changeset_on(&*self.fs, &dir) else {
                        continue;
                    };
                    if changeset.orchestrator_session_id.as_deref() != Some(session_id) {
                        continue;
                    }
                    let Ok(meta) = read_session_metadata_on(&*self.fs, &dir) else {
                        continue;
                    };
                    hosts.extend(hosts_of_metadata(local, &name, &meta));
                }
            }
            // No sessions dir yet: the session stands alone with its queue.
            Err(io) if io.kind() == std::io::ErrorKind::NotFound => {}
            Err(io) => return Err(RosterError::Source(io.to_string())),
        }
        Ok(hosts)
    }

    /// The session's own work items: linked sessions name their daemon directly, and a node
    /// naming a session held locally contributes that session's hosts the same way.
    fn queue_hosts(
        &self,
        sessions_base: &Path,
        session_id: &str,
    ) -> Result<Vec<AutoHost>, RosterError> {
        let local = self.local_daemon_instance_id.as_str();
        let mut hosts = Vec::new();
        let queue = SessionWorkQueues::with_fs(sessions_base.join("sessions"), self.fs.clone())
            .read(session_id)
            .map_err(|why| RosterError::Source(why.to_string()))?;
        if let Some(record) = queue {
            for node in &record.queue.nodes {
                for linked in &node.linked_sessions {
                    let daemon = linked.daemon_instance_id.trim();
                    let daemon = if daemon.is_empty() { local } else { daemon };
                    hosts.push(AutoHost {
                        host_id: daemon.to_string(),
                        label: daemon.to_string(),
                        kind: RosterHostKind::Daemon,
                        via_session: linked.session_id.clone(),
                    });
                }
                if let Some(child_id) = node.session_id.as_deref() {
                    let dir = unified_session_dir_path(sessions_base, child_id);
                    if crate::is_dir(&*self.fs, &dir) {
                        if let Ok(meta) = read_session_metadata_on(&*self.fs, &dir) {
                            hosts.extend(hosts_of_metadata(local, child_id, &meta));
                        }
                    }
                }
            }
        }
        Ok(hosts)
    }
}

/// The hosts session metadata `meta` contributes, attributed to `via_session`.
///
/// A Coder or SSH target names the remote workspace or host instead of any daemon: the agent
/// runs there, not on a daemon. Otherwise each named daemon half contributes its own host, and a
/// session naming neither half runs wherever it was found — the local daemon.
fn hosts_of_metadata(local: &str, via_session: &str, meta: &SessionMetadata) -> Vec<AutoHost> {
    let via_session = via_session.to_string();
    match &meta.target {
        Some(SessionTarget::Coder {
            account_id,
            owner,
            workspace,
            ..
        }) => vec![AutoHost {
            host_id: format!("{local}/coder/{account_id}/{owner}/{workspace}"),
            label: workspace.clone(),
            kind: RosterHostKind::Coder,
            via_session,
        }],
        Some(SessionTarget::Ssh { config_host, .. }) => vec![AutoHost {
            host_id: format!("{local}/ssh/{config_host}"),
            label: config_host.clone(),
            kind: RosterHostKind::Ssh,
            via_session,
        }],
        None => {
            let mut daemons: Vec<&str> = [
                meta.agent_daemon_instance_id.as_deref(),
                meta.codebase_daemon_instance_id.as_deref(),
            ]
            .into_iter()
            .flatten()
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .collect();
            if daemons.is_empty() {
                daemons.push(local);
            }
            daemons
                .into_iter()
                .map(|daemon| AutoHost {
                    host_id: daemon.to_string(),
                    label: daemon.to_string(),
                    kind: RosterHostKind::Daemon,
                    via_session: via_session.clone(),
                })
                .collect()
        }
    }
}

/// One entry per host per attributing session; a split session naming the same daemon
/// twice still lists it once.
fn deduped_hosts(mut hosts: Vec<AutoHost>) -> Vec<AutoHost> {
    let mut seen = std::collections::HashSet::new();
    hosts.retain(|host| seen.insert((host.host_id.clone(), host.via_session.clone())));
    hosts.sort_by(|left, right| {
        (&left.via_session, &left.host_id).cmp(&(&right.via_session, &right.host_id))
    });
    hosts
}

#[async_trait]
impl RosterSessionSource for SessionDirRosterSource {
    async fn auto_hosts(
        &self,
        sessions_base: &Path,
        session_id: &str,
    ) -> Result<Vec<AutoHost>, RosterError> {
        let mut hosts = self.own_hosts(sessions_base, session_id)?;
        hosts.extend(self.children_hosts(sessions_base, session_id)?);
        hosts.extend(self.queue_hosts(sessions_base, session_id)?);
        Ok(deduped_hosts(hosts))
    }
}
