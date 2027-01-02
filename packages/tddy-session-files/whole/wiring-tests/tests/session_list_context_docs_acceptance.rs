//! Acceptance: the context documents of a session, as list enrichment surfaces them —
//! the recipe manifest's docs and the operator's attachments, in manifest order, on the
//! proto `SessionEntry.context_docs` list the web Docs tab and child "Start session"
//! prompts read.
//!
//! These suites drive the real listing, made as a session host makes it (through
//! `SessionFilesOnHost`, over the git stub and the disk filesystem), through
//! `tddy-session-activity`'s enrichment, so they live with the wiring that joins the two: the
//! enrichment takes the `SessionContextDocs` port, and this package hands it the implementation.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_service::proto::session::SessionEntry as ProtoSessionEntry;
use tddy_session_activity::session_list_enrichment::apply_session_list_status_to_proto;
use tddy_session_files::host_session_files::SessionFilesOnHost;
use tddy_session_files_api::api::context_docs::SessionContextDocs;
use tddy_session_files_api::api::host_session_files::{HostSessionFilesSource, LaunchFilesHost};
use tempfile::tempdir;

/// The real context-doc listing of a host, over the git stub and the disk filesystem.
fn session_context_docs() -> Arc<dyn SessionContextDocs> {
    let fs = tddy_fs_testing::disk_fs();
    let config = tddy_session_lifecycle::test_util::test_config(Arc::clone(&fs));
    let host_files = SessionFilesOnHost {
        manifests: Arc::new(tddy_workflow_recipes::recipe_resolve::RecipeManifests {
            worktrees: tddy_core::git_session_worktree_setup,
        }),
    };
    host_files
        .launch_files(LaunchFilesHost {
            peer_routing: tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config),
            config,
            tddy_data_dir: PathBuf::new(),
            staging_base_dir: PathBuf::new(),
            fs: Arc::clone(&fs),
            git: Arc::new(|| Ok(tddy_workspace_bins::git_stub::git_program())),
            projects: Arc::new(tddy_projects::project_storage::FileProjectStore::new(
                Arc::clone(&fs),
            )),
            worktree_files: None,
        })
        .context_docs(
            tddy_workspace_bins::git_stub::git_program(),
            Arc::new(tddy_git::GitCli),
            fs,
        )
        .expect("a host with session files lists context documents")
}

// ---------------------------------------------------------------------------
// Acceptance tests: context_docs enrichment (Milestone C)
// ---------------------------------------------------------------------------

/// `apply_context_docs_to_proto_lists_the_recipe_manifest_docs` — a pr-stack session whose
/// `changeset.yaml` names the recipe and whose `artifacts/` holds `exploration.md` must have
/// that doc surfaced on the proto `SessionEntry.context_docs` list (new repeated field), so the
/// web Docs tab and child "Start session" prompts can reference it.
#[test]
fn apply_context_docs_to_proto_lists_the_recipe_manifest_docs() {
    let dir = tempdir().unwrap();
    let session_dir = dir.path();

    fs::write(
        session_dir.join(tddy_changeset_format::session_metadata::SESSION_METADATA_FILENAME),
        r"session_id: ctx-docs-sess
project_id: proj-ctx-docs
created_at: '2026-07-01T10:00:00Z'
updated_at: '2026-07-01T10:05:00Z'
status: active
repo_path: /tmp/repo
pid: 88
",
    )
    .unwrap();

    fs::write(
        session_dir.join("changeset.yaml"),
        r"version: 1
models: {}
sessions: []
state:
  current: Init
  updated_at: '2026-07-01T10:05:00Z'
  history:
    - state: Init
      at: '2026-07-01T10:05:00Z'
recipe: bugfix
",
    )
    .unwrap();

    let artifacts = session_dir.join("artifacts");
    fs::create_dir_all(&artifacts).unwrap();
    fs::write(
        artifacts.join("exploration.md"),
        "# Exploration\n- src/lib.rs:1\n",
    )
    .unwrap();

    // When
    let mut proto = ProtoSessionEntry {
        session_id: "ctx-docs-sess".to_string(),
        ..Default::default()
    };
    apply_session_list_status_to_proto(
        session_context_docs().as_ref(),
        &tddy_fs_testing::disk_fs(),
        Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
        session_dir,
        &mut proto,
    )
    .expect("apply must not error");

    // Then — the exploration context doc is surfaced on the proto row with its basename and
    // on-disk existence
    let exploration = proto
        .context_docs
        .iter()
        .find(|d| d.key == "exploration")
        .expect("a bugfix SessionEntry must carry the exploration context doc");
    assert_eq!(
        exploration.basename, "exploration.md",
        "context doc basename must be surfaced"
    );
    assert!(
        exploration.exists,
        "exploration.md is on disk, so its context doc must report exists=true"
    );
}

// ---------------------------------------------------------------------------
// Acceptance tests: attachments on context_docs
// ---------------------------------------------------------------------------

use tddy_service::proto::session::{SessionContextDoc as ProtoContextDoc, SessionContextDocKind};
use tddy_session_files::session_attachments::copy_attachment_into_session_on;
use tddy_session_files_api::api::context_docs::ATTACHMENT_DOC_DESCRIPTION;
use tddy_workflow::session_attachments_root;
use tempfile::TempDir;

/// A session directory on disk — `.session.yaml`, `changeset.yaml`, `artifacts/` — plus a
/// separate directory holding the source files an attachment is copied from. Attachments are
/// written through the production store, so no test fabricates the attachments layout by hand.
struct SessionUnderTest {
    dir: TempDir,
    sources: TempDir,
}

const ATTACH_SESSION_ID: &str = "attach-sess";

/// A session whose `changeset.yaml` names `recipe`.
fn a_session_with_recipe(recipe: &str) -> SessionUnderTest {
    a_session_with_changeset_recipe_line(&format!("recipe: {recipe}\n"))
}

/// A session whose `changeset.yaml` carries no `recipe` field at all.
fn a_session_without_a_recipe() -> SessionUnderTest {
    a_session_with_changeset_recipe_line("")
}

fn a_session_with_changeset_recipe_line(recipe_line: &str) -> SessionUnderTest {
    let session = SessionUnderTest {
        dir: tempdir().unwrap(),
        sources: tempdir().unwrap(),
    };
    let dir = session.dir.path();
    fs::write(
        dir.join(tddy_changeset_format::session_metadata::SESSION_METADATA_FILENAME),
        format!(
            r"session_id: {ATTACH_SESSION_ID}
project_id: proj-attach
created_at: '2026-07-20T10:00:00Z'
updated_at: '2026-07-20T10:05:00Z'
status: active
repo_path: /tmp/repo
pid: 91
"
        ),
    )
    .unwrap();
    fs::write(
        dir.join("changeset.yaml"),
        format!(
            r"version: 1
models: {{}}
sessions: []
state:
  current: Init
  updated_at: '2026-07-20T10:05:00Z'
  history:
    - state: Init
      at: '2026-07-20T10:05:00Z'
{recipe_line}"
        ),
    )
    .unwrap();
    fs::create_dir_all(dir.join("artifacts")).unwrap();
    session
}

impl SessionUnderTest {
    fn path(&self) -> &Path {
        self.dir.path()
    }

    /// Writes a recipe-owned artifact straight into `artifacts/`, as a recipe writer does.
    fn with_manifest_artifact(self, basename: &str, contents: &str) -> Self {
        fs::write(self.path().join("artifacts").join(basename), contents).unwrap();
        self
    }

    /// Attaches a document through the production store.
    fn with_attachment(self, basename: &str, contents: &str) -> Self {
        let source = self.sources.path().join(basename);
        fs::write(&source, contents).unwrap();
        copy_attachment_into_session_on(&tddy_fs_testing::DiskFs, self.path(), &source, basename)
            .expect("attaching a document must succeed");
        self
    }

    /// Runs list enrichment over the session and returns the populated proto row.
    fn enriched_entry(&self) -> ProtoSessionEntry {
        let mut entry = ProtoSessionEntry {
            session_id: ATTACH_SESSION_ID.to_string(),
            ..Default::default()
        };
        apply_session_list_status_to_proto(
            session_context_docs().as_ref(),
            &tddy_fs_testing::disk_fs(),
            Some(tddy_coding_agent_specs::CodingAgentRegistry::builtin_cached()),
            self.path(),
            &mut entry,
        )
        .expect("enrichment must not error");
        entry
    }
}

/// The one context-doc row with this `kind` and `basename`, failing with the full list otherwise.
fn context_doc<'a>(
    entry: &'a ProtoSessionEntry,
    kind: SessionContextDocKind,
    basename: &str,
) -> &'a ProtoContextDoc {
    entry
        .context_docs
        .iter()
        .find(|d| d.kind == kind as i32 && d.basename == basename)
        .unwrap_or_else(|| {
            panic!(
                "expected a {kind:?} context doc named {basename:?}, got {:?}",
                context_doc_kinds_and_basenames(entry)
            )
        })
}

/// `(kind, basename)` for every context-doc row, in the order the wire carries them.
fn context_doc_kinds_and_basenames(
    entry: &ProtoSessionEntry,
) -> Vec<(SessionContextDocKind, String)> {
    entry
        .context_docs
        .iter()
        .map(|d| {
            let kind = SessionContextDocKind::try_from(d.kind).unwrap_or_else(|_| {
                panic!(
                    "context doc {:?} carries an unknown kind value {}",
                    d.basename, d.kind
                )
            });
            (kind, d.basename.clone())
        })
        .collect()
}

trait ProtoContextDocAssertions {
    fn assert_path(&self, expected: &Path) -> &Self;
    fn assert_size_bytes(&self, expected: u64) -> &Self;
    fn assert_exists(&self, expected: bool) -> &Self;
    fn assert_description(&self, expected: &str) -> &Self;
}

impl ProtoContextDocAssertions for ProtoContextDoc {
    fn assert_path(&self, expected: &Path) -> &Self {
        assert_eq!(
            self.path,
            expected.to_string_lossy(),
            "context doc {:?} path",
            self.basename
        );
        self
    }

    fn assert_size_bytes(&self, expected: u64) -> &Self {
        assert_eq!(
            self.size_bytes, expected,
            "context doc {:?} size_bytes",
            self.basename
        );
        self
    }

    fn assert_exists(&self, expected: bool) -> &Self {
        assert_eq!(
            self.exists, expected,
            "context doc {:?} on-disk existence",
            self.basename
        );
        self
    }

    fn assert_description(&self, expected: &str) -> &Self {
        assert_eq!(
            self.description, expected,
            "context doc {:?} description",
            self.basename
        );
        self
    }
}

#[test]
fn an_attachment_copied_into_a_session_surfaces_on_the_proto_entry_with_the_attachment_kind() {
    // Given — a bugfix session with one attached document
    let session =
        a_session_with_recipe("bugfix").with_attachment("requirements.md", "# Requirements\n");

    // When — list enrichment builds the proto row the web reads
    let entry = session.enriched_entry();

    // Then — the attachment is listed with its stored path, byte size, and a description
    context_doc(&entry, SessionContextDocKind::Attachment, "requirements.md")
        .assert_path(&session_attachments_root(session.path()).join("requirements.md"))
        .assert_size_bytes("# Requirements\n".len() as u64)
        .assert_exists(true)
        .assert_description(ATTACHMENT_DOC_DESCRIPTION);
}

#[test]
fn manifest_context_docs_keep_the_manifest_kind_when_the_session_also_has_attachments() {
    // Given — a bugfix session holding the recipe's exploration doc and one attachment
    let session = a_session_with_recipe("bugfix")
        .with_manifest_artifact("exploration.md", "# Exploration\n")
        .with_attachment("notes.md", "later\n");

    // When
    let entry = session.enriched_entry();

    // Then — the recipe's docs keep MANIFEST and come first in manifest order; the attachment follows
    assert_eq!(
        context_doc_kinds_and_basenames(&entry),
        vec![
            (SessionContextDocKind::Manifest, "fix-plan.md".to_string()),
            (
                SessionContextDocKind::Manifest,
                "exploration.md".to_string()
            ),
            (SessionContextDocKind::Attachment, "notes.md".to_string()),
        ],
        "recipe-owned docs must stay MANIFEST and precede attachments"
    );
}

#[test]
fn an_attachment_named_like_a_recipe_artifact_does_not_replace_the_manifest_row() {
    // Given — the recipe's own exploration.md and an attachment that happens to share its name
    let session = a_session_with_recipe("bugfix")
        .with_manifest_artifact("exploration.md", "# Recipe exploration\n")
        .with_attachment("exploration.md", "# My notes\n");

    // When
    let entry = session.enriched_entry();

    // Then — two rows survive: the recipe's file under artifacts/, the attachment under attachments/
    context_doc(&entry, SessionContextDocKind::Manifest, "exploration.md")
        .assert_path(&session.path().join("artifacts").join("exploration.md"))
        .assert_size_bytes("# Recipe exploration\n".len() as u64);
    context_doc(&entry, SessionContextDocKind::Attachment, "exploration.md")
        .assert_path(&session_attachments_root(session.path()).join("exploration.md"))
        .assert_size_bytes("# My notes\n".len() as u64);
}

#[test]
fn a_session_with_no_recipe_still_surfaces_its_attachments_on_the_proto_entry() {
    // Given — a session whose changeset names no recipe, with one attached document
    let session = a_session_without_a_recipe().with_attachment("spec.pdf", "%PDF-1.4\n");

    // When
    let entry = session.enriched_entry();

    // Then — the manifest half is empty, and the attachment is listed regardless
    assert_eq!(
        context_doc_kinds_and_basenames(&entry),
        vec![(SessionContextDocKind::Attachment, "spec.pdf".to_string())],
        "attachments must not depend on recipe resolution"
    );
}

#[test]
fn a_session_with_an_unknown_recipe_still_surfaces_its_attachments_on_the_proto_entry() {
    // Given — a session whose changeset names an unknown recipe, with one attached document
    let session =
        a_session_with_recipe("not-a-real-recipe").with_attachment("spec.pdf", "%PDF-1.4\n");

    // When
    let entry = session.enriched_entry();

    // Then — the manifest half is empty, and the attachment is listed regardless
    assert_eq!(
        context_doc_kinds_and_basenames(&entry),
        vec![(SessionContextDocKind::Attachment, "spec.pdf".to_string())],
        "attachments must not depend on recipe resolution"
    );
}
