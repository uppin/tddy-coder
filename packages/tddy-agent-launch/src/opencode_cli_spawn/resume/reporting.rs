//! What a resume reports to, and which host it reports resuming on.

use super::*;

pub(super) fn remote_host_of(meta: &SessionMetadata) -> Option<&str> {
    crate::remote_agent_launch::target_config_host(meta.target.as_ref()).or_else(|| {
        meta.ssh_config_host
            .as_deref()
            .filter(|alias| !alias.is_empty())
    })
}

/// How a resume reports its progress (`#live-truth` 2/5): the sink its steps are reported to,
/// and the mode that decides whether it may relaunch the agent at all.
pub(crate) struct ResumeReporting<'a> {
    pub(crate) progress: &'a AttachmentProgressSink,
    pub(crate) mode: ResumeMode,
}
