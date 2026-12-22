/**
 * Unit tests for what NewSessionModal (n34) asks the daemon for, per kind: the fields each start
 * names and — as much — the ones it must not.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md § Web — NewSessionModal (4–9)
 */

import { describe, expect, it } from "bun:test";
import { create } from "@bufbuild/protobuf";
import { SessionTargetSchema } from "tddy-client-web/gen/session_pb";
import type { SessionAttachmentInit } from "./hooks/useSessionAttachments";
import {
  buildCodingRequest,
  buildMainCheckoutRequest,
  buildShellRequest,
  moreOptionsValues,
  shellTerminalRequest,
  type CodingValues,
  type MainCheckoutValues,
  type ShellValues,
} from "./newSessionModalRequest";

const A_STAGED_DOCUMENT: SessionAttachmentInit = {
  basename: "brief.md",
  source: { case: "staged", value: { daemonInstanceId: "workstation-1", stagingId: "staging-1", fileName: "brief.md" } },
};

const AN_SSH_TARGET = create(SessionTargetSchema, { kind: { case: "ssh", value: { configHost: "devbox" } } });

/** A Coding start filled in on every control, on a daemon. */
function aCodingStart(overrides: Partial<CodingValues> = {}): CodingValues {
  return {
    sessionToken: "tok",
    projectId: "p-tddy",
    daemonInstanceId: "workstation-1",
    sessionType: "codex-cli",
    model: "gpt-5.3-codex",
    effort: "",
    providerAccountId: "acct-openai",
    providerBuiltIn: false,
    initialPrompt: "Fix the flaky test",
    attachments: [A_STAGED_DOCUMENT],
    branchName: "fix/flaky-test",
    ...overrides,
  };
}

function aMainCheckoutStart(overrides: Partial<MainCheckoutValues> = {}): MainCheckoutValues {
  return {
    sessionToken: "tok",
    projectId: "p-tddy",
    daemonInstanceId: "workstation-1",
    sessionType: "claude-cli",
    model: "opus",
    effort: "high",
    providerAccountId: "",
    providerBuiltIn: false,
    initialPrompt: "Bump the lockfile",
    attachments: [],
    primaryCheckout: "/home/dev/tddy-coder",
    ...overrides,
  };
}

function aShellStart(overrides: Partial<ShellValues> = {}): ShellValues {
  return {
    sessionToken: "tok",
    projectId: "p-tddy",
    daemonInstanceId: "workstation-1",
    directory: { kind: "home" },
    ...overrides,
  };
}

describe("buildCodingRequest", () => {
  it("names the agent, model, effort, provider, prompt, attachments and a new branch from the project's base", () => {
    // When
    const request = buildCodingRequest(aCodingStart());

    // Then
    expect(request).toEqual({
      sessionToken: "tok",
      projectId: "p-tddy",
      daemonInstanceId: "workstation-1",
      sessionType: "codex-cli",
      model: "gpt-5.3-codex",
      effort: "",
      providerAccountId: "acct-openai",
      providerBuiltIn: false,
      initialPrompt: "Fix the flaky test",
      attachments: [A_STAGED_DOCUMENT],
      branchWorktreeIntent: "new_branch_from_base",
      newBranchName: "fix/flaky-test",
      // A named branch is refused, not renamed (`#start-tab` 7/8): the Progress tab offers the
      // create pane's three choices for a branch another session already owns.
      onBranchConflict: "reject",
    });
  });

  it("a blank branch name sends no branch fields, so the daemon generates the branch", () => {
    // When
    const request = buildCodingRequest(aCodingStart({ branchName: "  " }));

    // Then
    expect({ intent: request.branchWorktreeIntent, name: request.newBranchName }).toEqual({
      intent: undefined,
      name: undefined,
    });
  });

  it("a derived host's target goes out with the start", () => {
    // When
    const request = buildCodingRequest(aCodingStart({ target: AN_SSH_TARGET }));

    // Then
    expect(request.target).toEqual(AN_SSH_TARGET);
  });

  it("names no role, directory or home placement", () => {
    // When
    const request = buildCodingRequest(aCodingStart());

    // Then
    expect({ role: request.sessionRole, repoPath: request.repoPath, home: request.homeDirectory }).toEqual({
      role: undefined,
      repoPath: undefined,
      home: undefined,
    });
  });
});

describe("buildMainCheckoutRequest", () => {
  it("runs the agent in the project's primary checkout, with no branch, target or role", () => {
    // When
    const request = buildMainCheckoutRequest(aMainCheckoutStart());

    // Then
    expect(request).toEqual({
      sessionToken: "tok",
      projectId: "p-tddy",
      daemonInstanceId: "workstation-1",
      sessionType: "claude-cli",
      model: "opus",
      effort: "high",
      providerAccountId: "",
      providerBuiltIn: false,
      initialPrompt: "Bump the lockfile",
      attachments: [],
      repoPath: "/home/dev/tddy-coder",
    });
  });
});

describe("buildShellRequest", () => {
  it("a home-directory shell is a workspace session asking for the home directory", () => {
    // When
    const request = buildShellRequest(aShellStart());

    // Then
    expect(request).toEqual({
      sessionToken: "tok",
      projectId: "p-tddy",
      daemonInstanceId: "workstation-1",
      sessionType: "workspace",
      homeDirectory: true,
    });
  });

  it("a new-worktree shell names its branch", () => {
    // When
    const request = buildShellRequest(aShellStart({ directory: { kind: "new-worktree", branchName: "spike/shell" } }));

    // Then
    expect({
      type: request.sessionType,
      intent: request.branchWorktreeIntent,
      name: request.newBranchName,
      home: request.homeDirectory,
    }).toEqual({ type: "workspace", intent: "new_branch_from_base", name: "spike/shell", home: undefined });
  });

  it("an existing-worktree shell names its path", () => {
    // When
    const request = buildShellRequest(
      aShellStart({ directory: { kind: "existing-worktree", path: "/home/dev/.worktrees/fix-x" } }),
    );

    // Then
    expect({ type: request.sessionType, repoPath: request.repoPath, home: request.homeDirectory }).toEqual({
      type: "workspace",
      repoPath: "/home/dev/.worktrees/fix-x",
      home: undefined,
    });
  });

  it("a shell on a derived host carries its target", () => {
    // When
    const request = buildShellRequest(aShellStart({ target: AN_SSH_TARGET }));

    // Then
    expect({ target: request.target, home: request.homeDirectory }).toEqual({ target: AN_SSH_TARGET, home: true });
  });
});

describe("shellTerminalRequest", () => {
  it("a Bash tab is the login shell — the empty kind — with no wrapper on a daemon", () => {
    // When
    const request = shellTerminalRequest("tok", "s-1", { kind: "bash" }, false);

    // Then
    expect(request).toEqual({ sessionToken: "tok", sessionId: "s-1", kind: "", tmuxSession: "", wrappers: [] });
  });

  it("a tmux tab creates a tmux session named as typed", () => {
    // When
    const request = shellTerminalRequest("tok", "s-1", { kind: "tmux", name: "scratch" }, false);

    // Then
    expect({ kind: request.kind, tmuxSession: request.tmuxSession }).toEqual({ kind: "tmux-new", tmuxSession: "scratch" });
  });

  it("a tab on a target session is wrapped in the target", () => {
    // When
    const request = shellTerminalRequest("tok", "s-1", { kind: "bash" }, true);

    // Then
    expect(request.wrappers).toEqual([{ kind: "target" }]);
  });
});

describe("moreOptionsValues", () => {
  it("hands the New-session form the type, project, host, model, prompt and branch", () => {
    // When
    const values = moreOptionsValues(aCodingStart());

    // Then
    expect(values).toEqual({
      sessionType: "codex-cli",
      projectId: "p-tddy",
      daemonInstanceId: "workstation-1",
      model: "gpt-5.3-codex",
      initialPrompt: "Fix the flaky test",
      branchIntent: "new_branch_from_base",
      newBranchName: "fix/flaky-test",
    });
  });
});
