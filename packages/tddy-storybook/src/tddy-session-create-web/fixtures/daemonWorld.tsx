/**
 * The daemon world the create-session stories render in: one in-memory backend answering for a
 * workstation daemon, a second daemon, and the hosts derived from the first — an SSH alias and a
 * Coder workspace (`HostDescriptor.parent` / `.target`).
 *
 * The agent rows mirror what `tddy-daemon-rpc`'s catalog serves today from
 * `packages/tddy-coding-agent-specs/specs/<id>.yaml` — Claude Code, Codex and Cursor, with each
 * spec's session type, capabilities, permission modes, placements, effort levels and **curated
 * model list exactly as the spec declares it**. Keep them in step with the specs: a story whose
 * fixture drifts from the spec reviews a form no daemon would render.
 *
 * Every builder is a fresh backend: a story that needs a different answer (a failure, a pending
 * call, a narrower agent set) starts from {@link aDaemonWorld} with options rather than mutating a
 * shared one.
 */

import type { ReactElement } from "react";
import { create } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { aClientsPortDouble, withClients } from "tddy-client-web/testkit";
import type { DaemonHost } from "tddy-client-web";
import {
  AccountsService,
  ListAccountsResponseSchema,
  ListProviderAccountModelsResponseSchema,
  ListProviderRoutesResponseSchema,
} from "tddy-client-web/gen/accounts_pb";
import {
  AgentInfoSchema,
  CatalogService,
  ListAgentModelsResponseSchema,
  ListAgentsResponseSchema,
  ListSubagentsResponseSchema,
  ListToolsResponseSchema,
  type AgentInfo,
} from "tddy-client-web/gen/catalog_pb";
import { HostService, ListSshConfigHostsResponseSchema } from "tddy-client-web/gen/host_pb";
import {
  ListProjectBranchesResponseSchema,
  ListProjectsResponseSchema,
  ProjectEntrySchema,
  ProjectService,
  type ProjectEntry,
} from "tddy-client-web/gen/project_pb";
import {
  ListSessionsResponseSchema,
  SessionService,
  SessionTargetSchema,
  StartSessionEventSchema,
  StartSessionResponseSchema,
} from "tddy-client-web/gen/session_pb";
import {
  ListWorktreesForProjectResponseSchema,
  WorktreeRowSchema,
  WorktreeService,
} from "tddy-client-web/gen/worktree_pb";

// ---------------------------------------------------------------------------
// Hosts
// ---------------------------------------------------------------------------

export const WORKSTATION = "workstation-1";
export const SERVER = "build-server";
export const SSH_ALIAS_HOST = "workstation-1/ssh:devbox";
export const CODER_HOST = "workstation-1/coder:dev-ws";

/** Two daemons in the common room, and two hosts derived from the workstation. */
export const WORLD_HOSTS: DaemonHost[] = [
  { instanceId: WORKSTATION, label: "workstation-1" },
  { instanceId: SERVER, label: "build-server" },
  {
    instanceId: SSH_ALIAS_HOST,
    label: "devbox (ssh)",
    parent: WORKSTATION,
    target: create(SessionTargetSchema, { kind: { case: "ssh", value: { configHost: "devbox" } } }),
    usable: true,
  },
  {
    instanceId: CODER_HOST,
    label: "dev-ws (Coder)",
    parent: WORKSTATION,
    target: create(SessionTargetSchema, {
      kind: { case: "coder", value: { accountId: "coder-acct", owner: "me", workspace: "dev-ws", agent: "main" } },
    }),
    usable: true,
  },
];

// ---------------------------------------------------------------------------
// Projects
// ---------------------------------------------------------------------------

export const PROJECT_TDDY = "p-tddy";
export const PROJECT_QAPE = "p-qape";

/** A `Partial` of the row fields a story may override — without the message's own `$` fields. */
type ProjectRowOverride = Partial<Omit<ProjectEntry, "$typeName" | "$unknown">>;

function projectRows(extra: ProjectRowOverride = {}): ProjectEntry[] {
  return [
    create(ProjectEntrySchema, { projectId: PROJECT_TDDY, name: "tddy-coder", mainRepoPath: "/home/dev/tddy-coder", daemonInstanceId: WORKSTATION, ...extra }),
    create(ProjectEntrySchema, { projectId: PROJECT_QAPE, name: "qape-hq", mainRepoPath: "/home/dev/qape-hq", daemonInstanceId: WORKSTATION }),
    create(ProjectEntrySchema, { projectId: PROJECT_TDDY, name: "tddy-coder", mainRepoPath: "/srv/tddy-coder", daemonInstanceId: SERVER }),
  ];
}

// ---------------------------------------------------------------------------
// Agents — mirrors of the specs' served rows
// ---------------------------------------------------------------------------

type AgentWire = Omit<Partial<AgentInfo>, "$typeName" | "$unknown">;

/** `specs/claude.yaml` as `ListAgents` serves it. */
const CLAUDE_CODE: AgentWire = {
  id: "claude",
  label: "Claude Code",
  sessionType: "claude-cli",
  routeProviders: ["anthropic"],
  capabilities: [
    "hooks",
    "managed_workflow",
    "ask_user_question",
    "split_host",
    "project_home_main",
    "requires_model",
    "branch_name_required",
    "operator_notify",
  ],
  runParams: ["binary", "dangerously_skip_permissions", "model", "permission_mode", "prompt", "resume", "session_id", "slots"],
  permissionModes: ["auto", "default", "acceptEdits", "plan", "bypassPermissions"],
  defaultModel: "opus",
  placements: ["host", "jail"],
  effortLevels: ["low", "medium", "high", "xhigh", "max"],
};

/** `specs/codex.yaml` as `ListAgents` serves it. */
const CODEX: AgentWire = {
  id: "codex",
  label: "Codex",
  sessionType: "codex-cli",
  routeProviders: ["openai_responses"],
  capabilities: [],
  runParams: ["binary"],
  permissionModes: [],
  defaultModel: "gpt-5.3-codex",
  placements: ["host"],
};

/** `specs/cursor.yaml` as `ListAgents` serves it. */
const CURSOR: AgentWire = {
  id: "cursor",
  label: "Cursor",
  sessionType: "cursor-cli",
  routeProviders: [],
  capabilities: ["hooks", "managed_workflow", "requires_model", "keep_worktree_on_delete", "operator_notify"],
  runParams: ["binary", "chat_id", "model", "node_entry", "node_launcher", "prompt", "slots"],
  permissionModes: [],
  defaultModel: "composer-2.5",
  placements: ["host", "jail"],
};

export const AGENTS = { claude: CLAUDE_CODE, codex: CODEX, cursor: CURSOR } as const;
export type AgentId = keyof typeof AGENTS;

/**
 * Each spec's curated `models` list, verbatim. Cursor's still lists a GPT and a Claude model and
 * defaults to Composer — what the daemon serves today, which the harness ↔ model pairing rule
 * (AGENTS.md § Agents and models) forbids. Mirrored, not corrected, so the stories show the gap.
 */
const CURATED_MODELS: Record<AgentId, { models: { id: string; label: string }[]; defaultModel: string }> = {
  claude: {
    defaultModel: "opus",
    models: [
      { id: "opus", label: "Claude Opus (latest)" },
      { id: "fable", label: "Claude Fable (latest)" },
      { id: "sonnet", label: "Claude Sonnet (latest)" },
      { id: "haiku", label: "Claude Haiku (latest)" },
      { id: "claude-opus-5", label: "Claude Opus 5 (pinned)" },
      { id: "claude-fable-5-2", label: "Claude Fable 5.2 (pinned)" },
      { id: "claude-sonnet-5", label: "Claude Sonnet 5 (pinned)" },
      { id: "claude-haiku-4-5-20251001", label: "Claude Haiku 4.5 (pinned)" },
    ],
  },
  codex: { defaultModel: "gpt-5.3-codex", models: [{ id: "gpt-5.3-codex", label: "gpt-5.3-codex" }] },
  cursor: {
    defaultModel: "composer-2.5",
    models: [
      { id: "composer-2.5", label: "Composer 2.5" },
      { id: "gpt-5.3-codex", label: "GPT-5.3 Codex" },
      { id: "claude-4.6-sonnet-medium-thinking", label: "Claude 4.6 Sonnet (thinking)" },
    ],
  },
};

const TOOL_SESSION_TYPE = { sessionType: "tool", label: "Tool", launch: "tddy_coder" };

// ---------------------------------------------------------------------------
// The world
// ---------------------------------------------------------------------------

export interface DaemonWorldOptions {
  /** The coding agents the daemons serve, in order. Default: Claude Code, Codex, Cursor. */
  agents?: readonly AgentId[];
  /** `ListAgents` never answers — the form's loading state. */
  agentsPending?: boolean;
  /** `ListAgents` fails with this message — the form's error state. */
  agentsFailure?: string;
  /** `StartSession` (and the streamed start) is refused with this reason. */
  startRefusal?: string;
  /** Fields added to {@link PROJECT_TDDY}'s row on {@link WORKSTATION} (saved orchestrator defaults). */
  projectRow?: ProjectRowOverride;
}

/** The backend every host of {@link WORLD_HOSTS} answers from. */
export function aDaemonWorld(options: DaemonWorldOptions = {}): InMemoryRpcBackend {
  const agentIds = options.agents ?? (["claude", "codex", "cursor"] as const);
  const agents = agentIds.map((id) => create(AgentInfoSchema, AGENTS[id]));
  const sessionTypes = [
    TOOL_SESSION_TYPE,
    ...agentIds.map((id) => ({ sessionType: AGENTS[id].sessionType ?? "", label: AGENTS[id].label ?? id, launch: "agent_cli" })),
  ];

  const backend = anInMemoryRpcBackend()
    .onUnary(SessionService.method.listSessions, () => create(ListSessionsResponseSchema, { sessions: [] }))
    .onUnary(ProjectService.method.listProjects, () =>
      create(ListProjectsResponseSchema, { projects: projectRows(options.projectRow) }),
    )
    .onUnary(ProjectService.method.listProjectBranches, () =>
      create(ListProjectBranchesResponseSchema, {
        branches: ["origin/master", "origin/feat/unified-new-session-launcher", "origin/fix/terminal-resize"],
        defaultRemote: "origin",
      }),
    )
    .onUnary(CatalogService.method.listTools, () =>
      create(ListToolsResponseSchema, { tools: [{ path: "/usr/bin/tddy-coder", label: "tddy-coder" }] }),
    )
    .onUnary(CatalogService.method.listSubagents, () => create(ListSubagentsResponseSchema, { subagents: [] }))
    .onUnary(CatalogService.method.listAgentModels, (req) => {
      const curated = CURATED_MODELS[req.agent as AgentId] ?? CURATED_MODELS.claude;
      return create(ListAgentModelsResponseSchema, curated);
    })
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
    .onUnary(AccountsService.method.listAccounts, () => create(ListAccountsResponseSchema, {}))
    .onUnary(HostService.method.listSshConfigHosts, () =>
      create(ListSshConfigHostsResponseSchema, { hosts: [{ alias: "devbox" }, { alias: "gpu-box" }] }),
    )
    .onUnary(WorktreeService.method.listWorktreesForProject, () =>
      create(ListWorktreesForProjectResponseSchema, {
        worktrees: [
          create(WorktreeRowSchema, {
            path: "/home/dev/worktrees/tddy-coder/fix-flaky-test",
            branchLabel: "fix/flaky-test",
          }),
          create(WorktreeRowSchema, {
            path: "/home/dev/worktrees/tddy-coder/spike-roster",
            branchLabel: "spike/roster",
          }),
        ],
      }),
    );

  if (options.agentsPending) {
    backend.onUnary(CatalogService.method.listAgents, () => new Promise(() => {}));
  } else if (options.agentsFailure !== undefined) {
    backend.onUnary(CatalogService.method.listAgents, () => {
      throw new Error(options.agentsFailure);
    });
  } else {
    backend.onUnary(CatalogService.method.listAgents, () => create(ListAgentsResponseSchema, { agents, sessionTypes }));
  }

  if (options.startRefusal !== undefined) {
    const refusal = options.startRefusal;
    backend.implement(SessionService, {
      streamStartSession: async function* () {
        throw new Error(refusal);
      },
    });
  } else {
    backend.implement(SessionService, {
      streamStartSession: async function* (request) {
        yield create(StartSessionEventSchema, {
          event: { case: "started", value: { taskId: "start-task-story", daemonInstanceId: request.daemonInstanceId } },
        });
        yield create(StartSessionEventSchema, {
          event: { case: "result", value: create(StartSessionResponseSchema, { sessionId: "story-session-1" }) },
        });
      },
    });
  }
  return backend;
}

/**
 * Mounts `element` against `backend`, every host of {@link WORLD_HOSTS} answering from it, with
 * `selectedInstanceId` as the drawer's selected host.
 */
export function inDaemonWorld(
  element: ReactElement,
  backend: InMemoryRpcBackend,
  selectedInstanceId: string = WORKSTATION,
): ReactElement {
  return withClients(element, backend, {
    clients: aClientsPortDouble(backend, { daemons: WORLD_HOSTS, selectedInstanceId }),
  });
}
