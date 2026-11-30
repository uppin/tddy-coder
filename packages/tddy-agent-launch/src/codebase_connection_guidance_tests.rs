//! The launch guidance names the codebase-connection events and what to do on each (work item n27).

use crate::notify_env::AGENT_NOTIFY_GUIDANCE;

#[test]
fn the_guidance_names_both_codebase_connection_events() {
    for needle in [
        "## Your codebase connection",
        "codebase_connection",
        "`disconnected`",
        "`connected`",
    ] {
        assert!(
            AGENT_NOTIFY_GUIDANCE.contains(needle),
            "the launch guidance does not mention {needle:?}"
        );
    }
}

#[test]
fn the_guidance_says_to_stop_repo_work_while_disconnected_and_resume_when_connected() {
    for needle in [
        "stop touching the repository",
        "tddy-tools notify",
        "wait for `connected`",
        "resume",
    ] {
        assert!(
            AGENT_NOTIFY_GUIDANCE.contains(needle),
            "the launch guidance does not say {needle:?}"
        );
    }
}
