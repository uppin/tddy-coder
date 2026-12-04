/**
 * The world NewSessionModal (n34) is mounted in: a workstation daemon, a second daemon, and an ssh
 * alias derived from the workstation, all answering from one in-memory backend.
 *
 * The agents: Claude Code (declares `project_home_main` and effort levels), Codex, Cursor and Muse.
 * Each agent's `ListAgentModels` answer deliberately mixes model families: the roster, not the
 * served list, decides what the modal offers. Every `StartSession` and `StartTerminalSession` the
 * modal sends is recorded.
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { Code } from "@connectrpc/connect";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { aClientsPortDouble } from "tddy-client-web/testkit";
import type { DaemonHost } from "tddy-client-web";
import {
  AccountsService,
  ListProviderAccountModelsResponseSchema,
  ListProviderRoutesResponseSchema,
} from "tddy-client-web/gen/accounts_pb";
import {
  AgentInfoSchema,
  type AgentInfo,
  CatalogService,
  ListAgentModelsResponseSchema,
  ListAgentsResponseSchema,
  ListSubagentsResponseSchema,
  ListToolsResponseSchema,
} from "tddy-client-web/gen/catalog_pb";
import { ListProjectsResponseSchema, ProjectService, type ProjectEntry } from "tddy-client-web/gen/project_pb";
import {
  ListSessionsResponseSchema,
  SessionService,
  SessionTargetSchema,
  StartSessionResponseSchema,
} from "tddy-client-web/gen/session_pb";
import { StartTerminalSessionResponseSchema, TerminalSessionService } from "tddy-client-web/gen/terminal_session_pb";
import { ListWorktreesForProjectResponseSchema, WorktreeService } from "tddy-client-web/gen/worktree_pb";
import { NewSessionModal } from "../../../src/NewSessionModal";
import type { KindStorage } from "../../../src/lastUsedKind";
import { servedAgentWire, withDeclaredSessionTypes } from "../servedAgents";

export const MODAL_PROJECT = "p-tddy";
export const WORKSTATION = "workstation-1";
export const SERVER = "build-server";
export const SSH_DEVBOX = "workstation-1/ssh:devbox";
export const PRIMARY_CHECKOUT = "/home/dev/tddy-coder";
export const EXISTING_WORKTREE = "/home/dev/tddy-coder/.worktrees/fix-flaky-test";
export const STARTED_SESSION = "started-1";

export const DEVBOX_TARGET = create(SessionTargetSchema, { kind: { case: "ssh", value: { configHost: "devbox" } } });

export const MODAL_HOSTS: DaemonHost[] = [
  { instanceId: WORKSTATION, label: "workstation-1" },
  { instanceId: SERVER, label: "build-server" },
  { instanceId: SSH_DEVBOX, label: "devbox (ssh)", parent: WORKSTATION, target: DEVBOX_TARGET, usable: true },
];

type AgentWire = Omit<Partial<AgentInfo>, "$typeName" | "$unknown">;

function anAgentRow(id: string, label: string, extra: AgentWire = {}) {
  return create(AgentInfoSchema, { id, label, ...(servedAgentWire(id) as AgentWire), ...extra });
}

/** What each agent's `ListAgentModels` answers: every list mixes families on purpose. */
const SERVED_MODELS: Record<string, { models: { id: string; label: string }[]; defaultModel: string }> = {
  claude: {
    defaultModel: "opus",
    models: [
      { id: "opus", label: "Claude Opus" },
      { id: "sonnet", label: "Claude Sonnet" },
      { id: "gpt-5.3-codex", label: "GPT-5.3 Codex" },
    ],
  },
  codex: {
    defaultModel: "gpt-5.3-codex",
    models: [
      { id: "gpt-5.3-codex", label: "GPT-5.3 Codex" },
      { id: "opus", label: "Claude Opus" },
    ],
  },
  cursor: {
    defaultModel: "composer-2.5",
    models: [
      { id: "composer-2.5", label: "Composer 2.5" },
      { id: "gpt-5.3-codex", label: "GPT-5.3 Codex" },
      { id: "claude-4.6-sonnet-medium-thinking", label: "Claude 4.6 Sonnet (thinking)" },
      { id: "glm-5.2", label: "GLM 5.2" },
    ],
  },
  muse: {
    defaultModel: "muse-spark-1.3",
    models: [
      { id: "muse-spark-1.3", label: "Muse Spark 1.3" },
      { id: "opus", label: "Claude Opus" },
    ],
  },
};

export interface ModalWorldOptions {
  /** `StartSession` is refused FAILED_PRECONDITION with this reason. */
  startRefusal?: string;
  /** `StartTerminalSession` is refused UNAVAILABLE with this reason. */
  tabRefusal?: string;
  /** Fields added to {@link MODAL_PROJECT}'s row on {@link WORKSTATION}: its saved orchestrator defaults. */
  projectRow?: Partial<Pick<ProjectEntry, "orchestratorDefaults">>;
}

export function aModalWorld(options: ModalWorldOptions = {}): InMemoryRpcBackend {
  const agents = [
    anAgentRow("claude", "Claude Code", { effortLevels: ["low", "medium", "high"] }),
    anAgentRow("codex", "Codex"),
    anAgentRow("cursor", "Cursor"),
    anAgentRow("muse", "Muse"),
  ];
  const backend = anInMemoryRpcBackend()
    .onUnary(SessionService.method.listSessions, () => create(ListSessionsResponseSchema, { sessions: [] }))
    .onUnary(CatalogService.method.listSubagents, () => create(ListSubagentsResponseSchema, { subagents: [] }))
    .onUnary(CatalogService.method.listTools, () => create(ListToolsResponseSchema, { tools: [] }))
    .onUnary(ProjectService.method.listProjects, () =>
      create(ListProjectsResponseSchema, {
        projects: [
          {
            projectId: MODAL_PROJECT,
            name: "tddy-coder",
            mainRepoPath: PRIMARY_CHECKOUT,
            daemonInstanceId: WORKSTATION,
            ...options.projectRow,
          },
          { projectId: MODAL_PROJECT, name: "tddy-coder", mainRepoPath: "/srv/tddy-coder", daemonInstanceId: SERVER },
        ],
      }),
    )
    .onUnary(CatalogService.method.listAgents, () =>
      create(ListAgentsResponseSchema, { agents, sessionTypes: withDeclaredSessionTypes({ agents }).sessionTypes }),
    )
    .onUnary(CatalogService.method.listAgentModels, (req) =>
      create(ListAgentModelsResponseSchema, SERVED_MODELS[req.agent] ?? { models: [], defaultModel: "" }),
    )
    .onUnary(AccountsService.method.listProviderRoutes, () =>
      create(ListProviderRoutesResponseSchema, {
        harnessRoutable: true,
        harnessReason: "",
        options: [{ accountId: "acct-bedrock", label: "Team Bedrock", preset: "bedrock", supported: true, reason: "" }],
      }),
    )
    .onUnary(AccountsService.method.listProviderAccountModels, () =>
      create(ListProviderAccountModelsResponseSchema, { modelIds: [] }),
    )
    .onUnary(WorktreeService.method.listWorktreesForProject, () =>
      create(ListWorktreesForProjectResponseSchema, {
        worktrees: [{ path: EXISTING_WORKTREE, branchLabel: "fix/flaky-test" }],
      }),
    );

  if (options.startRefusal !== undefined) {
    backend.failWith(SessionService.method.startSession, Code.FailedPrecondition, options.startRefusal);
  } else {
    backend.onUnary(SessionService.method.startSession, () =>
      create(StartSessionResponseSchema, { sessionId: STARTED_SESSION }),
    );
  }
  if (options.tabRefusal !== undefined) {
    backend.failWith(TerminalSessionService.method.startTerminalSession, Code.Unavailable, options.tabRefusal);
  } else {
    backend.onUnary(TerminalSessionService.method.startTerminalSession, () =>
      create(StartTerminalSessionResponseSchema, { terminalId: "t-1" }),
    );
  }
  return backend;
}

/** A storage holding what the modal remembered, standing in for this browser's `localStorage`. */
export function aKindStorage(entries: Record<string, string> = {}): KindStorage & { entries: Record<string, string> } {
  return {
    entries,
    getItem: (key) => entries[key] ?? null,
    setItem: (key, value) => {
      entries[key] = value;
    },
  };
}

export interface ModalCallbacks {
  onStarted?: (sessionId: string, notice?: string) => void;
  onClose?: () => void;
  onMoreOptions?: Parameters<typeof NewSessionModal>[0]["onMoreOptions"];
  kindStorage?: KindStorage;
}

/** Mounts the modal for {@link MODAL_PROJECT} on {@link WORKSTATION}, every callback a named stub. */
export function mountTheModal(backend: InMemoryRpcBackend, callbacks: ModalCallbacks = {}) {
  cy.mountWithClients(
    <NewSessionModal
      projectId={MODAL_PROJECT}
      daemonInstanceId={WORKSTATION}
      sessionToken="tok-modal"
      onStarted={callbacks.onStarted ?? cy.stub().as("onStarted")}
      onClose={callbacks.onClose ?? cy.stub().as("onClose")}
      onMoreOptions={callbacks.onMoreOptions ?? cy.stub().as("onMoreOptions")}
      kindStorage={callbacks.kindStorage ?? aKindStorage()}
    />,
    backend,
    { clients: aClientsPortDouble(backend, { daemons: MODAL_HOSTS }) },
  );
}
