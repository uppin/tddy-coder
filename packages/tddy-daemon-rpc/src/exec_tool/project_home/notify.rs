use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::exec_tool::project_home::DaemonProjectHome;
use async_trait::async_trait;
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_rpc::Request;
use tddy_service::proto::activity::{
    ActivityService as _, NotificationLevel, ReportOperatorNotificationRequest,
};
use tddy_session_lifecycle::connection_service::PeerRoutedActivity;
use tddy_tool_engine::project_home_notify_tools::{OperatorNotice, ProjectHomeNotifyPort};
use tddy_tool_engine::start_ledger::{StartAttention, StartLedgerRecord};
use tddy_worktree_service::session_target::HomeCaller;

#[async_trait]
impl ProjectHomeNotifyPort for DaemonProjectHome {
    /// Publish `notice` for the calling home session — [`publish_operator_notice`] carries the
    /// contract.
    async fn notify_operator(
        &self,
        home: &HomeCaller,
        notice: OperatorNotice,
    ) -> Result<(), String> {
        publish_operator_notice(
            &self.sessions_base,
            &self.os_user,
            &self.activity,
            home,
            notice,
        )
        .await
    }
}

/// Publishes `notice` for the calling home session through this host's
/// `ActivityService.ReportOperatorNotification`, presenting the hook token the session's own
/// `.session.yaml` records — the credential `tddy-tools notify` presents from its environment
/// (`#home-inbox` 11/11). The caller was authenticated by its session token, and its role read from
/// that record, before this is reached.
pub(super) async fn publish_operator_notice(
    sessions_base: &Path,
    os_user: &str,
    activity: &PeerRoutedActivity,
    home: &HomeCaller,
    notice: OperatorNotice,
) -> Result<(), String> {
    let session_dir = unified_session_dir_path(sessions_base, &home.session_id);
    let metadata = tddy_core::read_session_metadata(&session_dir)
        .map_err(|e| format!("cannot read session {}'s record ({e})", home.session_id))?;
    // Whether the session's agent declares `operator_notify` is the activity service's to say:
    // it refuses a notification from a session whose agent does not, before the token.
    let hook_token = metadata
        .hook_token
        .filter(|token| !token.is_empty())
        .ok_or_else(|| {
            "this session has no hook token (only an agent that declares operator_notify can notify)"
                .to_string()
        })?;
    activity
        .report_operator_notification(Request::direct(ReportOperatorNotificationRequest {
            session_id: home.session_id.clone(),
            hook_token,
            os_user: os_user.to_string(),
            title: notice.title,
            body_markdown: notice.body_markdown,
            level: notice.level as i32,
            sound: notice.sound,
        }))
        .await
        .map(|_| ())
        .map_err(|status| status.message().to_string())
}

/// Tells the operator of a home session when one of its starts stops on a credential prompt: the
/// start ledger's [`StartAttention`], published as one `warning` notification naming where to
/// authenticate. Spawned on the runtime, so the recording never waits on the publish.
pub(super) struct NotifyOperatorOfStart {
    home: HomeCaller,
    sessions_base: PathBuf,
    os_user: String,
    activity: Arc<PeerRoutedActivity>,
}

impl NotifyOperatorOfStart {
    pub(super) fn new(
        home: HomeCaller,
        sessions_base: PathBuf,
        os_user: String,
        activity: Arc<PeerRoutedActivity>,
    ) -> Self {
        Self {
            home,
            sessions_base,
            os_user,
            activity,
        }
    }
}

impl StartAttention for NotifyOperatorOfStart {
    fn needs_authentication(&self, record: &StartLedgerRecord) {
        let Some(needs) = &record.needs_authentication else {
            return;
        };
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            log::warn!(
                "start {}: its credential prompt could not be told to the operator outside a runtime",
                record.start_id
            );
            return;
        };
        let notice = OperatorNotice {
            title: format!("A start needs authentication on {}", needs.host),
            body_markdown: match &needs.url {
                Some(url) => format!("Open {url} — {}", needs.advice),
                None => needs.advice.clone(),
            },
            level: NotificationLevel::Warning,
            sound: false,
        };
        let (sessions_base, os_user, activity, home) = (
            self.sessions_base.clone(),
            self.os_user.clone(),
            Arc::clone(&self.activity),
            self.home.clone(),
        );
        runtime.spawn(async move {
            if let Err(error) =
                publish_operator_notice(&sessions_base, &os_user, &activity, &home, notice).await
            {
                log::warn!(
                    "the operator could not be told of the start needing authentication: {error}"
                );
            }
        });
    }
}
