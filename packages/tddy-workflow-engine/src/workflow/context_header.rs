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

#[cfg(test)]
mod context_header_tests {

    use super::build_context_header_on;
    use super::prepend_context_header;
    use std::fs;
    use tddy_testing_commons::temp_session_dir;

    /// Test-only basenames (production passes manifest-derived basenames from the workflow-recipes layer).
    const CTX_TEST_PRIMARY_DOC: &[&str] = &["SessionDoc.md"];
    const CTX_TEST_PRIMARY_DOC_AND_AT: &[&str] = &["SessionDoc.md", "acceptance-tests.md"];
    const CTX_TEST_REFACTOR: &[&str] = &["refactoring-plan.md"];

    // ── AC1: header lists existing .md files ─────────────────────────────────

    #[test]
    fn context_header_lists_existing_md_files() {
        // Given
        let dir = temp_session_dir("lists-existing");
        fs::write(dir.join("SessionDoc.md"), "# Doc").unwrap();

        // When
        let header = build_context_header_on(
            &tddy_fs_testing::DiskFs,
            Some(&dir),
            None,
            CTX_TEST_PRIMARY_DOC,
        );

        // Then
        assert!(
            header.starts_with("**CRITICAL FOR CONTEXT AND SUMMARY**\n"),
            "header must start with the marker line, got: {:?}",
            &header[..header.floor_char_boundary(200)]
        );
        assert!(
            header.contains("SessionDoc.md:"),
            "header must list SessionDoc.md"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ── AC3: missing artifacts are silently omitted ───────────────────────────

    #[test]
    fn context_header_omits_missing_files() {
        // Given — acceptance-tests.md is NOT created
        let dir = temp_session_dir("omits-missing");
        fs::write(dir.join("SessionDoc.md"), "# Doc").unwrap();

        // When
        let header = build_context_header_on(
            &tddy_fs_testing::DiskFs,
            Some(&dir),
            None,
            CTX_TEST_PRIMARY_DOC_AND_AT,
        );

        // Then
        assert!(
            header.contains("SessionDoc.md:"),
            "should list SessionDoc.md"
        );
        assert!(
            !header.contains("acceptance-tests.md:"),
            "must not list missing acceptance-tests.md"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ── AC2: empty plan directory → no header ────────────────────────────────

    #[test]
    fn context_header_is_empty_when_no_md_files_exist() {
        // Given — no .md files
        let dir = temp_session_dir("empty-dir");

        // When
        let header = build_context_header_on(
            &tddy_fs_testing::DiskFs,
            Some(&dir),
            None,
            CTX_TEST_PRIMARY_DOC,
        );

        // Then
        assert!(
            header.is_empty(),
            "header must be empty when no md files exist, got: {:?}",
            header
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ── AC2: None session_dir → no header ────────────────────────────────────

    #[test]
    fn context_header_is_empty_when_session_dir_is_none() {
        // When
        let header =
            build_context_header_on(&tddy_fs_testing::DiskFs, None, None, CTX_TEST_PRIMARY_DOC);

        // Then
        assert!(
            header.is_empty(),
            "header must be empty when session_dir is None"
        );
    }

    // ── AC4: paths are absolute ───────────────────────────────────────────────

    #[test]
    fn context_header_uses_absolute_paths() {
        // Given
        let dir = temp_session_dir("abs-paths");
        fs::write(dir.join("SessionDoc.md"), "# Doc").unwrap();

        // When
        let header = build_context_header_on(
            &tddy_fs_testing::DiskFs,
            Some(&dir),
            None,
            CTX_TEST_PRIMARY_DOC,
        );

        // Then
        let doc_line = header
            .lines()
            .find(|l| l.starts_with("SessionDoc.md:"))
            .expect("header must contain a SessionDoc.md line");
        let path_str = doc_line.trim_start_matches("SessionDoc.md:").trim();
        assert!(
            std::path::Path::new(path_str).is_absolute(),
            "SessionDoc.md path must be absolute, got: {}",
            path_str
        );
        assert!(
            std::path::Path::new(path_str).exists(),
            "listed path must exist on disk: {}",
            path_str
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ── AC6: original prompt appears after header ─────────────────────────────

    #[test]
    fn prepend_places_the_context_header_before_the_prompt() {
        // Given
        let dir = temp_session_dir("prepend-adds");
        fs::write(dir.join("SessionDoc.md"), "# Doc").unwrap();
        let original = "Do the task.".to_string();

        // When
        let result = prepend_context_header(
            &tddy_fs_testing::DiskFs,
            original.clone(),
            Some(&dir),
            None,
            CTX_TEST_PRIMARY_DOC,
        );

        // Then
        assert!(
            result.starts_with("<context-reminder>"),
            "result must start with context-reminder tag"
        );
        assert!(
            result.contains("**CRITICAL FOR CONTEXT AND SUMMARY**"),
            "result must contain header marker inside context-reminder"
        );
        assert!(
            result.contains("</context-reminder>"),
            "result must contain closing context-reminder tag"
        );
        let close_tag = "</context-reminder>";
        let close_pos = result.find(close_tag).expect("must find closing tag");
        let after_tag = &result[close_pos + close_tag.len()..];
        let body = after_tag.trim_start_matches('\n');
        assert_eq!(
            body, original,
            "original prompt must appear verbatim after the context-reminder block"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ── context-reminder tags wrap the header block ────────────────────────────

    #[test]
    fn prepend_wraps_the_header_in_context_reminder_tags() {
        // Given
        let dir = temp_session_dir("wrap-tags");
        fs::write(dir.join("SessionDoc.md"), "# Doc").unwrap();

        // When
        let result = prepend_context_header(
            &tddy_fs_testing::DiskFs,
            "Task.".to_string(),
            Some(&dir),
            None,
            CTX_TEST_PRIMARY_DOC,
        );

        // Then
        assert!(
            result.starts_with("<context-reminder>\n"),
            "header block must start with <context-reminder> and newline"
        );
        let inner_start = "<context-reminder>\n".len();
        let inner = &result[inner_start..];
        assert!(
            inner.starts_with("**CRITICAL FOR CONTEXT AND SUMMARY**"),
            "first line inside tags must be the marker"
        );
        assert!(
            result.contains("\n</context-reminder>\n"),
            "closing tag must be followed by newline before prompt body"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ── AC (R9): context header lists refactoring-plan.md when in the basename list ─

    #[test]
    fn context_header_includes_refactoring_plan_when_it_is_in_the_basename_list() {
        // Given
        let dir = temp_session_dir("includes-refactoring-plan");
        fs::write(
            dir.join("refactoring-plan.md"),
            "# Refactoring Plan\n## Tasks\n- Rename",
        )
        .unwrap();

        // When
        let header = build_context_header_on(
            &tddy_fs_testing::DiskFs,
            Some(&dir),
            None,
            CTX_TEST_REFACTOR,
        );

        // Then
        assert!(
            header.contains("refactoring-plan.md:"),
            "artifact list must include refactoring-plan.md so it appears in context headers, \
             got header: {:?}",
            header
        );
        let _ = fs::remove_dir_all(&dir);
    }

    // ── AC7: no-op when header is empty ──────────────────────────────────────

    #[test]
    fn prepend_returns_the_original_prompt_unchanged_when_no_header_exists() {
        // Given — no .md files → build_context_header returns ""
        let dir = temp_session_dir("prepend-noop");
        let original = "Do the task.".to_string();

        // When
        let result = prepend_context_header(
            &tddy_fs_testing::DiskFs,
            original.clone(),
            Some(&dir),
            None,
            CTX_TEST_PRIMARY_DOC,
        );

        // Then
        assert_eq!(
            result, original,
            "prompt must be unchanged when no header is needed"
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
