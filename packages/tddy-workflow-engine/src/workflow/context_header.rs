use std::path::Path;

/// The context header for a turn: the artifacts of `session_dir` named by `artifact_basenames` and
/// the repository `repo_dir`, read through `fs`.
///
/// Returns an empty string when both the session dir and `repo_dir` yield no content.
pub fn build_context_header_on(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: Option<&Path>,
    repo_dir: Option<&Path>,
    artifact_basenames: &[&str],
) -> String {
    let mut lines: Vec<String> = Vec::new();

    if let Some(rd) = repo_dir {
        let canonical = fs.canonicalize(rd).unwrap_or_else(|_| rd.to_path_buf());
        lines.push(format!("repo_dir: {}", canonical.display()));
    }

    if let Some(dir) = session_dir {
        log::debug!("[build_context_header] scanning {:?} for artifacts", dir);
        for artifact in artifact_basenames {
            let under_artifacts = dir.join("artifacts").join(artifact);
            let at_root = dir.join(artifact);
            let path = if fs.exists(&under_artifacts) {
                log::debug!(
                    "[build_context_header] using {:?} (under session artifacts/)",
                    under_artifacts
                );
                under_artifacts
            } else if fs.exists(&at_root) {
                log::debug!(
                    "[build_context_header] using {:?} (legacy session root)",
                    at_root
                );
                at_root
            } else {
                continue;
            };
            let canonical = fs.canonicalize(&path).unwrap_or(path);
            log::debug!(
                "[build_context_header] found artifact: {}",
                canonical.display()
            );
            lines.push(format!("{}: {}", artifact, canonical.display()));
        }
    }

    if lines.is_empty() {
        log::debug!("[build_context_header] no content — empty header");
        return String::new();
    }

    let mut header = String::from("**CRITICAL FOR CONTEXT AND SUMMARY**\n");
    for line in &lines {
        header.push_str(line);
        header.push('\n');
    }
    log::debug!(
        "[build_context_header] built header with {} artifact(s)",
        lines.len()
    );
    header
}

/// Prepend the context header to `prompt`. When the header is empty, returns `prompt` unchanged.
pub fn prepend_context_header(
    fs: &dyn tddy_fs_contract::Fs,
    prompt: String,
    session_dir: Option<&Path>,
    repo_dir: Option<&Path>,
    artifact_basenames: &[&str],
) -> String {
    let header = build_context_header_on(fs, session_dir, repo_dir, artifact_basenames);
    if header.is_empty() {
        log::debug!("[prepend_context_header] no header — prompt unchanged");
        return prompt;
    }
    log::debug!("[prepend_context_header] prepending context header to prompt");
    format!(
        "<context-reminder>\n{}</context-reminder>\n\n{}",
        header, prompt
    )
}
