//! The first prompt of a CLI agent session, naming the request's materialized attachments.
//!
//! Read by the launch topic's CLI starts and by the split topic's agent spawn, so it sits in the
//! split topic, which the launch topic calls: the other direction would make the split topic call
//! up. Each caller materializes the attachments first.

use std::path::Path;

use tddy_service_interface::proto::session::{SessionAttachment, StartSessionRequest};

use tddy_session_files_api::api::attachment_prompt::AttachmentHome;
use tddy_session_files_api::api::launch_session_files::LaunchSessionFiles;

/// The session's first prompt, with a line naming the attached changeset when one materialized,
/// and a line naming every attached file by the path its agent reads it at — in the session
/// directory, or, for a start on a target (`target`, or an ssh exec host), its copy in the
/// worktree there.
pub fn attached_initial_prompt(
    files: &dyn LaunchSessionFiles,
    req: &StartSessionRequest,
    materialized: &[SessionAttachment],
    sessions_base: &Path,
    session_id: &str,
) -> String {
    let prompt = files.prompt_with_attached_changeset(req.initial_prompt.trim(), materialized);
    let session_dir =
        tddy_core::session_lifecycle::unified_session_dir_path(sessions_base, session_id);
    let on_target = req.target.is_some() || !req.ssh_config_host.trim().is_empty();
    let home = if on_target {
        AttachmentHome::TargetWorktree
    } else {
        AttachmentHome::SessionDir(&session_dir)
    };
    match files.attachments_prompt_line(materialized, home) {
        Some(line) if prompt.is_empty() => line,
        Some(line) => format!("{prompt}\n\n{line}"),
        None => prompt,
    }
}
