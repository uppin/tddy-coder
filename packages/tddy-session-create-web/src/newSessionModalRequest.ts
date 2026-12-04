/**
 * The requests NewSessionModal sends (n34), one builder per kind. The Orchestrator kind keeps
 * `buildOrchestratorComposerRequest` (`orchestratorStartRequest.ts`).
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md
 */

import type { MessageInitShape } from "@bufbuild/protobuf";
import type { SessionTarget } from "tddy-client-web/gen/session_pb";
import type { StartTerminalSessionRequestSchema } from "tddy-client-web/gen/terminal_session_pb";
import type { CreateSessionInitialValues } from "./createSessionPaneProps";
import type { SessionAttachmentInit, StartSessionRequestInit } from "./hooks/useSessionAttachments";

export type StartTerminalSessionRequestInit = MessageInitShape<typeof StartTerminalSessionRequestSchema>;

/** What every kind's start names: who asks, for which project, on which host. */
export interface NewSessionPlacement {
  sessionToken: string;
  projectId: string;
  /** The daemon the session is started on: a derived host's parent, or the chosen daemon itself. */
  daemonInstanceId: string;
  /** A derived host's target (ssh alias, Coder workspace); absent on a daemon. */
  target?: SessionTarget;
}

/** The agent controls the Coding and Main checkout kinds share. */
export interface NewSessionAgentChoice {
  sessionType: string;
  model: string;
  /** One of the agent's served effort levels; empty for the agent's own default. */
  effort: string;
  /** The provider account the agent runs on; empty for its vendor. */
  providerAccountId: string;
  /** The operator explicitly chose the vendor, overriding any default account. */
  providerBuiltIn: boolean;
  /** The text in the modal's box: the agent's first prompt. */
  initialPrompt: string;
  /** Documents the daemon materializes before the agent starts, already staged. */
  attachments: SessionAttachmentInit[];
}

export interface CodingValues extends NewSessionPlacement, NewSessionAgentChoice {
  /** The new branch's name; blank lets the daemon generate one. */
  branchName: string;
}

export interface MainCheckoutValues extends NewSessionPlacement, NewSessionAgentChoice {
  /** The project's primary checkout on the chosen daemon (`ProjectEntry.main_repo_path`). */
  primaryCheckout: string;
}

/** Where a Shell session runs. */
export type ShellDirectory =
  | { kind: "home" }
  | { kind: "new-worktree"; branchName: string }
  | { kind: "existing-worktree"; path: string };

/** What a Shell session's tab runs. */
export type ShellTerminal = { kind: "bash" } | { kind: "tmux"; name: string };

export interface ShellValues extends NewSessionPlacement {
  directory: ShellDirectory;
}

/** A Coding start: a CLI session on a new branch of the project, on a daemon or a target. */
export function buildCodingRequest(values: CodingValues): StartSessionRequestInit {
  // TODO(n34): implement — the contract is pinned by newSessionModalRequest.test.ts.
  void values;
  throw new Error("TODO(n34): buildCodingRequest is not implemented");
}

/** A Main checkout start: a writable CLI session whose directory is the project's primary checkout. */
export function buildMainCheckoutRequest(values: MainCheckoutValues): StartSessionRequestInit {
  // TODO(n34): implement — the contract is pinned by newSessionModalRequest.test.ts.
  void values;
  throw new Error("TODO(n34): buildMainCheckoutRequest is not implemented");
}

/** A Shell start: a `workspace` session in the home directory, a new worktree or an existing one. */
export function buildShellRequest(values: ShellValues): StartSessionRequestInit {
  // TODO(n34): implement — the contract is pinned by newSessionModalRequest.test.ts.
  void values;
  throw new Error("TODO(n34): buildShellRequest is not implemented");
}

/**
 * The tab a Shell start opens on the session it started: the login shell (kind `""`) or a fresh
 * tmux session (`tmux-new`, named as typed), wrapped in the session's target when it has one.
 */
export function shellTerminalRequest(
  sessionToken: string,
  sessionId: string,
  terminal: ShellTerminal,
  onTarget: boolean,
): StartTerminalSessionRequestInit {
  // TODO(n34): implement — the contract is pinned by newSessionModalRequest.test.ts.
  void sessionToken;
  void sessionId;
  void terminal;
  void onTarget;
  throw new Error("TODO(n34): shellTerminalRequest is not implemented");
}

/** What **More options** hands the New-session form: the Coding values it can show. */
export function moreOptionsValues(values: CodingValues): CreateSessionInitialValues {
  // TODO(n34): implement — the contract is pinned by newSessionModalRequest.test.ts.
  void values;
  throw new Error("TODO(n34): moreOptionsValues is not implemented");
}
