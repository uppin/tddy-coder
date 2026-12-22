/**
 * The new-session form's contract with its callers: the services it is given, the callbacks it
 * answers on, and the optional pre-fill a caller that already knows what the session should look
 * like hands it. Lifted out of `CreateSessionPane.tsx` unchanged — `CreateSessionPane` re-exports
 * `CreateSessionInitialValues`, so every existing import keeps working.
 */

import type { Client } from "@connectrpc/connect";
import type { SessionService } from "tddy-client-web/gen/session_pb";
import type { ProjectService } from "tddy-client-web/gen/project_pb";
import type { CatalogService } from "tddy-client-web/gen/catalog_pb";
import type { AccountsService } from "tddy-client-web/gen/accounts_pb";
import type { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import type { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import type { TaskService } from "tddy-client-web/gen/tasks_pb";
import type { BranchWorktreeIntent } from "./lib/branchConflict";
import type { InitialAttachment } from "./attachments/pendingAttachment";
import type { BaseBranchOption } from "./baseBranchOptions";
import type { SessionType } from "./createSessionRequest";
import type { StartSessionRequestInit } from "./hooks/useSessionAttachments";
import type { HandedOff } from "./handedOffStarts";

type ConnectionClient = Client<typeof SessionService>;
type ProjectClient = Client<typeof ProjectService>;
type CatalogClient = Client<typeof CatalogService>;
type AccountsClient = Client<typeof AccountsService>;
type SessionFilesClient = Client<typeof SessionFilesService>;
type WorktreeClient = Client<typeof WorktreeService>;
type TaskClient = Client<typeof TaskService>;

type BranchIntent = BranchWorktreeIntent;

/**
 * Optional pre-fill for the form's fields. Used when the pane is opened from a context that already
 * knows what the session should look like (e.g. the PR-stack "Start session" flow pre-fills the
 * branch, prompt, and stack parent). Any field left unset keeps the form's own default.
 */
export type CreateSessionInitialValues = Partial<{
  sessionType: SessionType;
  projectId: string;
  recipe: string;
  model: string;
  permissionMode: string;
  dangerouslySkipPermissions: boolean;
  workQueueParent: string;
  /**
   * The planned node in {@link workQueueParent}'s stack that this session materializes. Sent as
   * `StartSessionRequest.work_item_id` so the daemon links the node by identity instead of matching
   * on the branch the spawn creates (D34) — the operator can rename that branch in this very form
   * before confirming, and a daemon on another host than the orchestrator cannot read its stack to
   * derive anything from it. Empty for every other caller, which keeps the branch-derived local
   * lookup the agent's own `spawn-child` relies on.
   */
  workItemId: string;
  branchIntent: BranchIntent;
  newBranchName: string;
  /**
   * Existing branch to pre-select in "Work on existing branch" mode — e.g. the branch a planned PR
   * already owns, which is resumed rather than re-created. Survives the async `ListProjectBranches`
   * load, which would otherwise auto-select the project's first branch.
   *
   * Named the way the rest of the domain names a branch (`feature/x`); the picker's own options are
   * remote-tracking refs (`origin/feature/x`) and are matched on the local name behind them.
   */
  selectedBranch: string;
  /** Pre-check state for the "Create Remote Branch" toggle (new-branch mode). Defaults to unchecked. */
  createRemoteBranch: boolean;
  /** Concrete base branch shown in the new-branch option: "New branch from base: <baseBranchLabel>". */
  baseBranchLabel: string;
  /**
   * Ordered base-branch options for the "Base branch" selector (planned-PR child sessions). Each
   * option carries the ref it submits and its caption separately: a legacy project's project default
   * is the empty ref the daemon resolves itself, which needs a label naming it rather than a blank
   * option (see `baseBranchChoice`).
   */
  baseBranchOptions: BaseBranchOption[];
  /**
   * Pre-selected base branch in the "Base branch" selector — the caller's derived base, which is
   * always one of `baseBranchOptions`.
   */
  selectedBaseBranch: string;
  initialPrompt: string;
  daemonInstanceId: string;
  /**
   * Documents the form opens with already attached — a *default* the operator can drop, not an
   * invariant. Used by the PR-stack Start-session flow, which pre-attaches the planned node's own
   * PRD and changeset plus the stack's shared documents (docs/ft/coder/pr-stack-docs.md).
   */
  attachments: InitialAttachment[];
}>;

export interface CreateSessionPaneProps {
  client: ConnectionClient;
  /** `project.ProjectService` on the same host as `client` — project registry reads. */
  projectClient: ProjectClient;
  /** `catalog.CatalogService` on the same host as `client` — tools, agents and model probes. */
  catalogClient: CatalogClient;
  /**
   * `accounts.AccountsService` on the same host as `client` — the provider accounts a session's
   * harness may run on (`ListProviderRoutes`) and their models. Absent: no provider picker is
   * shown, and every session runs on its harness's vendor.
   */
  accountsClient?: AccountsClient;
  /**
   * The session-files service on the same host as `client` — the form stages its local attachments
   * and lists the upload scope through it. Required for the reason `worktreeClient` is: without one
   * a staged upload silently has nowhere to go.
   */
  sessionFilesClient: SessionFilesClient;
  /**
   * The worktree service on the same host as `client` — the host-document picker's tree scopes
   * browse through it. Required for the reason `HostDocumentPicker.worktreeClient` is: without one
   * the tree scopes list nothing, and nothing is what an empty worktree looks like.
   */
  worktreeClient: WorktreeClient;
  /**
   * Cancels a start in progress: the stream's first event names the task the start runs as, and
   * Cancel calls `CancelTask` on it. Without one, Cancel stays disabled while a start runs.
   */
  taskClient?: TaskClient;
  sessionToken: string;
  onCancel: () => void;
  /**
   * The start created `sessionId`. Once the pane hands its starts off (`#start-tab` 8/8) this runs as
   * the handed-off start's success follow-up, after the pane has already left for the Progress tab.
   */
  onCreated: (sessionId: string) => void;
  /**
   * The start has its task and was handed off to the screen's `HandedOffStartsProvider`
   * (`#start-tab` 8/8): the caller adds its row and opens its Progress tab (the PR-stack dialog
   * closes). The pane shows no step list or Cancel of its own. Required: a pane that hands off
   * with nobody to open the tab is a bug, not a mode. The main variant never hands off (it starts
   * through `projectHome.onStart`), so its caller passes a no-op.
   */
  onHandedOff: (start: HandedOff) => void;
  initialValues?: CreateSessionInitialValues;
  /**
   * Opens the form in its **main** variant, setting up (or replacing) a project's main session:
   * project and host are fixed, branch, stack, attachments and placement are not offered, only
   * the session types that can run main are selectable, and submitting hands the start spec to
   * `onStart` instead of starting a session itself. Absent: the ordinary New-session form.
   */
  projectHome?: CreateSessionProjectHome;
}

/** What the main variant of the form sets up. See `CreateSessionPaneProps.projectHome`. */
export interface CreateSessionProjectHome {
  projectId: string;
  /** The host main runs on — the one `EnsureProjectHomeSession` is addressed to. */
  daemonInstanceId: string;
  /**
   * Sets main up from the form's start spec (`buildProjectHomeStartSpec`). Rejects with the
   * daemon's reason, which the form shows.
   */
  onStart: (spec: StartSessionRequestInit) => Promise<void>;
}
