/**
 * Unit tests for the create-session request builder.
 *
 * `buildStartSessionRequest` assembles the three per-session-type `StartSessionRequest` shapes the
 * new-session form submits. It was lifted out of `CreateSessionPane.tsx` as a pure function over a
 * named form-value bag, so which fields each session type sends — and, more importantly, which it
 * deliberately sends *empty* — can be asserted directly instead of only through the DOM.
 *
 * Run as a Cypress spec because that is this package's only working test runner — `tsc` is not a
 * gate here. Nothing is mounted: these are pure-function tests.
 *
 * Changeset: docs/dev/1-WIP/2026-09-18-sandboxed-codebase-mode-from-the-web.md
 */

import { create } from "@bufbuild/protobuf";
import { SessionTargetSchema } from "tddy-client-web/gen/session_pb";
import type { SessionAttachmentInit } from "../../src/hooks/useSessionAttachments";
import {
  buildStartSessionRequest,
  type CliAgentFeatures,
  type CreateSessionFormValues,
} from "../../src/createSessionRequest";

/**
 * The features the pane derives from the wire row a daemon serves for `claude`
 * (`cypress/support/servedAgents.ts`): its argv binds a model, a permission mode, the
 * bypass and a prompt; its spec declares `managed_workflow` and `split_host`; a route
 * can point it at Anthropic.
 */
const CLAUDE_FEATURES: CliAgentFeatures = {
  bindsModel: true,
  bindsPermissionMode: true,
  bindsSkipPermissions: true,
  bindsPrompt: true,
  managedWorkflow: true,
  splitHost: true,
  providerRoutable: true,
};

/** The same derivation for `cursor`: no permission mode or bypass in its argv, no `split_host`. */
const CURSOR_FEATURES: CliAgentFeatures = {
  bindsModel: true,
  bindsPermissionMode: false,
  bindsSkipPermissions: false,
  bindsPrompt: true,
  managedWorkflow: true,
  splitHost: false,
  providerRoutable: false,
};

/**
 * A form holding nothing but a token and a project — every other value at the empty state the pane
 * starts it in. Each test names the handful of values its own claim rests on, so what a case
 * depends on is what it spells out.
 */
function aFormWith(values: Partial<CreateSessionFormValues>): CreateSessionFormValues {
  return {
    sessionToken: "token-1",
    projectId: "project-1",
    branchIntent: "new_branch_from_base",
    newBranchName: "",
    createRemoteBranch: true,
    selectedBaseBranch: "",
    selectedBranchToWorkOn: "",
    daemonInstanceId: "",
    sessionType: "claude-cli",
    sessionLaunch: "agent_cli",
    cliFeatures: CLAUDE_FEATURES,
    toolPath: "",
    selectedAgentId: "",
    recipe: "tdd",
    workQueueParent: "",
    workItemId: "",
    workQueueParentDaemonInstanceId: "",
    model: "sonnet",
    permissionMode: "auto",
    dangerouslySkipPermissions: false,
    placementWithdrawsPermissionBypass: false,
    initialPrompt: "",
    sandbox: false,
    managedCodebase: false,
    sandboxedCodebase: false,
    isSplitCodebase: false,
    selectedAgentIds: [],
    clonePlacedAgentIds: [],
    semanticIndex: false,
    codebaseDaemonInstanceId: "",
    sshConfigHost: "",
    ...values,
  };
}

describe("create session request builder", () => {
  it("asks to be refused rather than renamed when another session owns the branch", () => {
    // Given any form at all — this form has an operator to prompt
    const form = aFormWith({});

    // When the request is built
    const request = buildStartSessionRequest(form, null, []);

    // Then the daemon is told to reject rather than silently hand back "<branch>-1"
    expect(request.onBranchConflict).to.equal("reject");
  });

  it("sends a tool session as the agent the operator picked, on the tool path", () => {
    // Given a tool session with an agent and a tool path
    const form = aFormWith({
      sessionType: "tool",
      sessionLaunch: "tddy_coder",
      selectedAgentId: "explorer",
      toolPath: "/usr/bin/tddy-coder",
    });

    // When the request is built
    const request = buildStartSessionRequest(form, null, []);

    // Then the agent and tool path go out with the session type the toggle chose — the daemon
    // refuses an empty session type rather than reading it as a tool session
    expect(request.agent).to.equal("explorer");
    expect(request.toolPath).to.equal("/usr/bin/tddy-coder");
    expect(request.sessionType).to.equal("tool");
  });

  it("names no owning host for a tool session's stack parent", () => {
    // Given a tool session parented to an orchestrator
    const form = aFormWith({ sessionType: "tool",
      sessionLaunch: "tddy_coder", workQueueParent: "session-7" });

    // When the request is built
    const request = buildStartSessionRequest(form, null, []);

    // Then the host is left empty: a tool session's chain base is resolved by the tddy-coder the
    // daemon spawns, against that process's own sessions tree, so a host here names a routing the
    // start never performs
    expect(request.workQueueParent).to.equal("session-7");
    expect(request.workQueueParentDaemonInstanceId).to.equal("");
  });

  it("sends no codebase host for a cursor-cli session", () => {
    // Given a cursor-cli session whose form still holds a host picked while it was claude-cli
    const form = aFormWith({
      sessionType: "cursor-cli",
      cliFeatures: CURSOR_FEATURES,
      managedCodebase: true,
      codebaseDaemonInstanceId: "host-b",
      isSplitCodebase: true,
    });

    // When the request is built
    const request = buildStartSessionRequest(form, null, []);

    // Then no host goes out: cursor-agent has no tool allowlist, so a split codebase could only be
    // suggested to it, never enforced, and the daemon refuses such a request
    expect(request.sessionType).to.equal("cursor-cli");
    expect(request.codebaseDaemonInstanceId).to.equal("");
  });

  it("withdraws the recipe from a split claude-cli session", () => {
    // Given a split placement — the worktree is on another daemon than the agent
    const form = aFormWith({
      sessionType: "claude-cli",
      managedCodebase: true,
      isSplitCodebase: true,
      codebaseDaemonInstanceId: "host-b",
      recipe: "tdd",
    });

    // When the request is built
    const request = buildStartSessionRequest(form, null, []);

    // Then the recipe is dropped — its tooling runs against a repository on the agent's daemon,
    // which a split session does not have, and the daemon refuses the combination
    expect(request.recipe).to.equal("");
    expect(request.codebaseDaemonInstanceId).to.equal("host-b");
  });

  it("keeps the recipe on a co-located managed claude-cli session", () => {
    // Given a managed codebase on the session's own host
    const form = aFormWith({
      sessionType: "claude-cli",
      managedCodebase: true,
      isSplitCodebase: false,
      recipe: "bugfix",
    });

    // When the request is built
    const request = buildStartSessionRequest(form, null, []);

    // Then the recipe goes out, and no codebase host is named
    expect(request.recipe).to.equal("bugfix");
    expect(request.codebaseDaemonInstanceId).to.equal("");
  });

  it("sends no permission bypass on a placement that withdraws it", () => {
    // Given the bypass still held in form state under a placement that withdraws its control
    const form = aFormWith({
      sessionType: "claude-cli",
      dangerouslySkipPermissions: true,
      placementWithdrawsPermissionBypass: true,
    });

    // When the request is built
    const request = buildStartSessionRequest(form, null, []);

    // Then the flag is withheld — on these placements the agent's deny list *is* the confinement
    expect(request.dangerouslySkipPermissions).to.equal(false);
  });

  it("sends the permission bypass on a placement that still offers it", () => {
    // Given the bypass chosen on an ordinary co-located session
    const form = aFormWith({
      sessionType: "claude-cli",
      dangerouslySkipPermissions: true,
      placementWithdrawsPermissionBypass: false,
    });

    // When the request is built
    const request = buildStartSessionRequest(form, null, []);

    // Then it goes out as chosen
    expect(request.dangerouslySkipPermissions).to.equal(true);
  });

  it("sends the jailed-codebase placement with the placements it replaced already cleared", () => {
    // Given the jailed codebase chosen, which cleared the other two in the form
    const form = aFormWith({
      sessionType: "claude-cli",
      sandboxedCodebase: true,
      sandbox: false,
      managedCodebase: false,
    });

    // When the request is built
    const request = buildStartSessionRequest(form, null, []);

    // Then the request says what the screen says — one placement, the other two empty
    expect(request.sandboxedCodebase).to.equal(true);
    expect(request.sandbox).to.equal(false);
    expect(request.managedCodebase).to.equal(false);
  });

  it("sends run_in_tmux for a plain claude-cli placement", () => {
    // Given
    const form = aFormWith({ sessionType: "claude-cli", runInTmux: true });

    // When
    const request = buildStartSessionRequest(form, null, []);

    // Then
    expect(request.runInTmux).to.equal(true);
  });

  it("never sends run_in_tmux with a placement the daemon refuses it with", () => {
    for (const placement of [
      { sandbox: true },
      { sandboxedCodebase: true },
      { managedCodebase: true, isSplitCodebase: true, codebaseDaemonInstanceId: "build-box-2" },
    ]) {
      // Given a tmux choice left on beside that placement
      const form = aFormWith({ sessionType: "claude-cli", runInTmux: true, ...placement });

      // When
      const request = buildStartSessionRequest(form, null, []);

      // Then
      expect(request.runInTmux, JSON.stringify(placement)).to.equal(false);
    }
  });

  it("sends run_in_tmux for every CLI harness type, and never with a placement the daemon refuses it with", () => {
    for (const sessionType of ["cursor-cli", "opencode-cli", "muse-cli", "warp-cli"] as const) {
      // Given a tmux choice on a harness with nothing refusing it
      const plain = aFormWith({ sessionType, runInTmux: true });

      // When
      const request = buildStartSessionRequest(plain, null, []);

      // Then
      expect(request.runInTmux, sessionType).to.equal(true);

      for (const placement of [
        { sandbox: true },
        { sandboxedCodebase: true },
        { isSplitCodebase: true, codebaseDaemonInstanceId: "build-box-2" },
      ]) {
        // Given a tmux choice left on beside that placement
        const refused = aFormWith({ sessionType, runInTmux: true, ...placement });

        // When
        const refusedRequest = buildStartSessionRequest(refused, null, []);

        // Then
        expect(refusedRequest.runInTmux, `${sessionType} ${JSON.stringify(placement)}`).to.equal(
          false,
        );
      }
    }
  });

  it("sends no tmux choice for a target start the operator did not touch", () => {
    // Given a start on an SSH target with the tmux toggle untouched
    const form = aFormWith({
      sessionType: "claude-cli",
      target: create(SessionTargetSchema, {
        kind: { case: "ssh", value: { configHost: "buildbox" } },
      }),
    });

    // When
    const request = buildStartSessionRequest(form, null, []);

    // Then — unset, so the daemon applies its target default (tmux)
    expect(request.runInTmux).to.equal(undefined);
  });

  it("sends an explicit tmux off for a target start the operator turned off", () => {
    // Given a start on an SSH target with the tmux toggle turned off
    const form = aFormWith({
      sessionType: "claude-cli",
      runInTmux: false,
      target: create(SessionTargetSchema, {
        kind: { case: "ssh", value: { configHost: "buildbox" } },
      }),
    });

    // When
    const request = buildStartSessionRequest(form, null, []);

    // Then
    expect(request.runInTmux).to.equal(false);
  });

  it("sends no tmux choice for a host start the operator did not touch", () => {
    // Given a start on this host with the tmux toggle untouched
    const form = aFormWith({ sessionType: "claude-cli" });

    // When
    const request = buildStartSessionRequest(form, null, []);

    // Then — unset, so the daemon applies its host default (no tmux)
    expect(request.runInTmux).to.equal(undefined);
  });

  it("replaces the branch fields with a conflict resolution's own", () => {
    // Given a form holding the branch the daemon refused
    const form = aFormWith({ sessionType: "claude-cli", newBranchName: "feature/taken" });

    // When the operator resolves the conflict by renaming
    const request = buildStartSessionRequest(form, { newBranchName: "feature/taken-2" }, []);

    // Then the resolution's branch is what goes out
    expect(request.newBranchName).to.equal("feature/taken-2");
  });

  it("carries the attachments the form staged", () => {
    // Given one staged attachment
    const attachment: SessionAttachmentInit = {
      basename: "PRD.md",
      source: {
        case: "staged",
        value: { daemonInstanceId: "host-a", stagingId: "staged-1" },
      },
    };

    // When the request is built with it
    const request = buildStartSessionRequest(aFormWith({}), null, [attachment]);

    // Then it rides along
    expect(request.attachments).to.deep.equal([attachment]);
  });

  it("sends an empty attachment list for a form with nothing attached", () => {
    // Given a form with nothing attached
    // When the request is built
    const request = buildStartSessionRequest(aFormWith({}), null, []);

    // Then the list is empty — byte-for-byte the request this pane has always sent
    expect(request.attachments).to.deep.equal([]);
  });

  it("sends the effort the operator chose for a CLI agent", () => {
    // Given a claude-cli form whose effort picker holds "high"
    const form = aFormWith({ effort: "high" });

    // When the request is built
    const request = buildStartSessionRequest(form, null, []);

    // Then it goes out as `effort` (#orchestrators 3/11)
    expect(request.effort).to.equal("high");
  });

  it("sends no effort for a tool session, whatever the form holds", () => {
    // Given a tool session with an effort left over from a CLI agent's picker
    const form = aFormWith({ sessionType: "tool", sessionLaunch: "tddy_coder", effort: "high" });

    // When the request is built
    const request = buildStartSessionRequest(form, null, []);

    // Then it is sent empty — a tool session's agent is launched by tddy-coder, which takes none
    expect(request.effort).to.equal("");
  });
  it("sends the name the operator gave a CLI session, trimmed", () => {
    // Given a claude-cli form whose Name field holds a padded name
    const form = aFormWith({ displayName: "  Fix the login flow  " });

    // When the request is built
    const request = buildStartSessionRequest(form, null, []);

    // Then it goes out as `display_name`, without the padding
    expect(request.displayName).to.equal("Fix the login flow");
  });

  it("sends no name for a CLI session whose Name field is blank", () => {
    // Given a claude-cli form whose Name field holds only whitespace
    const form = aFormWith({ displayName: "   " });

    // When the request is built
    const request = buildStartSessionRequest(form, null, []);

    // Then the session starts unnamed — labelled by its worktree, as before
    expect(request.displayName ?? "").to.equal("");
  });

  it("sends the name the operator gave an orchestrator", () => {
    // Given the Session orchestrator switch is on and a name is given
    const form = aFormWith({ orchestrator: true, displayName: "Night shift" });

    // When the request is built
    const request = buildStartSessionRequest(form, null, []);

    // Then the orchestrator starts under that name
    expect(request.displayName).to.equal("Night shift");
  });

  it("sends no name for a tool session, whatever the form holds", () => {
    // Given a tool session with a name left over from a CLI session's form
    const form = aFormWith({
      sessionType: "tool",
      sessionLaunch: "tddy_coder",
      displayName: "Fix the login flow",
    });

    // When the request is built
    const request = buildStartSessionRequest(form, null, []);

    // Then it is sent empty — the daemon refuses a name on a tddy_coder launch, whose tddy-coder
    // writes the session's record itself
    expect(request.displayName ?? "").to.equal("");
  });

  it("sends forwardSshAgent only together with a target", () => {
    // Given the same ticked choice, once with a derived host's target and once without one —
    // a tick left over from a derived host the operator moved away from
    const onBuildbox = aFormWith({
      target: create(SessionTargetSchema, { kind: { case: "ssh", value: { configHost: "buildbox" } } }),
      forwardSshAgent: true,
    });
    const onThisHost = aFormWith({ forwardSshAgent: true });

    // When each request is built
    const toBuildbox = buildStartSessionRequest(onBuildbox, null, []);
    const toThisHost = buildStartSessionRequest(onThisHost, null, []);

    // Then only the target start forwards — the daemon refuses forwarding without a target
    expect(toBuildbox.forwardSshAgent).to.equal(true);
    expect(toThisHost.forwardSshAgent ?? false).to.equal(false);
  });
});
