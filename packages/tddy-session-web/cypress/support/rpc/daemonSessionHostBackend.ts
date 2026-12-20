/**
 * In-memory `session.SessionService` (+ `auth.AuthService`) backend for ConnectionScreen /
 * SessionsDrawerScreen acceptance tests.
 *
 * `SessionService` is daemon-level RPC (`useDaemonClient`, see `../../../src/rpc/selectedDaemon`),
 * routed over the shared common-room LiveKit connection — `mountWithRecordingLiveKitRpc` routes
 * both the HTTP and LiveKit transports to the *same* in-memory backend, so `AuthService`
 * (HTTP, unaffected by daemon selection), `TokenService` (HTTP, per-session/presence LiveKit token
 * issuance — the PRD's bootstrap exception), and `SessionService` (LiveKit, daemon-routed) can
 * all be implemented on one backend object here.
 *
 * Fluent-tests preference: an in-memory fake (this file) over wire-level `cy.intercept` — the
 * previous `connectionRpcs.ts` intercept helpers cannot observe LiveKit-transport RPC at all.
 * Field defaults mirror the (still-used-elsewhere) `cy.intercept`-based factories in `./responses.ts`.
 *
 * The host, worktree, terminal and session-file RPCs are no longer this service's: they are
 * `host.HostService`, `worktree.WorktreeService`, `terminal_session.TerminalSessionService` and
 * `session_files.SessionFilesService`, and their fakes live in `./hostServiceBackend`,
 * `./worktreeServiceBackend`, `./terminalSessionServiceBackend` and `./sessionFilesServiceBackend`.
 * This builder composes all five onto one backend so a screen that spans them keeps one scenario
 * object and one set of recorders.
 */

import { create } from "@bufbuild/protobuf";
import { ConnectError, Code } from "@connectrpc/connect";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { servedAgentWire, withDeclaredSessionTypes } from "../servedAgents";
import { AuthService } from "tddy-client-web/gen/auth_pb";
import { GenerateTokenResponseSchema, RefreshTokenResponseSchema, TokenService } from "tddy-client-web/gen/token_pb";
import {
  ProjectService,
  ProjectEntrySchema,
  type ProjectEntry,
} from "tddy-client-web/gen/project_pb";
import {
  SessionService,
  ConnectSessionResponseSchema,
  ResumeSessionResponseSchema,
  ResumeSessionEventSchema,
  type EnsureProjectHomeSessionEvent,
  type ResumeSessionEvent,
  SessionEntrySchema,
  StartSessionResponseSchema,
  type ConnectSessionResponse,
  type ResumeSessionResponse,
  type SessionEntry,
  type StartSessionResponse,
  type StartSessionEvent,
  type StartSessionRequest,
} from "tddy-client-web/gen/session_pb";
import {
  AgentInfoSchema,
  CatalogService,
  ToolInfoSchema,
  type AgentInfo,
} from "tddy-client-web/gen/catalog_pb";
import {
  ExecToolService,
  ExecuteToolResponseSchema,
  ToolDefSchema,
} from "tddy-client-web/gen/exec_tools_pb";
import { ActivityService } from "tddy-client-web/gen/activity_pb";
import { HostService } from "tddy-client-web/gen/host_pb";
import { SessionAgentService } from "tddy-client-web/gen/session_agents_pb";
import { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import { TerminalSessionService } from "tddy-client-web/gen/terminal_session_pb";
import { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import {
  aHostServiceFake,
  DAEMON_LOCAL,
  DAEMON_PEER,
  type DaemonEntry,
  type HostServiceControls,
  type HostServiceScenario,
} from "./hostServiceBackend";
import type { HostPromptFeed } from "./hostPromptFeed";
import {
  aSessionFilesServiceFake,
  type SessionFilesServiceControls,
  type SessionFilesServiceScenario,
} from "./sessionFilesServiceBackend";
import {
  aTerminalSessionServiceFake,
  type TerminalSessionServiceControls,
  type TerminalSessionServiceScenario,
} from "./terminalSessionServiceBackend";
import {
  aWorktreeServiceFake,
  type WorktreeServiceControls,
  type WorktreeServiceScenario,
} from "./worktreeServiceBackend";
import {
  aGitHubUser,
  DEFAULT_AGENTS,
  DEFAULT_CLAUDE_CLI_MODEL,
  DEFAULT_CLAUDE_CLI_MODELS,
} from "./responses";
import { acpReplayHandlers, type AcpReplayScenario } from "./acpReplay";
import { aSessionAgentRosterFake, type RosterScenario } from "./sessionAgentRosterBackend";
import {
  anAgentConversationFake,
  type AgentConversationControls,
  type AgentConversationScenario,
} from "./agentConversationBackend";
import { type SessionNotificationFeed } from "./sessionNotificationFeed";
import {
  aCloseSessionFake,
  type CloseSessionControls,
  type CloseSessionScenario,
} from "./closeSessionBackend";

// The daemon-roster fixtures and the worktree row input moved with the RPCs that serve them;
// re-exported here so the specs that already read them off this module keep their import.
export { DAEMON_LOCAL, DAEMON_PEER, type DaemonEntry } from "./hostServiceBackend";
export { type WorktreeStatsRowInput } from "./worktreeServiceBackend";

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

/** The projectId used in collision tests — same project ID across two daemons. */
export const COLLISION_PROJECT_ID = "cccccccc-dddd-4eee-8fff-999999999999";

function aSessionEntry(overrides: Partial<SessionEntry>): SessionEntry {
  return create(SessionEntrySchema, {
    sessionId: "session-default-1",
    createdAt: "2026-03-21T10:00:00Z",
    status: "active",
    repoPath: "/home/dev/project",
    pid: 12345,
    isActive: true,
    projectId: "proj-1",
    daemonInstanceId: "",
    pendingElicitation: false,
    ...overrides,
  });
}

function aProjectEntry(overrides: Partial<ProjectEntry>): ProjectEntry {
  return create(ProjectEntrySchema, {
    projectId: "proj-1",
    name: "Test Project",
    gitUrl: "https://github.com/test/project.git",
    mainRepoPath: "/home/dev/project",
    daemonInstanceId: "",
    ...overrides,
  });
}

function anAgentInfo(overrides: Partial<AgentInfo>): AgentInfo {
  return create(AgentInfoSchema, {
    id: "claude",
    label: "Claude (opus)",
    // The spec-derived fields a daemon serves for this id; an explicit field on the
    // fixture overrides them.
    ...servedAgentWire(overrides.id ?? "claude"),
    ...overrides,
  });
}

// ---------------------------------------------------------------------------
// Scenario options
// ---------------------------------------------------------------------------

export interface SessionServiceScenario
  extends CloseSessionScenario,
    HostServiceScenario,
    SessionFilesServiceScenario,
    TerminalSessionServiceScenario,
    WorktreeServiceScenario {
  /** Static ListSessions response. Ignored when `listSessionsFactory` is given. */
  sessions?: Partial<SessionEntry>[];
  /** Dynamic ListSessions response, re-evaluated on every call (poll-driven tests). */
  listSessionsFactory?: () => Partial<SessionEntry>[];
  /** ListAgents response. Defaults to `DEFAULT_AGENTS` (the dev.daemon.yaml set). */
  agents?: Array<{ id: string; label: string }>;
  /** ListTools response. Defaults to one `tddy-coder` tool row. */
  tools?: Array<{ path: string; label: string }>;
  /** ListProjects response override (takes precedence over `daemons`-derived defaults). */
  projectsOverride?: Partial<ProjectEntry>[];
  /** ListProjectBranches response. Defaults to empty. */
  projectBranches?: string[];
  /** ConnectSession response. A function derives it per-request (e.g. per sessionId); a plain object is static. */
  connectSession?:
    | Partial<ConnectSessionResponse>
    | ((sessionId: string) => Partial<ConnectSessionResponse>);
  /** The first n `ConnectSession` calls fail with `Code.Unavailable` instead of replying; later ones
   *  reply as `connectSession` says. Models an attach that fails transiently. Default: none fail. */
  failedConnectSessions?: number;
  /**
   * ResumeSession response. A function derives it per-request; a plain object is static. A function
   * may answer later — a promise that settles only when the spec says so is a resume still in flight.
   */
  resumeSession?:
    | Partial<ResumeSessionResponse>
    | ((sessionId: string) => Partial<ResumeSessionResponse> | Promise<Partial<ResumeSessionResponse>>);
  /**
   * StreamResumeSession (`#live-truth` 2/5): the events it streams for a session, in order. A thrown
   * error ends the stream with it. Absent: the stream answers with `resumeSession`'s response as its
   * one result, so a spec that only cares about the outcome needs nothing more. The third argument
   * is the call's handler context, whose `signal` a held stream waits on to be let go — the
   * in-memory transport cancels a stream only when its handler observes the abort.
   */
  streamResumeSession?: (
    sessionId: string,
    mode: number,
    context: { signal: AbortSignal },
  ) => AsyncIterable<ResumeSessionEvent>;
  /**
   * StreamEnsureProjectHomeSession (`#live-truth` 2/5): the events it streams for a project's main.
   * Absent: the method is unimplemented, as a spec that does not reach main expects.
   */
  streamEnsureProjectHomeSession?: (projectId: string) => AsyncIterable<EnsureProjectHomeSessionEvent>;
  /** StartSession response. A function derives it per-request; a plain object is static. */
  startSession?:
    | Partial<StartSessionResponse>
    | ((req: { name: string; gitUrl: string }) => Partial<StartSessionResponse>);
  /**
   * StreamStartSession (`#start-tab` 7/8): the events one streamed start plays, per request. Absent:
   * the testkit answers the stream from `startSession`. Set it here, not with a second
   * `.implement(SessionService, …)`: a second registration of the service replaces every
   * SessionService method this backend serves, and still loses `streamStartSession` to the
   * unary-backed stream, which the testkit derives from this registration's `startSession`.
   */
  streamStartSession?: (request: StartSessionRequest) => AsyncIterable<StartSessionEvent>;
  /** When set, SignalSession always fails with this Connect error instead of succeeding. */
  signalSessionError?: { code: Code; message: string };
  /** The session's recorded ACP transcript, served by `StreamAcpReplay` in both modes (and by
   *  `GetAcpToolCallDetail` for the tool bodies). Backs the Agent Activity overlay and the inactive
   *  session's Activities view. Default: unimplemented — omit it unless the spec reads a transcript. */
  acpReplay?: AcpReplayScenario;
  /** The session's agent roster, served by `StreamSessionAgents` (+ attach/detach and the picker's
   *  `ListSubagents`) — what the inspector's Agents tab shows. Default: unimplemented, so a screen
   *  that never opens that tab is unaffected. */
  sessionAgents?: RosterScenario;
  /** Conversations with the session's attached agents, served by `OpenAgentConversation` /
   *  `PromptAgentConversation` / `CancelAgentConversation` — what an agent conversation tab talks
   *  to. Default: unimplemented, so a screen that opens no such tab is unaffected. */
  agentConversations?: AgentConversationScenario;
  /** The daemon-level session-notification feed, served by `StreamSessionNotifications` — one
   *  stream carrying every session's activity and attention events (see `./sessionNotificationFeed`).
   *  Default: unimplemented, so a screen that never subscribes is unaffected. */
  sessionNotifications?: SessionNotificationFeed;
  /** The operator's host prompt feed and its answer call, served by `StreamHostPrompts` /
   *  `AnswerHostPrompt` (see `./hostPromptFeed`). Default: unimplemented, so a screen that never
   *  listens for a host's question is unaffected. */
  hostPrompts?: HostPromptFeed;
}

export interface SessionServiceBackend
  extends InMemoryRpcBackend,
    AgentConversationControls,
    CloseSessionControls,
    HostServiceControls,
    SessionFilesServiceControls,
    TerminalSessionServiceControls,
    WorktreeServiceControls {
  /** Qualified `agent_id`s passed to `AttachSessionAgent`, in call order. Empty unless the scenario
   *  declared a `sessionAgents` roster. */
  readonly attachedAgentIds: () => string[];
  /** What each `AttachSessionAgent` addressed — the routing half of the write. */
  readonly attachesAddressed: () => { sessionId: string; daemonInstanceId: string }[];
  /** Every `sessionId` passed to `DeleteSession`, in call order. */
  readonly deletedSessionIds: string[];
  /** Every `StreamResumeSession` call, in order: its session and its `ResumeMode`. */
  readonly streamedResumes: { sessionId: string; mode: number }[];
  /** Every `StreamEnsureProjectHomeSession` call, in order: its project and whether the request
   *  carried a start spec. */
  readonly streamedEnsures: { projectId: string; withStart: boolean }[];
  /** Every `{ sessionId, signal }` passed to `SignalSession`, in call order. */
  readonly signalCalls: { sessionId: string; signal: number }[];
  /** Every `sessionId` passed to `ExecuteTool`, in call order. */
  readonly executedToolSessionIds: string[];
  /** Every `sessionId` passed to `ConnectSession`, in call order — used by the fast-session-change
   *  regression test to assert re-selecting an already-attached session does NOT re-connect. */
  readonly connectedSessionIds: string[];
}

// ---------------------------------------------------------------------------
// Backend builder
// ---------------------------------------------------------------------------

/**
 * Build an in-memory backend implementing `AuthService.getAuthStatus` (always authenticated) and
 * the `SessionService` methods used by `ConnectionScreen`/`SessionsDrawerScreen`.
 */
export function aSessionServiceBackend(
  scenario: SessionServiceScenario = {},
): SessionServiceBackend {
  const deletedSessionIds: string[] = [];
  const streamedResumes: { sessionId: string; mode: number }[] = [];
  const streamedEnsures: { projectId: string; withStart: boolean }[] = [];
  const signalCalls: { sessionId: string; signal: number }[] = [];
  const executedToolSessionIds: string[] = [];
  const connectedSessionIds: string[] = [];

  const defaultDaemons: DaemonEntry[] = [{ instanceId: "local", label: "local (this daemon)", isLocal: true }];
  const daemons = scenario.daemons ?? defaultDaemons;

  const projectsOverride: Partial<ProjectEntry>[] =
    scenario.projectsOverride ??
    (scenario.daemons !== undefined
      ? [{ daemonInstanceId: (daemons.find((d) => d.isLocal) ?? daemons[0])?.instanceId ?? "" }]
      : [{}]);

  // Built once and kept, not inlined into the spread below: these fakes carry the call recorders a
  // spec asserts on, and building them twice would record into a copy nothing can read.
  const rosterFake = scenario.sessionAgents ? aSessionAgentRosterFake(scenario.sessionAgents) : null;
  // The host, worktree, terminal and session-file halves of the scenario, each served by its own
  // service. Built here for the same reason as the fakes above: they carry the recorders a spec
  // asserts on.
  const { handlers: hostHandlers, ...hostControls } = aHostServiceFake(scenario);
  const { handlers: worktreeHandlers, ...worktreeControls } = aWorktreeServiceFake(scenario);
  const { handlers: terminalHandlers, ...terminalControls } = aTerminalSessionServiceFake(scenario);
  const { handlers: sessionFilesHandlers, ...sessionFilesControls } =
    aSessionFilesServiceFake(scenario);
  const conversationFake = scenario.agentConversations
    ? anAgentConversationFake(scenario.agentConversations)
    : null;
  // Closing a session (`PreviewCloseSession` + `CloseSession`). Always answered — a session with no
  // scripted close has nothing at risk and closes at once — so a drawer spec that clicks a row's ×
  // without declaring a close still gets the daemon's ordinary answer.
  const { handlers: closeHandlers, ...closeControls } = aCloseSessionFake(scenario);

  const backend = anInMemoryRpcBackend()
    // One `.implement` for the whole service: a second registration would shadow the first.
    .implement(HostService, { ...hostHandlers, ...(scenario.hostPrompts ? scenario.hostPrompts.handlers : {}) })
    .implement(WorktreeService, worktreeHandlers)
    .implement(TerminalSessionService, terminalHandlers)
    .implement(SessionFilesService, sessionFilesHandlers)
    // `#unbundle` node 7's two coordinates. One `.implement` each, for the same reason the spreads
    // below give: Connect's router fills every omitted method of a registered service with an
    // `Unimplemented` handler, so a second registration of the same service shadows the first.
    .implement(SessionAgentService, {
      // The session's agent roster, and the conversations held with the agents on it.
      ...(rosterFake ? rosterFake.handlers : {}),
      ...(conversationFake ? conversationFake.handlers : {}),
    })
    .implement(ActivityService, {
      // The session's recorded ACP transcript. Spread (rather than re-implemented) so the two-phase
      // replay protocol has one definition shared with `aReplayBackend` — see `./acpReplay`.
      ...(scenario.acpReplay ? acpReplayHandlers(scenario.acpReplay) : {}),
      // The daemon's session-notification feed.
      ...(scenario.sessionNotifications ? scenario.sessionNotifications.handlers : {}),
    })
    .implement(AuthService, {
      getAuthStatus: async () => ({ authenticated: true, user: aGitHubUser() }),
    })
    .implement(TokenService, {
      generateToken: async () =>
        create(GenerateTokenResponseSchema, { token: "mock-jwt-presence", ttlSeconds: 600n }),
      refreshToken: async () =>
        create(RefreshTokenResponseSchema, { token: "mock-jwt-presence", ttlSeconds: 600n }),
    })
    .implement(CatalogService, {
      listTools: async () => ({
        tools: (scenario.tools ?? [{ path: "/usr/bin/tddy-coder", label: "tddy-coder" }]).map((t) =>
          create(ToolInfoSchema, t),
        ),
      }),
      listAgents: async () =>
        withDeclaredSessionTypes({
          agents: (scenario.agents ?? DEFAULT_AGENTS).map((a) => anAgentInfo(a)),
        }),
      listAgentModels: async () => ({
        models: DEFAULT_CLAUDE_CLI_MODELS,
        defaultModel: DEFAULT_CLAUDE_CLI_MODEL,
      }),
      ...(rosterFake ? rosterFake.catalogHandlers : {}),
    })
    .implement(ExecToolService, {
      listExecTools: async () => ({
        tools: [
          create(ToolDefSchema, {
            name: "Echo",
            description: "Echo a message",
            inputSchemaJson: JSON.stringify({
              type: "object",
              properties: { message: { type: "string" } },
              required: ["message"],
            }),
          }),
        ],
      }),
      listSessionToolCalls: async () => ({ toolCalls: [] }),
      executeTool: async (req) => {
        executedToolSessionIds.push(req.sessionId);
        return create(ExecuteToolResponseSchema, {
          resultJson: '{"ok":true}',
          isError: false,
          errorMessage: "",
        });
      },
    })
    .implement(ProjectService, {
      listProjects: async () => ({
        projects: projectsOverride.map((p) => aProjectEntry(p)),
      }),
      listProjectBranches: async () => ({
        branches: scenario.projectBranches ?? [],
        defaultRemote: "origin",
      }),
    })
    .implement(SessionService, {
      ...(scenario.streamStartSession === undefined
        ? {}
        : { streamStartSession: (request: StartSessionRequest) => scenario.streamStartSession!(request) }),
      listSessions: async () => ({
        sessions: (scenario.listSessionsFactory ? scenario.listSessionsFactory() : (scenario.sessions ?? [])).map(
          (s) => aSessionEntry(s),
        ),
      }),
      connectSession: async (req) => {
        connectedSessionIds.push(req.sessionId);
        if (connectedSessionIds.length <= (scenario.failedConnectSessions ?? 0)) {
          throw new ConnectError("daemon could not attach the session", Code.Unavailable);
        }
        const overrides =
          typeof scenario.connectSession === "function"
            ? scenario.connectSession(req.sessionId)
            : scenario.connectSession;
        return create(ConnectSessionResponseSchema, {
          livekitRoom: "session-room-ct",
          livekitUrl: "ws://127.0.0.1:7880",
          livekitServerIdentity: "server",
          ...overrides,
        });
      },
      resumeSession: async (req) => {
        const overrides =
          typeof scenario.resumeSession === "function"
            ? await scenario.resumeSession(req.sessionId)
            : scenario.resumeSession;
        return create(ResumeSessionResponseSchema, {
          sessionId: req.sessionId,
          livekitRoom: "resume-room-ct",
          livekitUrl: "ws://127.0.0.1:7880",
          livekitServerIdentity: "server",
          ...overrides,
        });
      },
      streamResumeSession: async function* (req, context): AsyncGenerator<ResumeSessionEvent> {
        streamedResumes.push({ sessionId: req.sessionId, mode: req.mode });
        if (scenario.streamResumeSession) {
          yield* scenario.streamResumeSession(req.sessionId, req.mode, context);
          return;
        }
        const overrides =
          typeof scenario.resumeSession === "function"
            ? await scenario.resumeSession(req.sessionId)
            : scenario.resumeSession;
        yield create(ResumeSessionEventSchema, {
          event: {
            case: "result",
            value: create(ResumeSessionResponseSchema, {
              sessionId: req.sessionId,
              livekitRoom: "resume-room-ct",
              livekitUrl: "ws://127.0.0.1:7880",
              livekitServerIdentity: "server",
              ...overrides,
            }),
          },
        });
      },
      streamEnsureProjectHomeSession: async function* (req): AsyncGenerator<EnsureProjectHomeSessionEvent> {
        streamedEnsures.push({ projectId: req.projectId, withStart: req.start !== undefined });
        if (!scenario.streamEnsureProjectHomeSession) {
          throw new ConnectError("StreamEnsureProjectHomeSession is not served here", Code.Unimplemented);
        }
        yield* scenario.streamEnsureProjectHomeSession(req.projectId);
      },
      startSession: async (req) => {
        const overrides =
          typeof scenario.startSession === "function"
            ? scenario.startSession({ name: req.name, gitUrl: req.gitUrl })
            : scenario.startSession;
        return create(StartSessionResponseSchema, {
          sessionId: "session-started-1",
          livekitRoom: "session-room-ct",
          livekitUrl: "ws://127.0.0.1:7880",
          livekitServerIdentity: "server",
          ...overrides,
        });
      },
      signalSession: async (req) => {
        if (scenario.signalSessionError) {
          throw new ConnectError(scenario.signalSessionError.message, scenario.signalSessionError.code);
        }
        signalCalls.push({ sessionId: req.sessionId, signal: req.signal });
        return {};
      },
      deleteSession: async (req) => {
        deletedSessionIds.push(req.sessionId);
        return {};
      },
      ...closeHandlers,
    });

  return Object.assign(backend, {
    deletedSessionIds,
    streamedResumes,
    streamedEnsures,
    signalCalls,
    executedToolSessionIds,
    connectedSessionIds,
    ...hostControls,
    ...worktreeControls,
    ...terminalControls,
    ...sessionFilesControls,
    ...closeControls,
    // A scenario that declared no roster / no conversations still answers these, with nothing —
    // a spec asserting "never attached" must not have to know whether a fake was built.
    attachedAgentIds: () => (rosterFake ? rosterFake.attachedAgentIds() : []),
    attachesAddressed: () => (rosterFake ? rosterFake.attachesAddressed() : []),
    openedConversations: () => (conversationFake ? conversationFake.openedConversations() : []),
    promptsSent: () => (conversationFake ? conversationFake.promptsSent() : []),
    cancelledConversationIds: () =>
      conversationFake ? conversationFake.cancelledConversationIds() : [],
    releaseAnswer: () => conversationFake?.releaseAnswer(),
    // Throws rather than no-opping when the scenario declared no `agentConversations`: the getters
    // above can honestly answer "nothing happened", but a *setter* that silently discards its setup
    // would leave a spec asserting on a failure that was never armed, and passing.
    failNextPrompt: (message: string) => {
      if (conversationFake === null) {
        throw new Error(
          "failNextPrompt: this backend declared no `agentConversations` scenario, so there is no conversation to fail.",
        );
      }
      conversationFake.failNextPrompt(message);
    },
  });
}

/**
 * `SessionServiceScenario` for the "same projectId hosted on two daemons" collision scenario
 * (mirrors the retired `interceptConnectionRpcsProjectIdCollision`).
 */
export function daemonSessionHostProjectIdCollisionScenario(
  sessions: Partial<SessionEntry>[] = [],
): SessionServiceScenario {
  return {
    sessions,
    daemons: [DAEMON_LOCAL, DAEMON_PEER],
    projectsOverride: [
      {
        projectId: COLLISION_PROJECT_ID,
        name: "dup-workstation",
        gitUrl: "https://github.com/test/dup.git",
        mainRepoPath: "/home/ws/dup",
        daemonInstanceId: DAEMON_LOCAL.instanceId,
      },
      {
        projectId: COLLISION_PROJECT_ID,
        name: "dup-server",
        gitUrl: "https://github.com/test/dup.git",
        mainRepoPath: "/srv/dup",
        daemonInstanceId: DAEMON_PEER.instanceId,
      },
    ],
  };
}
