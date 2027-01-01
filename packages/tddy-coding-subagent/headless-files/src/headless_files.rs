use std::path::{Path, PathBuf};

/// The directory under a daemon's data directory a headless conversation keeps its files in: one
/// subdirectory per conversation, named by the conversation's id, holding the MCP config its CLI reads.
pub const HEADLESS_DIR: &str = "headless";

/// The directory a headless conversation `conversation_id` keeps its files in, under `tddy_data_dir`.
#[must_use]
pub fn headless_conversation_dir(tddy_data_dir: &Path, conversation_id: &str) -> PathBuf {
    tddy_data_dir.join(HEADLESS_DIR).join(conversation_id)
}

/// The file in a headless conversation's directory naming the daemon that created it, by its durable
/// instance id. Two daemons can share a data directory (a desktop app beside a dev daemon), so each
/// sweeps only what it created.
pub const HEADLESS_OWNER_FILE: &str = "daemon-instance";

/// Create `dir` for a headless conversation of the daemon `daemon_instance_id`, tagged with that
/// daemon, before anything else is written into it.
pub fn claim_headless_conversation_dir_on(
    fs: &dyn tddy_fs_contract::Fs,
    dir: &Path,
    daemon_instance_id: &str,
) -> std::io::Result<()> {
    fs.create_dir_all(dir)?;
    fs.write(
        &dir.join(HEADLESS_OWNER_FILE),
        daemon_instance_id.as_bytes(),
    )
}

/// The file in a headless conversation's directory listing, one absolute path per line, every file
/// its plan wrote **outside** that directory — a worktree's `.cursor/mcp.json` — so the close and
/// the start-up sweep remove those too (`#agent-tools 9/12`;
/// `docs/dev/changesets/2026-11-03-agent-tools-headless-others.md`).
pub const HEADLESS_WRITTEN_FILES: &str = "written-files";

/// Record `files` — a plan's `RenderedSlots::written` — in `dir`'s [`HEADLESS_WRITTEN_FILES`],
/// after what an earlier plan of the conversation recorded. Written before the files themselves,
/// so a plan that fails part-way leaves nothing the record does not name.
pub fn record_written_files_on(
    fs: &dyn tddy_fs_contract::Fs,
    dir: &Path,
    files: &[PathBuf],
) -> std::io::Result<()> {
    let lines: String = files
        .iter()
        .map(|file| format!("{}\n", file.display()))
        .collect();
    fs.append(&dir.join(HEADLESS_WRITTEN_FILES), lines.as_bytes())
}

/// Remove every file `dir`'s [`HEADLESS_WRITTEN_FILES`] records. A recorded file already gone is
/// not an error; a missing record removes nothing. Returns the files removed, in recorded order.
pub fn remove_recorded_files_on(
    fs: &dyn tddy_fs_contract::Fs,
    dir: &Path,
) -> std::io::Result<Vec<PathBuf>> {
    let record = match fs.read_to_string(&dir.join(HEADLESS_WRITTEN_FILES)) {
        Ok(record) => record,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut removed = Vec::new();
    for file in record
        .lines()
        .filter(|line| !line.is_empty())
        .map(PathBuf::from)
    {
        match fs.remove_file(&file) {
            Ok(()) => removed.push(file),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(removed)
}

/// Close headless conversation `conversation_id` under `tddy_data_dir`: the files its record names
/// ([`remove_recorded_files_on`]), then its directory. What `AgentRoster::conversation_closed` does
/// for a closed conversation. A conversation with no directory is not an error. Returns the
/// recorded files removed.
pub fn close_headless_conversation_on(
    fs: &dyn tddy_fs_contract::Fs,
    tddy_data_dir: &Path,
    conversation_id: &str,
) -> std::io::Result<Vec<PathBuf>> {
    let dir = headless_conversation_dir(tddy_data_dir, conversation_id);
    let removed = remove_recorded_files_on(fs, &dir)?;
    match fs.remove_dir_all(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    Ok(removed)
}

/// Remove the files every headless conversation of the daemon `daemon_instance_id` left under
/// `<tddy_data_dir>/headless/` — what that daemon left behind when it stopped without closing them.
/// Called once at start-up, when the daemon holds no conversation (its conversation table is in
/// memory), so none of them is still in use. Another daemon's conversations, and a directory that
/// names no daemon, are left alone. A missing `headless/` is not an error. Returns the conversations
/// whose files were removed.
pub fn sweep_headless_dirs_on(
    fs: &dyn tddy_fs_contract::Fs,
    tddy_data_dir: &Path,
    daemon_instance_id: &str,
) -> std::io::Result<Vec<String>> {
    let entries = match fs.read_dir(&tddy_data_dir.join(HEADLESS_DIR)) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut swept = Vec::new();
    for dir in entries {
        let owner = match fs.read_to_string(&dir.join(HEADLESS_OWNER_FILE)) {
            Ok(owner) => owner,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                log::warn!(
                    "headless sweep: cannot read owner of {}: {e}",
                    dir.display()
                );
                continue;
            }
        };
        if owner.trim() != daemon_instance_id {
            continue;
        }
        if let Err(e) = remove_recorded_files_on(fs, &dir).and_then(|_| fs.remove_dir_all(&dir)) {
            log::warn!("headless sweep: cannot remove {}: {e}", dir.display());
            continue;
        }
        if let Some(conversation) = dir.file_name().and_then(|name| name.to_str()) {
            swept.push(conversation.to_string());
        }
    }
    Ok(swept)
}
