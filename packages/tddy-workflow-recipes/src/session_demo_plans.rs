//! The [`DemoPlans`] port over a session directory.

use std::path::Path;
use std::sync::Arc;

use tddy_core::error::WorkflowError;

use crate::api::demo_plan::{DemoPlan, DemoPlans};
use crate::writer::read_demo_plan_file_on;

/// Reads `demo-plan.md` from the session directory on `fs`.
pub struct SessionDemoPlans {
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl DemoPlans for SessionDemoPlans {
    fn read(&self, session_dir: &Path) -> Result<DemoPlan, WorkflowError> {
        read_demo_plan_file_on(&*self.fs, session_dir)
    }
}
