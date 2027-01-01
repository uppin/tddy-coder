//! The first prompt of a CLI agent session, naming the request's materialized attachments.
//!
//! Read by the launch topic's CLI starts and by the split topic's agent spawn, so it sits in the
//! split topic, which the launch topic calls: the other direction would make the split topic call
//! up. Each caller materializes the attachments first.
//!
//! PRD: `docs/ft/coder/pr-stack-docs.md` § Attaching documents to the child session.

use std::path::Path;

use tddy_service_interface::proto::session::{
    session_attachment::Source, SessionAttachment, StartSessionRequest,
};
use tddy_service_interface::proto::types::HostDocumentScope;
use tddy_workflow::pr_docs::{NODE_CHANGESET_BASENAME, NODE_DOCS_SUBDIR};
use tddy_workflow::SESSION_ATTACHMENTS_SUBDIR;

use tddy_session_files_api::api::attachment_prompt::AttachmentHome;

use crate::attachment_prompt::attachments_prompt_line;

/// The session's first prompt, with a line naming the attached changeset when one materialized,
/// and a line naming every attached file by the path its agent reads it at — in the session
/// directory, or, for a start on a target (`target`, or an ssh exec host), its copy in the
/// worktree there.
///
/// The single rule both spawn paths apply — the agent's `work_item_spawn_session` and the
/// operator's Start-session dialog — so a child cannot differ by how it was started. Fed the
/// attachments that **actually materialized**, never the ones that were asked for: a prompt naming
/// a document the child does not hold sends the agent hunting for a file that is not there.
pub fn attached_initial_prompt(
    req: &StartSessionRequest,
    materialized: &[SessionAttachment],
    sessions_base: &Path,
    session_id: &str,
) -> String {
    let prompt = prompt_with_attached_changeset(req.initial_prompt.trim(), materialized);
    let session_dir =
        tddy_core::session_lifecycle::unified_session_dir_path(sessions_base, session_id);
    let on_target = req.target.is_some() || !req.ssh_config_host.trim().is_empty();
    let home = if on_target {
        AttachmentHome::TargetWorktree
    } else {
        AttachmentHome::SessionDir(&session_dir)
    };
    match attachments_prompt_line(materialized, home) {
        Some(line) if prompt.is_empty() => line,
        Some(line) => format!("{prompt}\n\n{line}"),
        None => prompt,
    }
}

/// Whether an attachment is the per-PR changeset a `write-stack-docs` pass authored — as opposed to
/// a file the operator happened to attach under the same name.
///
/// Recognised by its **source**, not its destination: only a `SESSION_ARTIFACT` document read from
/// `prs/<node_id>/changeset.md` on the orchestrator qualifies. Matching the destination basename
/// instead would fire for anyone who drags a file called `changeset.md` into the Start-session
/// dialog, and would miss the same document once the operator renames the row.
fn is_node_changeset(attachment: &SessionAttachment) -> bool {
    let Some(Source::HostDocument(host_document)) = attachment.source.as_ref() else {
        return false;
    };
    if host_document.scope != HostDocumentScope::SessionArtifact as i32 {
        return false;
    }
    let segments: Vec<&str> = host_document.relative_path.split('/').collect();
    matches!(
        segments.as_slice(),
        [NODE_DOCS_SUBDIR, node_id, NODE_CHANGESET_BASENAME] if !node_id.is_empty()
    )
}

/// The line appended to a child's `initial_prompt` naming its attached changeset, so the agent reads
/// its boundaries before writing code rather than finding the file by chance.
///
/// Mirrors the grill-me hand-off, which names the brief's path in the spawned conversation's prompt.
/// Returns `None` when no changeset was attached — there is nothing to point at.
fn attached_changeset_prompt_line(attachments: &[SessionAttachment]) -> Option<String> {
    attachments
        .iter()
        .find(|a| is_node_changeset(a))
        .map(|attachment| {
            format!(
            "Read your changeset at artifacts/{SESSION_ATTACHMENTS_SUBDIR}/{} before writing code \
             — it states this PR's responsibility, its boundaries, and what each dependency \
             delivers.",
            attachment.basename
        )
        })
}

/// A child's `initial_prompt`, extended with [`attached_changeset_prompt_line`] when its documents
/// include the node's changeset.
fn prompt_with_attached_changeset(
    initial_prompt: &str,
    materialized: &[SessionAttachment],
) -> String {
    match attached_changeset_prompt_line(materialized) {
        Some(line) => format!("{initial_prompt}\n\n{line}"),
        None => initial_prompt.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;
    use tddy_service_interface::proto::session::{HostDocumentRef, StagedAttachmentRef};

    use super::*;

    const ORCHESTRATOR_ID: &str = "018f1111-aaaa-7000-1111-000000000001";
    const ORCHESTRATOR_HOST: &str = "daemon-alpha";

    fn an_attached_host_document(basename: &str, relative_path: &str) -> SessionAttachment {
        SessionAttachment {
            basename: basename.to_string(),
            source: Some(Source::HostDocument(HostDocumentRef {
                daemon_instance_id: ORCHESTRATOR_HOST.to_string(),
                scope: HostDocumentScope::SessionArtifact as i32,
                session_id: ORCHESTRATOR_ID.to_string(),
                project_id: String::new(),
                relative_path: relative_path.to_string(),
            })),
        }
    }

    /// The documents a documented node `n1`'s child is offered.
    fn a_documented_nodes_attachments() -> Vec<SessionAttachment> {
        vec![
            an_attached_host_document("PRD.md", "prs/n1/PRD.md"),
            an_attached_host_document("changeset.md", "prs/n1/changeset.md"),
            an_attached_host_document("pr-stack-plan.md", "pr-stack-plan.md"),
        ]
    }

    /// The documents a node is offered when the docs pass has not run for it.
    fn an_undocumented_nodes_attachments() -> Vec<SessionAttachment> {
        vec![an_attached_host_document(
            "pr-stack-plan.md",
            "pr-stack-plan.md",
        )]
    }

    // ── The changeset line ───────────────────────────────────────────────────────────────────

    #[test]
    fn the_prompt_line_names_the_attached_changeset_by_path() {
        // Given
        let attachments = a_documented_nodes_attachments();

        // When
        let line = attached_changeset_prompt_line(&attachments);

        // Then — the child reads its boundaries before writing code
        assert_eq!(
            line,
            Some("Read your changeset at artifacts/attachments/changeset.md before writing code — it states this PR's responsibility, its boundaries, and what each dependency delivers.".to_string())
        );
    }

    #[test]
    fn no_prompt_line_is_produced_when_no_changeset_was_attached() {
        // Given — a node started before the docs pass ran
        let attachments = an_undocumented_nodes_attachments();

        // When
        let line = attached_changeset_prompt_line(&attachments);

        // Then — pointing at a file that is not there would send the agent hunting
        assert_eq!(line, None);
    }

    // ── Whose changeset is it ────────────────────────────────────────────────────────────────

    /// The rule runs on every session start, not just a planned PR's. An operator dropping their own
    /// notes into the dialog must not be told to read boundaries nobody wrote.
    #[test]
    fn a_file_the_operator_uploaded_is_not_taken_for_the_nodes_changeset() {
        // Given — staged bytes the operator happened to name `changeset.md`
        let attachments = vec![SessionAttachment {
            basename: NODE_CHANGESET_BASENAME.to_string(),
            source: Some(Source::Staged(StagedAttachmentRef {
                daemon_instance_id: ORCHESTRATOR_HOST.to_string(),
                staging_id: "018f2222-bbbb-7000-2222-000000000002".to_string(),
                file_name: NODE_CHANGESET_BASENAME.to_string(),
            })),
        }];

        // When
        let line = attached_changeset_prompt_line(&attachments);

        // Then
        assert_eq!(line, None);
    }

    #[test]
    fn a_changeset_outside_a_nodes_documents_directory_is_not_the_nodes() {
        // Given — a session artifact of the same name, but not one the docs pass wrote
        let attachments = vec![an_attached_host_document(
            NODE_CHANGESET_BASENAME,
            NODE_CHANGESET_BASENAME,
        )];

        // When
        let line = attached_changeset_prompt_line(&attachments);

        // Then
        assert_eq!(line, None);
    }

    #[test]
    fn a_nodes_changeset_is_recognised_by_where_it_is_read_from() {
        // Given — the dialog lets the operator rename a row, so the destination is not the tell
        let attachments = vec![an_attached_host_document(
            "n1-boundaries.md",
            "prs/n1/changeset.md",
        )];

        // When
        let line = attached_changeset_prompt_line(&attachments);

        // Then — recognised by its source, named by where it actually landed
        assert!(
            line.expect("a node's changeset must be recognised however it was renamed")
                .contains("artifacts/attachments/n1-boundaries.md"),
            "the line must name the destination the document was written to"
        );
    }

    // ── The prompt ───────────────────────────────────────────────────────────────────────────

    #[test]
    fn a_childs_prompt_gains_the_line_naming_its_changeset() {
        // Given
        let attachments = a_documented_nodes_attachments();

        // When
        let prompt =
            prompt_with_attached_changeset("Token store\n\nAdds a token store.", &attachments);

        // Then — the node's own brief first, then where to read its boundaries
        assert_eq!(
            prompt,
            format!(
                "Token store\n\nAdds a token store.\n\n{}",
                attached_changeset_prompt_line(&attachments).expect("a changeset was attached")
            )
        );
    }

    #[test]
    fn a_childs_prompt_is_untouched_when_no_changeset_was_attached() {
        // Given — the docs pass has not run for this node
        let attachments = an_undocumented_nodes_attachments();

        // When
        let prompt = prompt_with_attached_changeset("Token store", &attachments);

        // Then
        assert_eq!(prompt, "Token store");
    }
}
