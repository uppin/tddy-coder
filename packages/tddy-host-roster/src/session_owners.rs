//! Who a session's roster belongs to, answered from the daemon's sessions dirs:
//! [`ConfiguredSessionOwners`] implements [`SessionOwners`] by scanning the configured OS users'
//! sessions bases for the session's directory, so the `host` activities reach their owner.

use std::sync::Arc;

use tddy_session_activity_api::api::session_labels::SessionLabels;

use crate::activity::SessionOwners;
use crate::roster::SessionsBaseOf;

/// The OS users whose sessions this daemon holds, read fresh at every lookup.
pub type OsUsersOf = Arc<dyn Fn() -> Vec<String> + Send + Sync>;

/// [`SessionOwners`] resolved from the configured OS users' sessions dirs.
///
/// A session belongs to the first OS user (in the configured order) whose sessions dir holds it.
/// Reading the directories instead of remembering owners as roster calls arrive keeps the answer
/// working with no roster call having happened — in particular for a lifecycle task's ending
/// delivered after a restart, where no roster memory exists to read.
///
/// The label comes from the injected [`SessionLabels`] port, the shared rule: a session whose
/// metadata is unreadable is still owned (its directory proves it) and is named by the short
/// session id, the same grace a notification raised on a hook outracing session creation gets.
pub struct ConfiguredSessionOwners {
    os_users_of: OsUsersOf,
    sessions_base_of: SessionsBaseOf,
    /// Where a session's label is read from — the same rule the drawer names sessions by.
    labels: Arc<dyn SessionLabels>,
    /// Where the session dirs are looked up and a session's label is read from.
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl ConfiguredSessionOwners {
    pub fn new(
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
        os_users_of: OsUsersOf,
        sessions_base_of: SessionsBaseOf,
        labels: Arc<dyn SessionLabels>,
    ) -> Self {
        Self {
            fs,
            os_users_of,
            sessions_base_of,
            labels,
        }
    }
}

impl SessionOwners for ConfiguredSessionOwners {
    fn owner_of(&self, session_id: &str) -> Option<(String, String)> {
        for os_user in (self.os_users_of)() {
            let Some(base) = (self.sessions_base_of)(&os_user) else {
                continue;
            };
            let dir = tddy_changeset_api::api::session_lifecycle::unified_session_dir_path(
                &base, session_id,
            );
            if !crate::is_dir(&*self.fs, &dir) {
                continue;
            }
            return Some((os_user, self.labels.label_for(&base, session_id)));
        }
        None
    }
}
