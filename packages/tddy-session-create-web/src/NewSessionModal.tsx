import React, { useEffect, useState } from "react";
import type { Client } from "@connectrpc/connect";
import { AccountsService } from "tddy-client-web/gen/accounts_pb";
import { CatalogService } from "tddy-client-web/gen/catalog_pb";
import { ProjectService, type ProjectEntry } from "tddy-client-web/gen/project_pb";
import { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import { SessionService } from "tddy-client-web/gen/session_pb";
import { TerminalSessionService } from "tddy-client-web/gen/terminal_session_pb";
import { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import { hostNotConnectedText, rpcFailureText, useDaemonClient, useDaemons, useSelectedDaemon } from "tddy-client-web";
import { Button } from "tddy-ui-web";
import { CreateSessionAttachmentsSection } from "./CreateSessionAttachmentsSection";
import { BUILT_IN_PROVIDER, CreateSessionProviderField } from "./CreateSessionProviderField";
import { CreateSessionHostField } from "./CreateSessionHostField";
import { inputClass } from "./createSessionFormStyles";
import type { CreateSessionInitialValues } from "./createSessionPaneProps";
import type { KindStorage } from "./lastUsedKind";
import { readLastUsedKind, rememberLastUsedKind } from "./lastUsedKind";
import {
  buildCodingRequest,
  buildMainCheckoutRequest,
  buildShellRequest,
  moreOptionsValues,
  shellTerminalRequest,
  type ShellDirectory,
  type ShellTerminal,
} from "./newSessionModalRequest";
import type { SessionAttachmentInit, StartSessionRequestInit } from "./hooks/useSessionAttachments";
import { buildOrchestratorComposerRequest } from "./orchestratorStartRequest";
import type { NewSessionKind } from "./newSessionKind";
import { NewSessionModalCodingFields } from "./NewSessionModalCodingFields";
import { NewSessionModalKindPicker, type NewSessionKindRefusal } from "./NewSessionModalKindPicker";
import { NewSessionModalShellFields } from "./NewSessionModalShellFields";
import { useNewSessionModalCatalog } from "./useNewSessionModalCatalog";
import { useNewSessionModalStart } from "./useNewSessionModalStart";
import { StartPassphrasePrompt } from "./StartPassphrasePrompt";
import { useSessionAttachments } from "./hooks/useSessionAttachments";
import type { HandedOff } from "./handedOffStarts";

export interface NewSessionModalProps {
  /** The project whose header's "+" opened the modal. */
  projectId: string;
  /** The host the modal opens on — the drawer's selected host; its host picker can change it. */
  daemonInstanceId: string;
  sessionToken: string;
  /**
   * The start has its task and is handed off (`#start-tab` 7/8): the screen adds its row and opens
   * its Progress tab, and the modal closes. The hand-off store keeps reading the start afterwards.
   */
  onHandedOff: (handedOff: HandedOff) => void;
  /**
   * Something after the start did not happen — a Shell start whose tab failed to open — said for
   * the screen to show once it has left the modal. The session itself stays started.
   */
  onNotice: (notice: string) => void;
  /** Close, Escape, or the backdrop: the screen leaves the modal's route. */
  onClose: () => void;
  /** **More options**: the screen opens the New-session form with these values. */
  onMoreOptions: (values: CreateSessionInitialValues) => void;
  /** Where the last-started kind is remembered; the browser's `localStorage` when absent. */
  kindStorage?: KindStorage | null;
}

/**
 * **NewSessionModal** (n34): the dialog a project header's "+" opens, starting a Coding,
 * Orchestrator, Main checkout or Shell session from one prompt box. Replaces `OrchestratorComposer`.
 *
 * Test ids: `new-session-modal` (the dialog), `new-session-modal-kind-<kind>`,
 * `new-session-modal-input`, `new-session-modal-start`, `new-session-modal-error`,
 * `new-session-modal-close`, `new-session-modal-more-options`, `new-session-modal-agent-select`,
 * `new-session-modal-agent-reason-<sessionType>`, `new-session-modal-branch-input`,
 * `new-session-modal-use-composer`, `new-session-modal-shell-directory`,
 * `new-session-modal-shell-worktree`, `new-session-modal-shell-terminal`,
 * `new-session-modal-shell-tmux-name`; and the field pieces' own
 * `create-session-model-select`, `create-session-effort-select`, `create-session-provider-select`,
 * `create-session-host-select`.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md
 */
export function NewSessionModal(props: NewSessionModalProps): React.ReactElement | null {
  const client = useDaemonClient(SessionService);
  const projectClient = useDaemonClient(ProjectService);
  const catalogClient = useDaemonClient(CatalogService);
  const accountsClient = useDaemonClient(AccountsService);
  const sessionFilesClient = useDaemonClient(SessionFilesService);
  const worktreeClient = useDaemonClient(WorktreeService);
  const terminalClient = useDaemonClient(TerminalSessionService);
  const daemons = useDaemons();

  if (!client || !projectClient || !catalogClient || !sessionFilesClient || !worktreeClient) {
    return (
      <div
        data-testid="new-session-modal"
        role="dialog"
        aria-modal="true"
        aria-label="New session"
        className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
      >
        <div className="flex max-h-[90vh] w-full max-w-2xl flex-col overflow-hidden rounded-xl border border-border bg-card text-card-foreground shadow-lg">
          <ModalHeader onClose={props.onClose} />
          <p className="p-6 text-sm text-muted-foreground">{hostNotConnectedText(null)}</p>
        </div>
      </div>
    );
  }

  return (
    <NewSessionModalBody
      {...props}
      client={client}
      projectClient={projectClient}
      catalogClient={catalogClient}
      accountsClient={accountsClient ?? undefined}
      sessionFilesClient={sessionFilesClient}
      worktreeClient={worktreeClient}
      terminalClient={terminalClient}
      daemons={daemons}
    />
  );
}

function ModalHeader({ onClose }: { onClose: () => void }): React.ReactElement {
  return (
    <div className="flex items-center justify-between border-b border-border px-4 py-3">
      <h2 className="text-sm font-semibold">New session</h2>
      <Button type="button" variant="outline" size="sm" data-testid="new-session-modal-close" onClick={onClose}>
        Close
      </Button>
    </div>
  );
}

interface ModalBodyProps extends NewSessionModalProps {
  client: Client<typeof SessionService>;
  projectClient: Client<typeof ProjectService>;
  catalogClient: Client<typeof CatalogService>;
  accountsClient?: Client<typeof AccountsService>;
  sessionFilesClient: Client<typeof SessionFilesService>;
  worktreeClient: Client<typeof WorktreeService>;
  terminalClient: Client<typeof TerminalSessionService> | null;
  daemons: ReturnType<typeof useDaemons>;
}

function NewSessionModalBody({
  projectId,
  daemonInstanceId,
  sessionToken,
  onHandedOff,
  onNotice,
  onClose,
  onMoreOptions,
  kindStorage,
  client,
  projectClient,
  catalogClient,
  accountsClient,
  sessionFilesClient,
  worktreeClient,
  terminalClient,
  daemons,
}: ModalBodyProps): React.ReactElement {
  const { selectedInstanceId } = useSelectedDaemon();
  const connectedInstanceId = selectedInstanceId ?? "";
  // `undefined` means the browser's own storage; `null` means the caller turned the memory off.
  const storage: KindStorage | null =
    kindStorage !== undefined
      ? kindStorage
      : (() => {
          try {
            return window.localStorage;
          } catch {
            return null;
          }
        })();

  const [kind, setKind] = useState<NewSessionKind>(() => readLastUsedKind(storage));
  const [hostId, setHostId] = useState(daemonInstanceId);
  const [prompt, setPrompt] = useState("");
  const [projects, setProjects] = useState<ProjectEntry[]>([]);
  const [stageError, setStageError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    projectClient
      .listProjects({ sessionToken })
      .then((resp) => {
        if (!cancelled) setProjects(resp.projects as ProjectEntry[]);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [projectClient, sessionToken]);

  const hostEntry = daemons.find((d) => d.instanceId === hostId);
  const onDerivedHost = hostEntry?.parent != null;
  // A derived host runs no daemon of its own: its agents, models and saved defaults are its
  // parent's, and its start carries the host's target.
  const resolvedDaemon = hostEntry?.parent ?? hostId;
  const target = hostEntry?.target;

  const catalog = useNewSessionModalCatalog({
    catalogClient,
    accountsClient,
    sessionToken,
    projectId,
    projects,
    kind,
    resolvedDaemon,
    connectedInstanceId,
  });
  const {
    agentsOnHost,
    agentFailures,
    capableAgents,
    projectOnHost,
    savedDefaults,
    sessionType,
    chooseAgent,
    composer,
    setComposer,
    agentModels,
    model,
    setModel,
    effort,
    effortField,
    providerChoice,
    setProviderChoice,
    providerHarness,
    providerRoutes,
    providerAccountId,
    providerBuiltIn,
    offersComposerChoice: offersComposer,
  } = catalog;

  // A kind the chosen host cannot serve is disabled with the reason on its button.
  const kindRefusals: NewSessionKindRefusal = {};
  if (onDerivedHost) {
    kindRefusals.orchestrator = "runs on a daemon only — an orchestrator refuses a target";
    kindRefusals["main-checkout"] = "the primary checkout lives on a daemon";
  } else {
    if (capableAgents.length === 0) {
      kindRefusals.orchestrator = "no served agent can be held read-only";
    }
    if (projectOnHost === undefined) {
      kindRefusals["main-checkout"] = "the project has no primary checkout on this host";
    }
  }

  const sessionAttachments = useSessionAttachments({
    client,
    sessionFilesClient,
    sessionToken,
    sessionDaemonInstanceId: hostId,
  });

  const { start, starting, error } = useNewSessionModalStart(client, terminalClient, onHandedOff, onNotice);
  const shownError = stageError ?? error;

  // -- Shell and branch state ----------------------------------------------------------------------
  const [codingBranch, setCodingBranch] = useState("");
  const [directoryKind, setDirectoryKind] = useState<"home" | "new-worktree" | "existing-worktree">("home");
  const [shellBranch, setShellBranch] = useState("");
  const [worktreePath, setWorktreePath] = useState("");
  const [terminalKind, setTerminalKind] = useState<"bash" | "tmux">("bash");
  const [tmuxName, setTmuxName] = useState("");
  const [worktrees, setWorktrees] = useState<{ path: string; branchLabel: string }[]>([]);
  const directory: ShellDirectory =
    directoryKind === "new-worktree"
      ? { kind: "new-worktree", branchName: shellBranch }
      : directoryKind === "existing-worktree"
        ? { kind: "existing-worktree", path: worktreePath }
        : { kind: "home" };
  const terminal: ShellTerminal = terminalKind === "tmux" ? { kind: "tmux", name: tmuxName } : { kind: "bash" };
  useEffect(() => {
    if (kind !== "shell" || directoryKind !== "existing-worktree" || onDerivedHost) {
      return;
    }
    let cancelled = false;
    worktreeClient
      .listWorktreesForProject({ sessionToken, projectId, refresh: false })
      .then((resp) => {
        if (!cancelled) {
          setWorktrees(resp.worktrees.map((w) => ({ path: w.path, branchLabel: w.branchLabel })));
        }
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [kind, directoryKind, onDerivedHost, worktreeClient, sessionToken, projectId]);

  const canStart =
    !starting &&
    (kind === "shell"
      ? directoryKind !== "existing-worktree" || worktreePath !== ""
      : prompt.trim() !== "" &&
        sessionType !== null &&
        sessionAttachments.problem === null &&
        (kind !== "main-checkout" || projectOnHost !== undefined));

  // What a handed-off start's row calls it: the agent's label, and the branch when one is named.
  const agentLabel = agentsOnHost.find((a) => a.sessionType === sessionType)?.label || sessionType || "";
  const labelFor = (fallback: string, branch: string): string =>
    branch.trim() !== "" ? `${fallback} · ${branch.trim()}` : fallback;

  const agentChoiceValues = {
    sessionType: sessionType ?? "",
    model,
    effort,
    providerAccountId,
    providerBuiltIn,
    initialPrompt: prompt,
  };

  const submit = async (): Promise<void> => {
    if (!canStart) return;
    setStageError(null);
    let staged: SessionAttachmentInit[] = [];
    if (kind !== "shell") {
      try {
        staged = await sessionAttachments.stageAttachments();
      } catch (err) {
        setStageError(rpcFailureText(err));
        return;
      }
    }
    let started: boolean;
    if (kind === "coding") {
      started = await start(
        buildCodingRequest({
          sessionToken,
          projectId,
          daemonInstanceId: resolvedDaemon,
          target,
          ...agentChoiceValues,
          attachments: staged,
          branchName: codingBranch,
        }),
        undefined,
        labelFor(agentLabel, codingBranch),
      );
    } else if (kind === "orchestrator") {
      started = await start(
        buildOrchestratorComposerRequest({
          sessionToken,
          projectId,
          daemonInstanceId: resolvedDaemon,
          ...agentChoiceValues,
          attachments: staged,
        }),
        undefined,
        agentLabel,
      );
    } else if (kind === "main-checkout") {
      if (projectOnHost === undefined) return;
      started = await start(
        buildMainCheckoutRequest({
          sessionToken,
          projectId,
          daemonInstanceId: resolvedDaemon,
          ...agentChoiceValues,
          attachments: staged,
          primaryCheckout: projectOnHost.mainRepoPath,
        }),
        undefined,
        agentLabel,
      );
    } else {
      started = await start(
        buildShellRequest({
          sessionToken,
          projectId,
          daemonInstanceId: resolvedDaemon,
          target,
          directory,
        }),
        (sessionId) => shellTerminalRequest(sessionToken, sessionId, terminal, onDerivedHost),
        labelFor("Shell", directory.kind === "new-worktree" ? directory.branchName : ""),
      );
    }
    if (started) rememberLastUsedKind(storage, kind);
  };

  const handleMoreOptions = () => {
    if (sessionType === null) return;
    onMoreOptions(
      moreOptionsValues({
        sessionToken,
        projectId,
        daemonInstanceId: resolvedDaemon,
        target,
        ...agentChoiceValues,
        attachments: [],
        branchName: codingBranch,
      }),
    );
  };

  const providerField =
    accountsClient && providerHarness !== null ? (
      <CreateSessionProviderField
        harnessRoutable={providerRoutes.harnessRoutable}
        choices={providerRoutes.choices}
        value={providerChoice ?? BUILT_IN_PROVIDER}
        onChange={setProviderChoice}
        error={providerRoutes.error}
      />
    ) : null;

  return (
    <div
      data-testid="new-session-modal"
      role="dialog"
      aria-modal="true"
      aria-label="New session"
      tabIndex={-1}
      onKeyDown={(e) => {
        if (e.key === "Escape") onClose();
      }}
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
    >
      <div className="flex max-h-[90vh] w-full max-w-2xl flex-col overflow-hidden rounded-xl border border-border bg-card text-card-foreground shadow-lg">
        <ModalHeader onClose={onClose} />
        <div className="flex min-h-0 flex-1 flex-col gap-4 overflow-auto p-4">
          <NewSessionModalKindPicker kind={kind} onChoose={setKind} refusals={kindRefusals} />
          {agentFailures.map((failure) => (
            <p key={failure.daemonInstanceId} className="text-sm text-destructive">
              Could not list the agents {failure.daemonInstanceId} serves: {failure.message}
            </p>
          ))}
          {kind !== "shell" && (
            <>
              <textarea
                data-testid="new-session-modal-input"
                className={inputClass}
                rows={4}
                value={prompt}
                onChange={(e) => setPrompt(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !e.shiftKey) {
                    e.preventDefault();
                    void submit();
                  }
                }}
                placeholder="What should the session do?"
              />
            </>
          )}
          {shownError !== null && (
            <p data-testid="new-session-modal-error" className="text-sm text-destructive">
              {shownError}
            </p>
          )}
          <CreateSessionHostField
            daemons={kind === "orchestrator" || kind === "main-checkout" ? daemons.filter((d) => !d.parent) : daemons}
            daemonInstanceId={hostId}
            setDaemonInstanceId={setHostId}
          />
          {kind === "shell" ? (
            <NewSessionModalShellFields
              directory={directory}
              onChooseDirectory={setDirectoryKind}
              branchName={shellBranch}
              onChooseBranchName={setShellBranch}
              worktrees={worktrees}
              existingWorktreeAvailable={!onDerivedHost}
              onChooseWorktree={(path) => setWorktreePath(path)}
              terminal={terminal}
              onChooseTerminal={setTerminalKind}
              tmuxName={tmuxName}
              onChooseTmuxName={setTmuxName}
            />
          ) : (
            <>
              <NewSessionModalCodingFields
                agents={agentsOnHost}
                sessionType={sessionType}
                onChooseAgent={chooseAgent}
                readOnlyOnly={kind === "orchestrator"}
                agentModels={agentModels}
                model={model}
                setModel={setModel}
                effortField={effortField}
                providerField={providerField}
                composer={offersComposer ? { checked: composer, onToggle: setComposer } : undefined}
                branch={kind === "coding" ? { value: codingBranch, onChange: setCodingBranch } : undefined}
                onMoreOptions={kind === "coding" && sessionType !== null ? handleMoreOptions : undefined}
              />
              <CreateSessionAttachmentsSection
                sessionAttachments={sessionAttachments}
                client={client}
                sessionFilesClient={sessionFilesClient}
                worktreeClient={worktreeClient}
                sessionToken={sessionToken}
                submitting={starting}
                projects={projects}
                projectId={projectId}
              />
            </>
          )}
          {/* A start that must clone can block on the host's ssh key passphrase: the same
              prompt slot the create-session form mounts, for the host the start runs on. */}
          <StartPassphrasePrompt instanceId={resolvedDaemon} active={starting} sessionToken={sessionToken} />

          <div className="flex justify-end">
            <Button
              type="button"
              data-testid="new-session-modal-start"
              disabled={!canStart}
              onClick={() => void submit()}
            >
              {starting ? "Starting…" : "Start"}
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}
