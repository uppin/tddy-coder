//! The `instructions` slot: a preamble prepended to the agent's context files, and the
//! append-system-prompt flag.

use std::path::{Path, PathBuf};

use super::SlotError;
use crate::spec::slot_shapes::InstructionsSlot;

/// The instruction files `slot` names under `workdir`, each led by `preamble`; a file that does not
/// exist is skipped.
pub fn render_instruction_files_on(
    fs: &dyn tddy_fs_contract::Fs,
    slot: &InstructionsSlot,
    workdir: &Path,
    preamble: &str,
) -> Result<Vec<(PathBuf, Vec<u8>)>, SlotError> {
    let mut files = Vec::new();
    for relative in &slot.files {
        let path = workdir.join(relative);
        let body = match fs.read_to_string(&path) {
            Ok(body) => body,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                return Err(SlotError::Io {
                    path,
                    message: e.to_string(),
                })
            }
        };
        files.push((path, prepend_preamble(preamble, &body).into_bytes()));
    }
    Ok(files)
}

/// [`read_overlay_prompt_file`] through the filesystem port.
pub fn read_overlay_prompt_file_on(
    fs: &dyn tddy_fs_contract::Fs,
    path: &Path,
) -> Result<Vec<u8>, SlotError> {
    fs.read(path).map_err(|e| SlotError::Io {
        path: path.to_path_buf(),
        message: e.to_string(),
    })
}

/// `body` led by `preamble`, or unchanged when it already is — the composition
/// `tddy_sandbox::prepend_preamble` performs for the jailed launch.
fn prepend_preamble(preamble: &str, body: &str) -> String {
    let preamble = preamble.trim();
    if body.trim_start().starts_with(preamble) {
        return body.to_string();
    }
    format!("{preamble}\n\n{body}")
}
