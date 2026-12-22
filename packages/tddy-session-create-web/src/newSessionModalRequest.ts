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
  const request: StartSessionRequestInit = {
    sessionToken: values.sessionToken,
    projectId: values.projectId,
    daemonInstanceId: values.daemonInstanceId,
    sessionType: values.sessionType,
    model: values.model,
    effort: values.effort,
    providerAccountId: values.providerAccountId,
    providerBuiltIn: values.providerBuiltIn,
    initialPrompt: values.initialPrompt,
    attachments: values.attachments,
  };
  if (values.target !== undefined) request.target = values.target;
  // A blank branch name sends no branch fields, so the daemon generates the branch.
  if (values.branchName.trim() !== "") {
    request.branchWorktreeIntent = "new_branch_from_base";
    request.newBranchName = values.branchName;
    // A named branch is refused, not renamed (`#start-tab` 7/8): the Progress tab offers the
    // create pane's three choices for a branch another session already owns.
    request.onBranchConflict = "reject";
  }
  return request;
}

/** A Main checkout start: a writable CLI session whose directory is the project's primary checkout. */
export function buildMainCheckoutRequest(values: MainCheckoutValues): StartSessionRequestInit {
  const request: StartSessionRequestInit = {
    sessionToken: values.sessionToken,
    projectId: values.projectId,
    daemonInstanceId: values.daemonInstanceId,
    sessionType: values.sessionType,
    model: values.model,
    effort: values.effort,
    providerAccountId: values.providerAccountId,
    providerBuiltIn: values.providerBuiltIn,
    initialPrompt: values.initialPrompt,
    attachments: values.attachments,
    repoPath: values.primaryCheckout,
  };
  if (values.target !== undefined) request.target = values.target;
  return request;
}

/** A Shell start: a `workspace` session in the home directory, a new worktree or an existing one. */
export function buildShellRequest(values: ShellValues): StartSessionRequestInit {
  // Exactly one placement names itself: `home_directory` for the home, a branch for a new worktree,
  // a path for an existing one.
  const request: StartSessionRequestInit = {
    sessionToken: values.sessionToken,
    projectId: values.projectId,
    daemonInstanceId: values.daemonInstanceId,
    sessionType: "workspace",
  };
  if (values.target !== undefined) request.target = values.target;
  switch (values.directory.kind) {
    case "home":
      request.homeDirectory = true;
      break;
    case "new-worktree":
      request.branchWorktreeIntent = "new_branch_from_base";
      request.newBranchName = values.directory.branchName;
      break;
    case "existing-worktree":
      request.repoPath = values.directory.path;
      break;
  }
  return request;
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
  return {
    sessionToken,
    sessionId,
    kind: terminal.kind === "bash" ? "" : "tmux-new",
    tmuxSession: terminal.kind === "tmux" ? terminal.name : "",
    wrappers: onTarget ? [{ kind: "target" }] : [],
  };
}

/** What **More options** hands the New-session form: the Coding values it can show. */
export function moreOptionsValues(values: CodingValues): CreateSessionInitialValues {
  const handed: CreateSessionInitialValues = {
    sessionType: values.sessionType,
    projectId: values.projectId,
    daemonInstanceId: values.daemonInstanceId,
    initialPrompt: values.initialPrompt,
    branchIntent: "new_branch_from_base",
    newBranchName: values.branchName,
  };
  // A control left at its default hands nothing over, so the form keeps its own default.
  if (values.model !== "") handed.model = values.model;
  return handed;
}
