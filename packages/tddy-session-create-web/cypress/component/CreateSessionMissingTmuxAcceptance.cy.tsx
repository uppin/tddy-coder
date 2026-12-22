/**
 * The missing-tmux flow of the new-session form (`#target-tmux-default` 2/2, `#start-tab` 8/8): a
 * target start whose target has no tmux is refused by the daemon — `FAILED_PRECONDITION` naming
 * tmux — unless it explicitly opted out. A refusal before the start has a task keeps the form
 * with the daemon's reason; a refusal after it is handed off is answered in the start's Progress
 * tab with **Start without tmux** (the identical start again, explicitly without tmux). Any other
 * refusal keeps rendering as it always has, and never prompts.
 *
 * The daemon side is doubled the way it speaks: `StartSession` refuses exactly a request whose
 * `run_in_tmux` is not an explicit `false`, with the refusal n1's target-start probe emits. The
 * in-memory ConnectRPC backend records the typed requests, so the retry's explicit off is read off
 * what was actually sent.
 *
 * Changeset: docs/dev/1-WIP/2026-12-12-target-tmux-default-web.md
 */

import { aClientsPortDouble } from "tddy-client-web/testkit";
import React from "react";
import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import { servedAgentWire, withDeclaredSessionTypes } from "../support/servedAgents";
import { createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { CreateSessionPane } from "../../src/CreateSessionPane";
import { useHandedOffStart, useRetryHandedOffStart } from "../../src/handedOffStarts";
import { SessionService, SessionTargetSchema, StartSessionEventSchema, type StartSessionRequest } from "tddy-client-web/gen/session_pb";
import { ProjectService } from "tddy-client-web/gen/project_pb";
import { CatalogService } from "tddy-client-web/gen/catalog_pb";
import { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import type { DaemonHost } from "tddy-client-web";
import { createSessionPage } from "../support/pages/createSessionPage";
import { byTestId, TEST_IDS } from "../support/testIds";

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

/** The daemon that reaches the derived host — its parent. */
const PARENT_DAEMON = "workstation-1";
/** The SSH config alias the derived host is known by on its parent. */
const BUILDBOX_ALIAS = "buildbox";
/** The derived host's id: its parent, its kind, its alias. */
const BUILDBOX = `${PARENT_DAEMON}/ssh/${BUILDBOX_ALIAS}`;

/** One daemon, and the SSH host it reaches, as the host directory lists them. */
const HOSTS: DaemonHost[] = [
  { instanceId: PARENT_DAEMON, label: "workstation-1 (this daemon)" },
  {
    instanceId: BUILDBOX,
    label: BUILDBOX_ALIAS,
    parent: PARENT_DAEMON,
    target: create(SessionTargetSchema, {
      kind: { case: "ssh", value: { configHost: BUILDBOX_ALIAS } },
    }),
  },
];

/** The session a target start gets when it is admitted. */
const STARTED_SESSION = "without-tmux-1";

/**
 * The refusal n1's target-start probe emits for a tmux run on a target without tmux — the one
 * refusal this form answers with a choice (`#target-tmux-default` 1/2).
 */
const MISSING_TMUX_REFUSAL =
  "tmux is not on the target: its login shell finds no `tmux` on its PATH. Pass " +
  "run_in_tmux = false to run the agent on the target without tmux";

/**
 * A backend seeded with every RPC CreateSessionPane issues, whose target start is refused exactly
 * when it asks to run in tmux — the daemon's contract: an unset `run_in_tmux` defaults to a tmux
 * run on a target, and only an explicit `false` waives it.
 */
function aBackendWhoseTargetHasNoTmux(): InMemoryRpcBackend {
  return aCreateSessionBackend().onUnary(SessionService.method.startSession, (start) => {
    if (start.runInTmux !== false) {
      throw new ConnectError(MISSING_TMUX_REFUSAL, Code.FailedPrecondition);
    }
    return { sessionId: STARTED_SESSION };
  });
}

/** A backend whose target start fails for a reason that has nothing to do with tmux. */
function aBackendRefusingForAnotherReason(): InMemoryRpcBackend {
  return aCreateSessionBackend().onUnary(SessionService.method.startSession, () => {
    throw new ConnectError("the project proj-1 is unknown to this daemon", Code.InvalidArgument);
  });
}

/** Every RPC the pane issues besides the start itself, as the derived-host spec seeds them. */
function aCreateSessionBackend(): InMemoryRpcBackend {
  return anInMemoryRpcBackend()
    .onUnary(SessionService.method.listSessions, () => ({ sessions: [] }))
    .onUnary(CatalogService.method.listAgentModels, () => ({
      models: [{ id: "claude-opus-4-8", label: "Claude Opus 4.8" }],
      defaultModel: "claude-opus-4-8",
    }))
    .onUnary(ProjectService.method.listProjects, () => ({
      projects: [{ projectId: "proj-1", name: "Test Project", mainRepoPath: "/repo" }],
    }))
    .onUnary(CatalogService.method.listAgents, () =>
      withDeclaredSessionTypes({
        agents: [{ id: "claude", label: "Claude", ...servedAgentWire("claude") }],
      }),
    )
    .onUnary(CatalogService.method.listTools, () => ({
      tools: [{ path: "/usr/bin/tddy-coder", label: "tddy-coder" }],
    }))
    .onUnary(CatalogService.method.listSubagents, () => ({ subagents: [] }))
    .onUnary(ProjectService.method.listProjectBranches, () => ({
      branches: ["origin/main"],
      defaultRemote: "origin",
    }));
}

/**
 * A backend whose streamed target start names its task, then is refused exactly when it asks to
 * run in tmux — so the hand-off store holds the missing-tmux ending the Progress tab answers.
 * The requests it received are `recorder`'s.
 */
function aStreamingBackendWhoseTargetHasNoTmux(recorder: { requests: StartSessionRequest[] }): InMemoryRpcBackend {
  return aCreateSessionBackend().implement(SessionService, {
    async *streamStartSession(req: StartSessionRequest) {
      recorder.requests.push(req);
      yield create(StartSessionEventSchema, {
        event: { case: "started", value: { taskId: "start-task-1", daemonInstanceId: PARENT_DAEMON } },
      });
      if (req.runInTmux !== false) {
        throw new ConnectError(MISSING_TMUX_REFUSAL, Code.FailedPrecondition);
      }
      yield create(StartSessionEventSchema, {
        event: { case: "result", value: { sessionId: STARTED_SESSION } },
      });
    },
  });
}

/**
 * The Progress tab's **Start without tmux**, in miniature: once the store holds the start's
 * missing-tmux ending, re-send its request explicitly without tmux (`#start-tab` 8/8).
 */
function AStartWithoutTmuxRetry() {
  const held = useHandedOffStart(PARENT_DAEMON, "start-task-1");
  const retry = useRetryHandedOffStart();
  if (held === null || held.outcome.kind !== "missingTmux") return null;
  return (
    <button
      type="button"
      data-testid="retry-without-tmux"
      onClick={() => void retry(held, { runInTmux: false })}
    >
      Start without tmux
    </button>
  );
}

function mountCreatePane(backend: InMemoryRpcBackend, onCreated: ReturnType<typeof cy.stub>) {
  const client = createClient(SessionService, backend.transport());
  const projectClient = createClient(ProjectService, backend.transport());
  const catalogClient = createClient(CatalogService, backend.transport());
  const sessionFilesClient = createClient(SessionFilesService, backend.transport());
  const worktreeClient = createClient(WorktreeService, backend.transport());
  cy.mountWithClients(
    <>
    <CreateSessionPane
      onHandedOff={cy.stub().as("onHandedOff")}
      client={client}
      projectClient={projectClient}
      catalogClient={catalogClient}
      sessionFilesClient={sessionFilesClient}
      worktreeClient={worktreeClient}
      sessionToken="fake-token"
      onCancel={cy.stub()}
      onCreated={onCreated}
    />
    <AStartWithoutTmuxRetry />
    </>,
    backend,
    { clients: aClientsPortDouble(backend, { daemons: HOSTS }) },
  );
}

/** Put the form on a claude-cli start, fill it for the target buildbox and submit it. */
function submitAClaudeStartOnBuildbox() {
  createSessionPage.switchToClaudeCliSession();
  createSessionPage.selectProject("proj-1");
  createSessionPage.selectHost(BUILDBOX);
  createSessionPage.submit();
}

// ---------------------------------------------------------------------------
// Setup
// ---------------------------------------------------------------------------

beforeEach(() => {
  cy.viewport(1280, 800);
  cy.clearAllSessionStorage();
});

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

it("renders the tmux toggle on for a target start and off for a start on this host", () => {
  // Given a new-session form over one daemon and the SSH host it reaches, on a claude-cli start
  mountCreatePane(aCreateSessionBackend(), cy.stub());
  createSessionPage.switchToClaudeCliSession();
  createSessionPage.selectProject("proj-1");

  // Then — untouched, the toggle reads the daemon's default for each start
  byTestId(TEST_IDS.createSessionTmuxToggle).should("not.be.checked");
  createSessionPage.selectHost(BUILDBOX);
  byTestId(TEST_IDS.createSessionTmuxToggle).should("be.checked");
  createSessionPage.selectHost(PARENT_DAEMON);
  byTestId(TEST_IDS.createSessionTmuxToggle).should("not.be.checked");
});

it("keeps the form with the daemon's reason when the target has none and the start is refused before it has a task", () => {
  // Given a target start whose target has no tmux
  const backend = aBackendWhoseTargetHasNoTmux();
  const onCreated = cy.stub();
  mountCreatePane(backend, onCreated);

  // When the operator starts a session on it without touching the tmux toggle
  submitAClaudeStartOnBuildbox();

  // Then the refusal is the form's error — the Start without tmux choice belongs to a handed-off
  // start's Progress tab, and this start never had a task to hand off
  createSessionPage.error().should("contain.text", "tmux is not on the target");
  createSessionPage.missingTmuxPrompt().should("not.exist");
  cy.wrap(null).should(() => {
    expect(backend.callsTo(SessionService.method.startSession)).to.have.length(1);
    expect(onCreated).to.not.have.been.called;
  });
  cy.get("@onHandedOff").should("not.have.been.called");
});

it("starts the session without tmux when the operator chooses Start without tmux in the Progress tab", () => {
  // Given a handed-off target start the store holds as missing tmux, with its choice on offer
  const recorder: { requests: StartSessionRequest[] } = { requests: [] };
  const backend = aStreamingBackendWhoseTargetHasNoTmux(recorder);
  const onCreated = cy.stub().as("onCreated");
  mountCreatePane(backend, onCreated);
  submitAClaudeStartOnBuildbox();
  cy.get("[data-testid='retry-without-tmux']").should("be.visible");

  // When the operator chooses to start without tmux
  cy.get("[data-testid='retry-without-tmux']").click();

  // Then the same start runs again, explicitly without tmux, and its session is created
  cy.wrap(null).should(() => {
    const starts = recorder.requests.map((start) => ({
      sessionType: start.sessionType,
      runInTmux: start.runInTmux,
      targetKind: start.target?.kind.case,
      sshConfigHost: start.target?.kind.value?.configHost,
    }));
    expect(starts).to.deep.equal([
      { sessionType: "claude-cli", runInTmux: undefined, targetKind: "ssh", sshConfigHost: BUILDBOX_ALIAS },
      { sessionType: "claude-cli", runInTmux: false, targetKind: "ssh", sshConfigHost: BUILDBOX_ALIAS },
    ]);
  });
  cy.get("@onCreated").should("have.been.calledOnceWith", STARTED_SESSION);
});

it("starts nothing more and keeps the form when a handed-off start's retry is never taken", () => {
  // Given a refused target start, refused before it had a task
  const backend = aBackendWhoseTargetHasNoTmux();
  const onCreated = cy.stub();
  mountCreatePane(backend, onCreated);
  submitAClaudeStartOnBuildbox();
  createSessionPage.error().should("contain.text", "tmux is not on the target");

  // Then nothing further was sent, no prompt is offered, and the form is back as filled
  cy.wrap(null).should(() => {
    expect(backend.callsTo(SessionService.method.startSession)).to.have.length(1);
    expect(onCreated).to.not.have.been.called;
  });
  createSessionPage.missingTmuxPrompt().should("not.exist");
  createSessionPage.submitButton().should("be.enabled");
  createSessionPage.hostSelect().should("have.value", BUILDBOX);
});

it("starts without prompting when the operator explicitly turned the toggle off", () => {
  // Given a target start whose operator opted out of tmux
  const backend = aBackendWhoseTargetHasNoTmux();
  const onCreated = cy.stub();
  mountCreatePane(backend, onCreated);
  createSessionPage.switchToClaudeCliSession();
  createSessionPage.selectProject("proj-1");
  createSessionPage.selectHost(BUILDBOX);
  byTestId(TEST_IDS.createSessionTmuxToggle).uncheck();

  // When the start is submitted
  createSessionPage.submit();

  // Then it is admitted with the explicit off, and no prompt ever appeared
  cy.wrap(null).should(() => {
    const starts = backend.callsTo(SessionService.method.startSession);
    expect(starts).to.have.length(1);
    expect(starts[0].runInTmux).to.equal(false);
    expect(starts[0].sessionType).to.equal("claude-cli");
    expect(onCreated).to.have.been.calledOnceWith(STARTED_SESSION);
  });
  createSessionPage.missingTmuxPrompt().should("not.exist");
});

it("shows the refusal without prompting when the start fails for another reason", () => {
  // Given a target start whose daemon refuses it for a reason that is not about tmux
  const backend = aBackendRefusingForAnotherReason();
  const onCreated = cy.stub();
  mountCreatePane(backend, onCreated);

  // When the operator starts a session on the target
  submitAClaudeStartOnBuildbox();

  // Then the daemon's reason is shown as any refusal is, and no prompt is offered
  createSessionPage.error().should("contain.text", "the project proj-1 is unknown to this daemon");
  createSessionPage.missingTmuxPrompt().should("not.exist");
  cy.wrap(null).should(() => {
    expect(onCreated).to.not.have.been.called;
  });
});
