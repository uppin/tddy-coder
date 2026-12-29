# Architecture

## Purpose

**`tddy-workflow`** holds workflow-neutral helpers for **where** session artifacts live on disk, so the workflow engine does not embed fixed basenames (such as `PRD.md`) or ad-hoc path rules.

Recipes in **`tddy-workflow-recipes`** combine **`SessionArtifactManifest`** (defaults and known keys) with these functions to resolve reads and elicitation.

## `hints` module

- **`PermissionHint`**: `ReadOnly` or `AcceptEdits`. Backend-agnostic; each backend maps it to its
  own flags (Claude permission mode, Cursor and Codex sandbox options).
- **`GoalHints`**: per-goal backend configuration a recipe produces — display name, permission,
  allowed tools, default model, whether agent output streams, vendor plan mode, and whether a Claude
  non-zero exit counts as success when stdout carries a structured response.

Both are plain data that a backend reads and a recipe produces. Keeping them here keeps
`tddy-agent-backend` below `tddy-workflow-engine`. `tddy_core::workflow::recipe::{GoalHints,
PermissionHint}` still resolve, through the engine's re-export.

## `artifact_paths` module

Pure path and ordering helpers with no filesystem I/O:

- **`session_artifacts_root`**: `session_dir/artifacts/` for new layouts.
- **`canonical_artifact_write_path`**: preferred write path under `artifacts/` for a basename.
- **`SESSION_ATTACHMENTS_SUBDIR`** / **`session_attachments_root`**: `session_dir/artifacts/attachments/` for user-attached documents (recipe-independent session artifacts).
- **`canonical_attachment_write_path`**: preferred write path under `artifacts/attachments/` for a basename (no validation — policy lives in **`tddy-session-files`** `session_attachments`).
- **`session_artifact_candidates`**: ordered candidate paths for a basename — `artifacts/<basename>`, then a legacy `<sessions>/<uuid>/<basename>` ancestor if present, then `<session_dir>/<basename>` (deduplicated).
- **`SessionAttachmentFile`** / **`session_attachments_from`**: turns `(PathBuf, u64)` entries into basename-sorted attachment records, skipping entries with no filename.
- **`SESSION_ARTIFACT_READ_PLACEHOLDER`**: message substituted when an artifact is missing or unreadable.

Callers perform disk I/O through their own **`tddy-fs`** handle — composing `tddy_fs::first_existing_file` over `session_artifact_candidates`, or `tddy_fs::regular_files_in` into `session_attachments_from` (hosted as `list_session_attachments[_on]` in **`tddy-session-files`**).

Product contract for attachments: [session-attachments.md](../../../docs/ft/coder/session-attachments.md).

## `pr_docs` module

The per-PR documents of a PR stack: their basenames, the headings a per-PR changeset carries, and the
path of a node's documents under `session_artifacts_root`. `tddy-work-queue` re-exports it at `docs`;
`tddy-session-files` names it here, so it needs no edge to the work queue.

## `session_type` module

- **`NO_AGENT_SESSION_TYPE`** (`"workspace"`): the wire value of a session with no agent of its own —
  a worktree and a session room, whose agents (if any) join from its roster. It is the one session
  type no tool file declares; every other is declared by a tool file's `extensions.session`
  (`tddy-coding-agent-specs`, which re-exports both names). See
  [Session types are declared](../../../docs/ft/daemon/session-agent-roster.md#session-types-are-declared).
- **`is_no_agent_session_type(session_type)`**: whether the trimmed value is that word. Every check of
  the no-agent session type goes through it.

It lives here because this is the lowest crate every reader of a session type already depends on.

## Related

- **`tddy-workflow-engine`** (re-exported by `tddy-core`): `WorkflowRecipe` trait (`uses_primary_session_document`, `read_primary_session_document_utf8`).
- **`tddy-workflow-recipes`**: `SessionArtifactManifest`, `TddRecipe`, hook implementations.

## `context_keys`

`context_keys::GITHUB_PR_TOOLS_AVAILABLE_KEY` names the workflow-context value (`bool`) that says
whether the agent's GitHub PR tools can authenticate. It is defined here, beside the workflow
vocabulary, so the presenter that seeds it and the recipes' hooks that read it name one string.
