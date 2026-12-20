/**
 * `SessionMainPane`'s contract with its caller: the services it is given, the session state it
 * renders and the callbacks it answers on. Lifted out of `SessionMainPane.tsx` unchanged.
 */

import type { Client } from "@connectrpc/connect";
import type { CreateSessionInitialValues, HandedOff } from "tddy-session-create-web";
import type { RoomHandle } from "tddy-client-web";
import type { SessionService, SessionEntry } from "tddy-client-web/gen/session_pb";
import type { ProjectService, ProjectEntry } from "tddy-client-web/gen/project_pb";
import type { AccountsService } from "tddy-client-web/gen/accounts_pb";
import type { CatalogService } from "tddy-client-web/gen/catalog_pb";
import type { ExecToolService } from "tddy-client-web/gen/exec_tools_pb";
import type { ActivityService } from "tddy-client-web/gen/activity_pb";
import type { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import type { TerminalSessionService } from "tddy-client-web/gen/terminal_session_pb";
import type { CodeNavigationService } from "tddy-client-web/gen/code_navigation_pb";
import type { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import type { TaskService } from "tddy-client-web/gen/tasks_pb";
import type { SessionAttachmentState } from "./useSessionAttachment";
import type { ResumeProgressListener } from "./resumeProgress";
import type { ReactivationState } from "./useSessionReactivation";
import type { SessionAttachmentHint } from "tddy-client-web/connections/session";
import type { HostConnection } from "tddy-client-web/connections/types";
import type { InspectorDrawerState } from "./SessionInspectorDrawer";
import type { ToolShortcutDef } from "tddy-terminal-web";
import type { ByteDelta, SessionRuntimeState } from "./sessionRuntimeRegistry";

type ConnectionClient = Client<typeof SessionService>;
type ProjectClient = Client<typeof ProjectService>;
type CatalogClient = Client<typeof CatalogService>;
type AccountsClient = Client<typeof AccountsService>;
type ExecToolClient = Client<typeof ExecToolService>;
type TaskClient = Client<typeof TaskService>;
type SessionFilesClient = Client<typeof SessionFilesService>;
import type { SessionAgentClient } from "./sessionRuntimeProps";
type ActivityClient = Client<typeof ActivityService>;
type TerminalClient = Client<typeof TerminalSessionService>;
type WorktreeClient = Client<typeof WorktreeService>;
type CodeNavigationClient = Client<typeof CodeNavigationService>;

import type { StackChildMetadata } from "tddy-workqueue-web";
import type { Client as WorkQueueClient_ } from "@connectrpc/connect";
import type { WorkQueueService } from "tddy-client-web/gen/work_queue_pb";
type WorkQueueClient = WorkQueueClient_<typeof WorkQueueService>;

export interface SessionMainPaneProps {
  selectedSession: SessionEntry | null;
  attachment: SessionAttachmentState;
  /** How the attached session is reached — passed to the custom workflow views, whose chat panels
   *  join the session's room as their own participant. `null` unless a room-backed session is
   *  attached. */
  attachmentHint?: SessionAttachmentHint | null;
  inspectorState: InspectorDrawerState;
  onToggleInspector: () => void;
  onInspectorClose: () => void;
  onInspectorExpand: () => void;
  onInspectorRestore: () => void;
  onResume: (sessionId: string) => void;
  /** The same Resume as `onResume`, but it rejects with why the session did not come back — the
   *  stopped Agent tab's toast shows that reason, and each streamed event the resume reports
   *  goes to its `onProgress` (`#live-truth` 2/5). */
  onResumeSession: (sessionId: string, onProgress?: ResumeProgressListener) => Promise<void>;
  /** The selected session's reactivation (`#live-truth` 5/5): while one runs — or waits for its
   *  Retry — the stopped Agent tab's toast shows it instead of the plain Resume offer. */
  reactivation?: ReactivationState | null;
  /** Start `reactivation` again after it failed. */
  onRetryReactivation?: () => void;
  /** Whether a resume attempt is running for the selected session: the Resume
   *  button spins and is disabled, here and in the inspector. */
  resumeInFlight?: boolean;
  onDelete: (sessionId: string) => void;
  onTerminate: (sessionId: string) => void;
  /** Whether the selected session's Terminate is in flight: the stop answers only once the
   *  agent is gone, so the inspector's button reads "Terminating…" and is disabled. */
  terminateInFlight?: boolean;
  // Create session mode
  isCreating?: boolean;
  /** The New-session form's pre-fill: what NewSessionModal's **More options** handed over (n34).
   *  Absent: the form opens at its own defaults. */
  createInitialValues?: CreateSessionInitialValues;
  client?: ConnectionClient;
  /** `project.ProjectService` on the same host as `client` — create form project registry reads. */
  projectClient?: ProjectClient;
  /** The task service on the same host as `client`: the create form cancels a start in progress through it. */
  taskClient?: TaskClient;
  /**
   * The worktree service on the same host as `client` — the Code pane, the inspector's Worktree tab
   * and the create form's host-document picker all read worktrees through it. Absent for the same
   * reason `client` can be: no daemon is reachable yet.
   */
  worktreeClient?: WorktreeClient;
  /**
   * The code-navigation service on the same host as `worktreeClient` — definition, references and
   * hover for the Code pane's preview. Absent, the preview stays read-only text.
   */
  codeNavigationClient?: CodeNavigationClient;
  /**
   * The terminal service on the same host as `client` — each runtime claims its control lease and
   * carries its host-served terminal I/O over it. Absent for the same reason `client` can be: no
   * daemon is reachable yet.
   */
  terminalClient?: TerminalClient;
  /**
   * The session-files service on the same host as `client` — the inspector's Files tab and the
   * create form's attachment staging read and write through it. Absent for the same reason `client`
   * can be: no daemon is reachable yet.
   */
  sessionFilesClient?: SessionFilesClient;
  /**
   * The session-agent service on the same host as `client` — the Add-agent flow attaches through
   * it and each runtime's conversation panes talk to their agent over it. `#unbundle` node 7 took
   * the roster and conversation RPCs out of `session.SessionService`, so they need their own
   * client; absent for the same reason `client` can be.
   */
  sessionAgentClient?: SessionAgentClient;
  /**
   * The activity service on the same host as `client` — the ACP-replay overlay and the Activities
   * view read their transcript through it. Node 7 took those RPCs out too.
   */
  activityClient?: ActivityClient;
  /** `catalog.CatalogService` on the same host as `client` — create form and agent pickers. */
  catalogClient?: CatalogClient;
  /** `accounts.AccountsService` — the create form lists the person's provider accounts through it. */
  accountsClient?: AccountsClient;
  /** `exec_tools.ExecToolService` on the same host as `client` — inspector Tools tab. */
  execToolClient?: ExecToolClient;
  /** The connection to the daemon that owns the selected session — a runtime attaches its spawned
   *  child conversations over it, and the inspector's media tabs are gated on it. `null` until a
   *  host is reachable.
   *
   *  Required, with no default, for the reason `SessionInspectorDrawer.hostConnection` (which this
   *  feeds) and `InspectorTabs.mediaAvailable` are: the only possible default is `null`, `null`
   *  hides the VNC and Screen Sharing tabs, and so a call site that forgot the prop would lose them
   *  silently — the pane would look exactly like one whose host cannot carry a track. */
  host: HostConnection | null;
  sessionToken?: string;
  /** The signed-in user's login, which the agent-conversation tabs need in order to cancel when
   *  they are closed. `null` (the default) when none is signed in, and the cancel is refused. */
  callerLogin?: string | null;
  onCancelCreate?: () => void;
  onSessionCreated?: (sessionId: string) => void;
  /**
   * A start from the create pane or the Work queue tab's Start-session dialog was handed off
   * (`#start-tab` 8/8): the screen adds its row and opens its Progress tab — the same handler the
   * new-session modal hands off to.
   *
   * TODO(pane-handoff): implement — the pane's `onHandedOff` and the tab's `onChildStartHandedOff`.
   */
  onStartHandedOff?: (start: HandedOff) => void;
  /** LiveKit room for the connected session — used by the VNC / screen-sharing overlay. */
  room?: RoomHandle | null;
  /** Shortcut presets for the connected session — shown as the mobile shortcut overlay. */
  mobileShortcuts?: ToolShortcutDef[];
  /** Fired when the operator clicks a subagent session's "Switch" in the Inspector's Agents tab —
   *  the parent selects that session in the drawer (focuses its runtime). No transport of its own. */
  onSwitchPeer?: (sessionId: string) => void;
  /** Inspector I/O traffic (req 5 dual source): live runtime counters for active sessions,
   *  daemon-sourced `SessionEntry` fields for inactive / non-LiveKit sessions. */
  traffic?: { bytesIn: number; bytesOut: number; lastDataReceivedAt: number | null } | null;
  /** Project registry — used to resolve an unscoped session's project (empty `projectId`) from its
   *  `repoPath` before the worktree Code pane's RPCs, which require a non-empty `project_id`. */
  /** The `session` metadata each live participant publishes, keyed by session id — the Work queue tab
   *  marks an item in progress from it (D37, D38). */
  /** `work_queue.WorkQueueService` on the selected daemon — the inspector's Work queue tab reads and edits its queue through it. */
  workQueueClient?: WorkQueueClient;
  sessionMetadataBySessionId?: ReadonlyMap<string, StackChildMetadata>;
  /** Fired after a child session is spawned from the Work queue tab, so the drawer can list it at once. */
  onChildSessionStarted?: (entry: { sessionId: string; recipe: string; projectId: string }) => void;
  projects?: ReadonlyArray<ProjectEntry>;
  /** Attached runtimes — one mounted terminal per entry (focused visible, others hidden). */
  runtimes?: ReadonlyArray<SessionRuntimeState>;
  /** The full drawer session list — passed to each runtime so it can render its spawned child
   *  conversations (`orchestratorSessionId === session`) as tabs. */
  sessions?: ReadonlyArray<SessionEntry>;
  /** The focused runtime's session id (visible); others are `display:none` but stay mounted. */
  focusedRuntimeId?: string | null;
  /** Register a session's Agent-terminal text-insert (for the inspector Files-tab click/tap route). */
  onSessionRegisterInsert?: (sessionId: string, insertInput: (text: string) => void) => void;
  /** Insert an uploaded file's host path into the focused session's terminal (Files tab → Insert /
   *  tap), closing the inspector. */
  onInsertPathIntoTerminal?: (hostPath: string) => void;
  /** Evict a session's runtime terminal (e.g. remote session ended). */
  onSessionDisconnect?: (sessionId: string) => void;
  /** Fold a session's terminal I/O bytes into its runtime counters (inspector I/O meter). */
  onSessionBytes?: (sessionId: string, delta: ByteDelta) => void;
  /** Lazy builder for a session-scoped `exec_tools.ExecToolService` client (session-participant
   *  routing) — used by the inspector's Tools tab. */
  buildSessionExecToolClient?: () => ExecToolClient | null;
  /** Lazy builder for a session-scoped `activity.ActivityService` client. Separate from
   *  `buildSessionExecToolClient` because `tddy-coder`'s session participant serves the replay and activity
   *  families at their own coordinate since `#unbundle` node 7 — one builder could only return one
   *  service's client, and the transcript must come off the session's own process when it has one. */
  buildSessionActivityClient?: () => ActivityClient | null;
}
