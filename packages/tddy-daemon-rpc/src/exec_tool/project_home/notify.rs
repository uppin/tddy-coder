use crate::exec_tool::project_home::daemon_home::DaemonProjectHome;
use async_trait::async_trait;
use tddy_changeset_format::session_lifecycle::unified_session_dir_path;
use tddy_rpc::Request;
use tddy_service_interface::proto::activity::{
    ActivityService as _, ReportOperatorNotificationRequest,
};
use tddy_tool_engine_api::api::project_home_notify::{OperatorNotice, ProjectHomeNotifyPort};
use tddy_worktree_service_rules::session_target::HomeCaller;

#[async_trait]
impl ProjectHomeNotifyPort for DaemonProjectHome {
    /// Publish `notice` for the calling home session through this host's
    /// `ActivityService.ReportOperatorNotification`, presenting the hook token the session's own
    /// `.session.yaml` records — the credential `tddy-tools notify` presents from its environment
    /// (`#home-inbox` 11/11). The caller was authenticated by its session token, and its role read from
    /// that record, before this is reached.
    async fn notify_operator(
        &self,
        home: &HomeCaller,
        notice: OperatorNotice,
    ) -> Result<(), String> {
        let session_dir = unified_session_dir_path(&self.sessions_base, &home.session_id);
        let metadata = tddy_changeset_api::api::session_metadata::read_session_metadata_on(
            self.fs.as_ref(),
            &session_dir,
        )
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
        self.activity
            .report_operator_notification(Request::direct(ReportOperatorNotificationRequest {
                session_id: home.session_id.clone(),
                hook_token,
                os_user: self.os_user.clone(),
                title: notice.title,
                body_markdown: notice.body_markdown,
                level: notice.level as i32,
                sound: notice.sound,
            }))
            .await
            .map(|_| ())
            .map_err(|status| status.message().to_string())
    }
}
