//! The usage context a session's launch records, so whoever accounts the session later — live or
//! long after it ended — evaluates its agent's binding against the right files.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The file a launch writes next to the session's `.session.yaml`.
pub const USAGE_CONTEXT_FILE: &str = "usage-context.json";

/// What a session's launch knew about where its agent keeps its files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageContextFile {
    /// The agent spec the session runs — whose `usage:` binding applies.
    pub spec_id: String,
    /// The agent's HOME as a host path: the jail's home for a jailed session, the OS user's home
    /// for a host one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_home: Option<PathBuf>,
    /// The session's main conversation id, when its agent has one the daemon knows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    /// The session's working tree.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree: Option<PathBuf>,
    /// The model a main row reports when the agent's files name none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}

/// Write `context` to `<session_dir>/usage-context.json`, replacing any earlier one (a resume or
/// relaunch records the context it recomputed). The file is written to a sibling and renamed, so a
/// reader never sees a half-written one.
///
/// `fs` is the filesystem port it goes through.
pub fn write_usage_context_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    context: &UsageContextFile,
) -> std::io::Result<()> {
    let json = serde_json::to_vec_pretty(context)?;
    let path = session_dir.join(USAGE_CONTEXT_FILE);
    let tmp = session_dir.join(format!("{USAGE_CONTEXT_FILE}.tmp"));
    fs.write(&tmp, &json)?;
    fs.rename(&tmp, &path)
}

/// The context `<session_dir>/usage-context.json` records, or `None` when the session has none
/// (it predates the file, or its launch never got that far) or it does not parse.
///
/// `fs` is the filesystem port it goes through.
pub fn read_usage_context_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
) -> Option<UsageContextFile> {
    let path = session_dir.join(USAGE_CONTEXT_FILE);
    let text = fs.read_to_string(&path).ok()?;
    match serde_json::from_str(&text) {
        Ok(context) => Some(context),
        Err(e) => {
            log::warn!("usage: cannot parse {}: {e}", path.display());
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> UsageContextFile {
        UsageContextFile {
            spec_id: "some-agent".into(),
            agent_home: Some(PathBuf::from("/home/u")),
            conversation_id: Some("c1".into()),
            worktree: None,
            model: Some("m".into()),
        }
    }

    #[test]
    fn a_written_context_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        write_usage_context_on(&tddy_fs_testing::DiskFs, dir.path(), &context()).unwrap();
        assert_eq!(
            read_usage_context_on(&tddy_fs_testing::DiskFs, dir.path()),
            Some(context())
        );
    }

    #[test]
    fn a_later_write_replaces_the_earlier_context() {
        let dir = tempfile::tempdir().unwrap();
        write_usage_context_on(&tddy_fs_testing::DiskFs, dir.path(), &context()).unwrap();
        let mut later = context();
        later.agent_home = Some(PathBuf::from("/jail/home"));
        write_usage_context_on(&tddy_fs_testing::DiskFs, dir.path(), &later).unwrap();
        assert_eq!(
            read_usage_context_on(&tddy_fs_testing::DiskFs, dir.path()),
            Some(later)
        );
    }

    #[test]
    fn a_missing_or_unparseable_context_reads_as_none() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            read_usage_context_on(&tddy_fs_testing::DiskFs, dir.path()),
            None
        );
        std::fs::write(dir.path().join(USAGE_CONTEXT_FILE), "{not json").unwrap();
        assert_eq!(
            read_usage_context_on(&tddy_fs_testing::DiskFs, dir.path()),
            None
        );
    }
}
