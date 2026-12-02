//! One-line wording of a trigger and an action, for the operator (`#automations` 4/4): the Work
//! queue pane shows it as the daemon words it, so the web parses no cron expression.

use crate::model::{Action, Trigger};

impl Trigger {
    /// `every 30 min`, `every 2 h`, `cron 0 9 * * 1-5`, `on became_idle of <session> + 10 min`.
    pub fn summary(&self) -> String {
        // TODO(web-list): implement
        todo!("Trigger::summary")
    }
}

impl Action {
    /// `send a turn to <session>`, `post a message to <session>`, `stop <session>`,
    /// `resume <session>`.
    pub fn summary(&self) -> String {
        // TODO(web-list): implement
        todo!("Action::summary")
    }
}
