/**
 * Acceptance tests: while a session with attachments is being created, the host reports what it is
 * doing; once the start is handed off (`#start-tab` 8/8) its Progress tab renders the per-attachment
 * materializing progress the hand-off store holds, and the form keeps only the staging progress.
 *
 * Progress comes from `StreamStartSession` — the host is the only party that knows how far
 * materialization has got, especially when the bytes are being fetched from another host. The stream
 * ends with exactly one terminal result, which is what creates the session.
 *
 * Mid-stream state is asserted on `data-attachment-percent` rather than rendered text, and the stub
 * generator is held at a gate so the value is exact rather than whatever the race settled on — the
 * same technique as `TerminalFileUploadProgressFooter.cy.tsx`.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-08-01-session-attach-ui.md
 */

import { aClientsPortDouble } from "tddy-client-web/testkit";
import React from "react";
import { servedAgentWire, withDeclaredSessionTypes } from "../support/servedAgents";
import { CatalogService } from "tddy-client-web/gen/catalog_pb";
import { ProjectService } from "tddy-client-web/gen/project_pb";
import { createClient, ConnectError, Code } from "@connectrpc/connect";
import { create } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { CreateSessionPane } from "../../src/CreateSessionPane";
import { useHandedOffStart } from "../../src/handedOffStarts";
import {
  SessionService,
  StartPhase_Boundary,
  StartPhase_Step,
  StartSessionEventSchema,
  type StartSessionRequest,
} from "tddy-client-web/gen/session_pb";
import { SessionFilesService } from "tddy-client-web/gen/session_files_pb";
import { WorktreeService } from "tddy-client-web/gen/worktree_pb";
import type { DaemonHost } from "tddy-client-web";
import { createSessionPage } from "../support/pages/createSessionPage";

const LOCAL_HOST = "workstation-1";
const DAEMON_HOSTS: DaemonHost[] = [
  { instanceId: LOCAL_HOST, label: "workstation-1 (this daemon)" },
];

/**
 * The Agent select's option value. Qualified by the host that offers the agent while the common room
 * advertises daemons — this fixture advertises them, so the bare id names no option.
 */
const CLAUDE_OPTION = `claude@${LOCAL_HOST}`;

function aFilePick(fileName: string, contents: string): Cypress.FileReferenceObject {
  return { contents: Cypress.Buffer.from(contents), fileName, mimeType: "text/plain" };
}

/** Every RPC the form issues besides the session start itself. */
function aBaselineBackend(): InMemoryRpcBackend {
  return anInMemoryRpcBackend()
    .onUnary(SessionService.method.listSessions, () => ({ sessions: [] }))
    .onUnary(CatalogService.method.listAgentModels, () => ({
      models: [{ id: "claude-opus-4-8", label: "Claude Opus 4.8" }],
      defaultModel: "claude-opus-4-8",
    }))
    .onUnary(ProjectService.method.listProjects, () => ({
      projects: [{ projectId: "proj-1", name: "Test Project", mainRepoPath: "/repo" }],
    }))
    .onUnary(CatalogService.method.listAgents, () => withDeclaredSessionTypes({
      agents: [{ id: "claude", label: "Claude", ...servedAgentWire("claude"), }],
    }))
    .onUnary(CatalogService.method.listTools, () => ({
      tools: [{ path: "/usr/bin/tddy-coder", label: "tddy-coder" }],
    }))
    .onUnary(CatalogService.method.listSubagents, () => ({ subagents: [] }))
    .onUnary(ProjectService.method.listProjectBranches, () => ({
      branches: ["origin/main"],
      defaultRemote: "origin",
    }))
    .onUnary(SessionFilesService.method.uploadStagedAttachmentChunk, (req) => ({
      entry: req.last
        ? {
            daemonInstanceId: LOCAL_HOST,
            stagingId: req.stagingId,
            fileName: req.fileName,
            hostPath: `/srv/staging/${req.stagingId}/${req.fileName}`,
            sizeBytes: 0n,
            stagedAtMs: 0n,
          }
        : undefined,
    }));
}

interface HeldStream {
  backend: InMemoryRpcBackend;
  opens: { count: number };
  releaseResult: () => void;
}

/**
 * A backend whose start stream emits one half-done progress event for `basename`, then **holds** —
 * so the form's mid-flight rendering is a settled, exact state — and finishes on `releaseResult()`.
 */
function aBackendHoldingProgressAt(basename: string, percentDone: number): HeldStream {
  const opens = { count: 0 };
  let release: () => void = () => undefined;
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  const backend = aBaselineBackend().implement(SessionService, {
    async *streamStartSession(req: StartSessionRequest) {
      opens.count += 1;
      const total = 1000n;
      yield create(StartSessionEventSchema, {
        event: { case: "started", value: { taskId: "start-task-1", daemonInstanceId: LOCAL_HOST } },
      });
      yield create(StartSessionEventSchema, {
        event: {
          case: "attachmentProgress",
          value: {
            basename,
            attachmentIndex: 0,
            attachmentCount: req.attachments.length,
            bytesDone: (BigInt(percentDone) * total) / 100n,
            bytesTotal: total,
          },
        },
      });
      await held;
      yield create(StartSessionEventSchema, {
        event: { case: "result", value: { sessionId: "progress-1" } },
      });
    },
  });
  return { backend, opens, releaseResult: () => release() };
}

/** What the handed-off start's Progress tab reads: the materializing percent held for `spec.md`. */
function AHeldAttachmentProgress() {
  const held = useHandedOffStart(LOCAL_HOST, "start-task-1");
  const percent = held?.attachmentProgress["spec.md"];
  return (
    <div
      data-testid="held-attachment-progress"
      data-attachment-percent={percent === undefined ? "" : String(percent)}
    />
  );
}

function mountCreatePane(backend: InMemoryRpcBackend) {
  const client = createClient(SessionService, backend.transport());
  const projectClient = createClient(ProjectService, backend.transport());
  const catalogClient = createClient(CatalogService, backend.transport());
  // The same host over the same wire, under the service that now serves the worktree RPCs.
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
        onCreated={cy.stub().as("onCreated")}
      />
    <AHeldAttachmentProgress />
    </>,
    anInMemoryRpcBackend(), { clients: aClientsPortDouble(anInMemoryRpcBackend(), { daemons: DAEMON_HOSTS }) },
  );
}

function submitWithOneAttachment() {
  createSessionPage.selectProject("proj-1");
  createSessionPage.selectAgent(CLAUDE_OPTION);
  createSessionPage.pickFiles([aFilePick("spec.md", "# spec body")]);
  createSessionPage.submit();
}

beforeEach(() => {
  cy.viewport(1280, 900);
  cy.clearAllSessionStorage();
});

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

it("renders the host's reported progress on the attachment's own row", () => {
  // Given a host that reports one attachment 40% materialized, then holds
  const { backend, opens, releaseResult } = aBackendHoldingProgressAt("spec.md", 40);
  mountCreatePane(backend);

  // When the session is created
  submitWithOneAttachment();

  // Then the handed-off start holds exactly the reported percentage while the stream is still
  // open — what its Progress tab renders (`#start-tab` 8/8)
  cy.wrap(opens).its("count").should("equal", 1);
  cy.get("[data-testid='held-attachment-progress']").should("have.attr", "data-attachment-percent", "40");

  // And the session is created once the host reports its result
  cy.then(() => releaseResult());
  cy.get("@onCreated").should("have.been.calledWith", "progress-1");
});

it("keeps Create disabled while the host is still materializing", () => {
  // Given a host that has reported progress but not finished
  const { backend, opens, releaseResult } = aBackendHoldingProgressAt("spec.md", 40);
  mountCreatePane(backend);

  // When the session is created
  submitWithOneAttachment();
  cy.wrap(opens).its("count").should("equal", 1);

  // Then Create cannot be pressed again mid-flight
  createSessionPage.submitButton().should("be.disabled");

  // And it is the terminal result, not the first progress event, that completes the creation
  cy.get("@onCreated").should("not.have.been.called");
  cy.then(() => releaseResult());
  cy.get("@onCreated").should("have.been.calledWith", "progress-1");
});

it("surfaces a failed materialization as a creation error and creates no session", () => {
  // Given a host that reports progress and then fails the stream
  const backend = aBaselineBackend().implement(SessionService, {
    async *streamStartSession(req: StartSessionRequest) {
      yield create(StartSessionEventSchema, {
        event: {
          case: "attachmentProgress",
          value: {
            basename: "spec.md",
            attachmentIndex: 0,
            attachmentCount: req.attachments.length,
            bytesDone: 0n,
            bytesTotal: 1000n,
          },
        },
      });
      throw new ConnectError("an attachment with this name already exists", Code.FailedPrecondition);
    },
  });
  mountCreatePane(backend);

  // When the session is created
  submitWithOneAttachment();

  // Then the failure is shown and nothing was created — a stream error is a failed creation, not
  // merely an interrupted progress bar
  createSessionPage
    .error()
    .should("contain.text", "an attachment with this name already exists");
  cy.get("@onCreated").should("not.have.been.called");
  createSessionPage.submitButton().should("not.be.disabled");
});

function aGate(): { held: Promise<void>; release: () => void } {
  let release: () => void = () => undefined;
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  return { held, release: () => release() };
}

it("starts a session with nothing attached over the streaming RPC and hands it off", () => {
  // Given a host whose start names its task, reports the worktree step, holds, then yields the result
  const gate = aGate();
  const backend = aBaselineBackend().implement(SessionService, {
    async *streamStartSession() {
      yield create(StartSessionEventSchema, {
        event: { case: "started", value: { taskId: "start-task-1", daemonInstanceId: LOCAL_HOST } },
      });
      yield create(StartSessionEventSchema, {
        event: {
          case: "phase",
          value: { step: StartPhase_Step.WORKTREE, boundary: StartPhase_Boundary.BEGIN },
        },
      });
      await gate.held;
      yield create(StartSessionEventSchema, {
        event: { case: "result", value: { sessionId: "streamed-1" } },
      });
    },
  });
  mountCreatePane(backend);

  // When the session is created without attaching anything
  createSessionPage.selectProject("proj-1");
  createSessionPage.selectAgent(CLAUDE_OPTION);
  createSessionPage.submit();

  // Then the start is handed off and the pane names no step of its own — the step lives in the
  // start's Progress tab — and releasing the host creates the session
  cy.get("@onHandedOff").should("have.been.calledOnce");
  createSessionPage.startStep("worktree").should("not.exist");
  cy.then(() => gate.release());
  cy.get("@onCreated").should("have.been.calledWith", "streamed-1");
});
