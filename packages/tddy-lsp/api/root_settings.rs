//! What makes a language server's settings for the workspace root it is started at.

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use serde_json::Value;

/// Where a launch's `initializationOptions` for one root come from.
pub trait RootSettingsSource: Send + Sync {
    /// The command to run for a server at `root`, `None` where the launch's own settings are right.
    fn command(&self, root: &Path) -> Result<Option<std::process::Command>, String>;

    /// Variables the server is started with at a root this source describes, over the launch's own.
    fn environment(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    /// `options`, the launch's own, made into the root's from what the command wrote to stdout.
    fn settings(&self, options: Value, output: &str) -> Result<Value, String>;

    /// The `workspace/configuration` section the server reads these settings under, which is how a
    /// server already running is given them again.
    fn section(&self) -> &str;

    /// The source in words: two launches whose sources say the same are equal.
    fn describe(&self) -> String;
}

/// A launch's [`RootSettingsSource`].
#[derive(Clone)]
pub struct RootSettings(pub Arc<dyn RootSettingsSource>);

impl RootSettings {
    /// Settings made by `source`.
    pub fn new(source: impl RootSettingsSource + 'static) -> Self {
        Self(Arc::new(source))
    }
}

impl fmt::Debug for RootSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RootSettings({})", self.0.describe())
    }
}

impl PartialEq for RootSettings {
    fn eq(&self, other: &Self) -> bool {
        self.0.describe() == other.0.describe()
    }
}

impl Eq for RootSettings {}
