//! One-line wording of a trigger and an action, for the operator (`#automations` 4/4): the Work
//! queue pane shows it as the daemon words it, so the web parses no cron expression.

use crate::api::model::{Action, Trigger};

impl Trigger {
    /// `every 30 min`, `every 2 h`, `cron 0 9 * * 1-5`, `on became_idle of <session> + 10 min`.
    pub fn summary(&self) -> String {
        match self {
            Trigger::Interval { every_secs } => format!("every {}", duration(*every_secs)),
            Trigger::Cron { expression } => format!("cron {expression}"),
            Trigger::Event {
                kinds,
                session_ids,
                delay_secs,
                ..
            } => {
                let mut line = format!(
                    "on {} of {}",
                    kinds.join(" or "),
                    short(session_ids.first())
                );
                if *delay_secs > 0 {
                    line.push_str(&format!(" + {}", duration(*delay_secs)));
                }
                line
            }
        }
    }
}

impl Action {
    /// `send a turn to <session>`, `post a message to <session>`, `stop <session>`,
    /// `resume <session>`.
    pub fn summary(&self) -> String {
        match self {
            Action::SendTurn { session_id, .. } => {
                format!("send a turn to {}", short(Some(session_id)))
            }
            Action::PostMessage { session_id, .. } => {
                format!("post a message to {}", short(Some(session_id)))
            }
            Action::StopSession { session_id } => format!("stop {}", short(Some(session_id))),
            Action::ResumeSession { session_id, .. } => {
                format!("resume {}", short(Some(session_id)))
            }
        }
    }
}

/// A duration the operator reads: whole hours, else whole minutes, else seconds.
fn duration(secs: u64) -> String {
    if secs.is_multiple_of(3_600) {
        format!("{} h", secs / 3_600)
    } else if secs.is_multiple_of(60) {
        format!("{} min", secs / 60)
    } else {
        format!("{secs} s")
    }
}

/// A session id as the operator reads it — its first eight characters, as git names a commit.
fn short(session_id: Option<&String>) -> String {
    session_id.map(|id| id[..8].to_string()).unwrap_or_default()
}
