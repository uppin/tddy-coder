import React from "react";
import type { Client } from "@connectrpc/connect";
import type { SessionService } from "tddy-client-web/gen/session_pb";
import type { ProjectService } from "tddy-client-web/gen/project_pb";
import type { CatalogService } from "tddy-client-web/gen/catalog_pb";
import type { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import type { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import type { TaskService } from "tddy-client-web/gen/tasks_pb";
import { Button } from "tddy-ui-web";
import { CreateSessionPane, type CreateSessionInitialValues } from "./CreateSessionPane";
import type { HandedOff } from "./handedOffStarts";

type ConnectionClient = Client<typeof SessionService>;
type ProjectClient = Client<typeof ProjectService>;
type CatalogClient = Client<typeof CatalogService>;
type SessionFilesClient = Client<typeof SessionFilesService>;
type WorktreeClient = Client<typeof WorktreeService>;
type TaskClient = Client<typeof TaskService>;

export interface CreateSessionDialogProps {
  open: boolean;
  client: ConnectionClient;
  projectClient: ProjectClient;
  catalogClient: CatalogClient;
  /**
   * The session-files service on the same host as `client` — the form stages its local attachments
   * through it. Required for the reason `worktreeClient` is: without one a staged upload silently
   * has nowhere to go.
   */
  sessionFilesClient: SessionFilesClient;
  /**
   * The worktree service on the same host as `client` — the host-document picker's tree scopes
   * browse through it. Required for the reason `HostDocumentPicker.worktreeClient` is: without one
   * the tree scopes list nothing, and nothing is what an empty worktree looks like.
   */
  worktreeClient: WorktreeClient;
  /** Cancels a start in progress (see `CreateSessionPaneProps.taskClient`); without one Cancel stays disabled while a start runs. */
  taskClient?: TaskClient;
  sessionToken: string;
  onClose: () => void;
  /** The start created `sessionId` — after the dialog closed, once the start is handed off (`#start-tab` 8/8). */
  onCreated: (sessionId: string) => void;
  /**
   * The start has its task and was handed off (`#start-tab` 8/8): the caller closes the dialog.
   *
   * TODO(pane-handoff): implement — passed to the pane as its `onHandedOff`.
   */
  onHandedOff?: (start: HandedOff) => void;
  initialValues?: CreateSessionInitialValues;
}

/**
 * Overlay dialog that hosts the shared {@link CreateSessionPane}. Used by the PR-stack "Start
 * session" flow to let the operator review and adjust the pre-filled fields (branch, prompt, stack
 * parent) before the child session spawns. Follows the same hand-rolled overlay pattern as
 * `CodexOAuthDialog` (no shadcn Dialog in this app).
 */
export function CreateSessionDialog({
  open,
  client,
  projectClient,
  catalogClient,
  sessionFilesClient,
  worktreeClient,
  taskClient,
  sessionToken,
  onClose,
  onCreated,
  initialValues,
}: CreateSessionDialogProps) {
  if (!open) {
    return null;
  }

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
      data-testid="create-session-dialog"
      role="dialog"
      aria-modal="true"
      aria-label="New session"
    >
      <div className="bg-card text-card-foreground border-border flex max-h-[90vh] w-full max-w-lg flex-col overflow-hidden rounded-xl border shadow-lg">
        <div className="border-border flex items-center justify-between border-b px-4 py-3">
          <h2 className="text-sm font-semibold">New session</h2>
          <Button
            type="button"
            variant="outline"
            size="sm"
            data-testid="create-session-dialog-close"
            onClick={onClose}
          >
            Close
          </Button>
        </div>

        <div className="min-h-0 flex-1 overflow-auto">
          <CreateSessionPane
            client={client}
            projectClient={projectClient}
            catalogClient={catalogClient}
            sessionFilesClient={sessionFilesClient}
            worktreeClient={worktreeClient}
            taskClient={taskClient}
            sessionToken={sessionToken}
            initialValues={initialValues}
            onCancel={onClose}
            onCreated={onCreated}
          />
        </div>
      </div>
    </div>
  );
}
