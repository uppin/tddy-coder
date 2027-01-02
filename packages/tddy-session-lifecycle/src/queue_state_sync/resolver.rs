//! A session's item, from what the sessions directory holds.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_changeset_api::api::session_lifecycle::unified_session_dir_path;
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_changeset_api::api::store::read_changeset_on;
use tddy_fs_contract::Fs;
use tddy_work_queue_api::api::state_sync::{
    RoutedItemRef, RoutedItemResolver, SessionItemRef, SessionItemResolver,
};
use tddy_work_queue_rules::sync_wire::item_id_of_session;

/// Resolves a session's item on one OS user's sessions base: the session's changeset names its
/// orchestrator (`orchestrator_session_id`), and the item is the one of the orchestrator's queue
/// whose `session_id` is the session.
///
/// `None` whenever a link is missing: the session has no changeset or no orchestrator, the
/// orchestrator holds no queue here (it is on another host), or the queue has no item of the
/// session.
pub struct ChangesetItemResolver {
    fs: Arc<dyn Fs>,
    sessions_base: PathBuf,
}

impl ChangesetItemResolver {
    pub fn new(fs: Arc<dyn Fs>, sessions_base: impl Into<PathBuf>) -> Self {
        Self {
            fs,
            sessions_base: sessions_base.into(),
        }
    }
}

impl SessionItemResolver for ChangesetItemResolver {
    fn item_of(&self, session_id: &str) -> Option<SessionItemRef> {
        let session_dir = unified_session_dir_path(&self.sessions_base, session_id);
        let changeset = read_changeset_on(&*self.fs, &session_dir).ok()?;
        let owner = changeset
            .orchestrator_session_id
            .filter(|owner| !owner.trim().is_empty())?;
        let queues =
            SessionWorkQueues::with_fs(self.sessions_base.join("sessions"), self.fs.clone());
        let record = match queues.read(&owner) {
            Ok(record) => record?,
            Err(error) => {
                log::debug!("the queue of session {owner} is unreadable: {error}");
                return None;
            }
        };
        let item = record
            .queue
            .nodes
            .into_iter()
            .find(|item| item.session_id.as_deref() == Some(session_id))?;
        Some(SessionItemRef {
            queue_owner_session_id: owner,
            item_id: item.node_id,
        })
    }
}

impl RoutedItemResolver for ChangesetItemResolver {
    /// The item of `session_id`, and the daemon holding its queue. A session started from another
    /// host's orchestrator records that orchestrator and its host but not the node it works, so
    /// its item is named by the session ([`item_id_of_session`]) and found by the queue's host.
    fn routed_item_of(&self, session_id: &str) -> Option<RoutedItemRef> {
        let session_dir = unified_session_dir_path(&self.sessions_base, session_id);
        let changeset = read_changeset_on(&*self.fs, &session_dir).ok()?;
        let owner = changeset
            .orchestrator_session_id
            .filter(|owner| !owner.trim().is_empty())?;
        let queue_host = changeset
            .orchestrator_daemon_instance_id
            .filter(|host| !host.trim().is_empty());
        match queue_host {
            Some(host) => Some(RoutedItemRef {
                item: SessionItemRef {
                    queue_owner_session_id: owner,
                    item_id: item_id_of_session(session_id),
                },
                queue_daemon_instance_id: host,
            }),
            None => self.item_of(session_id).map(|item| RoutedItemRef {
                item,
                queue_daemon_instance_id: String::new(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use tddy_changeset_api::api::changeset::{Changeset, WorkItem};
    use tddy_changeset_api::api::store::write_changeset_on;
    use tddy_fs_testing::mem_fs;

    use super::*;

    const BASE: &str = "/home/ada/.tddy";

    fn a_session_of(fs: &Arc<dyn Fs>, session_id: &str, orchestrator: Option<&str>) {
        let dir = unified_session_dir_path(std::path::Path::new(BASE), session_id);
        let changeset = Changeset {
            orchestrator_session_id: orchestrator.map(str::to_string),
            ..Default::default()
        };
        write_changeset_on(&**fs, &dir, &changeset).unwrap();
    }

    fn a_session_started_from_host(fs: &Arc<dyn Fs>, session_id: &str, owner: &str, host: &str) {
        let dir = unified_session_dir_path(std::path::Path::new(BASE), session_id);
        let changeset = Changeset {
            orchestrator_session_id: Some(owner.to_string()),
            orchestrator_daemon_instance_id: Some(host.to_string()),
            ..Default::default()
        };
        write_changeset_on(&**fs, &dir, &changeset).unwrap();
    }

    fn a_queue_of(fs: &Arc<dyn Fs>, owner: &str, item_id: &str, session_id: &str) {
        let queues = SessionWorkQueues::with_fs(format!("{BASE}/sessions"), fs.clone());
        queues.create_for_session(owner, "project-1", 1).unwrap();
        queues
            .update(owner, |queue| {
                queue.nodes.push(WorkItem {
                    node_id: item_id.to_string(),
                    session_id: Some(session_id.to_string()),
                    ..Default::default()
                })
            })
            .unwrap();
    }

    fn resolver(fs: &Arc<dyn Fs>) -> ChangesetItemResolver {
        ChangesetItemResolver::new(fs.clone(), BASE)
    }

    #[test]
    fn a_session_of_an_orchestrators_item_resolves_to_that_item() {
        let fs = mem_fs();
        a_session_of(&fs, "worker", Some("owner"));
        a_queue_of(&fs, "owner", "n1", "worker");

        let item = resolver(&fs).item_of("worker");

        assert_eq!(
            item,
            Some(SessionItemRef {
                queue_owner_session_id: "owner".to_string(),
                item_id: "n1".to_string(),
            })
        );
    }

    #[test]
    fn a_session_with_no_changeset_or_no_orchestrator_has_no_item() {
        let fs = mem_fs();
        a_session_of(&fs, "alone", None);

        assert_eq!(resolver(&fs).item_of("alone"), None);
        assert_eq!(resolver(&fs).item_of("unknown"), None);
    }

    #[test]
    fn an_orchestrator_with_no_queue_here_or_no_item_of_the_session_leaves_it_with_none() {
        let fs = mem_fs();
        a_session_of(&fs, "remote-queue", Some("elsewhere"));
        a_session_of(&fs, "other-worker", Some("owner"));
        a_queue_of(&fs, "owner", "n1", "worker");

        assert_eq!(resolver(&fs).item_of("remote-queue"), None);
        assert_eq!(resolver(&fs).item_of("other-worker"), None);
    }

    #[test]
    fn a_session_started_from_another_host_is_named_by_its_session_on_that_host() {
        let fs = mem_fs();
        a_session_started_from_host(&fs, "worker", "owner", "host-a");

        let routed = resolver(&fs).routed_item_of("worker");

        assert_eq!(
            routed,
            Some(RoutedItemRef {
                item: SessionItemRef {
                    queue_owner_session_id: "owner".to_string(),
                    item_id: "session:worker".to_string(),
                },
                queue_daemon_instance_id: "host-a".to_string(),
            })
        );
    }

    #[test]
    fn a_session_of_a_queue_on_this_host_is_routed_to_no_other_host() {
        let fs = mem_fs();
        a_session_of(&fs, "worker", Some("owner"));
        a_queue_of(&fs, "owner", "n1", "worker");

        let routed = resolver(&fs).routed_item_of("worker");

        assert_eq!(
            routed,
            Some(RoutedItemRef {
                item: SessionItemRef {
                    queue_owner_session_id: "owner".to_string(),
                    item_id: "n1".to_string(),
                },
                queue_daemon_instance_id: String::new(),
            })
        );
    }

    #[test]
    fn a_session_with_no_orchestrator_is_routed_nowhere() {
        let fs = mem_fs();
        a_session_of(&fs, "alone", None);

        assert_eq!(resolver(&fs).routed_item_of("alone"), None);
    }
}
