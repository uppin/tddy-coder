/**
 * The hand-off store (`#start-tab` 7/8): once a start has its task, the screen-level store — not the
 * modal or pane that started it — keeps reading its stream to the end, records how it ended, runs the
 * success follow-up, and re-sends the request for a retry.
 *
 * Each start is a script the spec plays: `started`, then whatever the host says next, held at a gate
 * until the spec releases it, so the state in between is settled when it is asserted.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-modal-handoff.md
 */

import React, { useState } from "react";
import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import {
  BranchConflictSchema,
  StartSessionEventSchema,
  type StartSessionEvent,
} from "tddy-client-web/gen/session_pb";
import {
  HandedOffStartsProvider,
  useHandOffStart,
  useHandedOffStart,
  useRetryHandedOffStart,
  type HandOffArgs,
  type HandedOff,
} from "../../src/handedOffStarts";
import type { StartSessionRequestInit } from "../../src/hooks/useSessionAttachments";

const HOST = "workstation-1";
const TASK = "start-task-1";
const RETRY_TASK = "start-task-2";
const REQUEST: StartSessionRequestInit = {
  sessionToken: "tok",
  projectId: "p-tddy",
  daemonInstanceId: HOST,
  sessionType: "claude-cli",
  branchWorktreeIntent: "new_branch_from_base",
  newBranchName: "feat/auth",
  onBranchConflict: "reject",
};

// ---------------------------------------------------------------------------
// The host's side: scripted streams

interface Gate {
  held: Promise<void>;
  release: () => void;
}

function aGate(): Gate {
  let release: () => void = () => undefined;
  const held = new Promise<void>((resolve) => {
    release = resolve;
  });
  return { held, release: () => release() };
}

const started = (taskId: string) =>
  create(StartSessionEventSchema, { event: { case: "started", value: { taskId, daemonInstanceId: HOST } } });
const resultFor = (sessionId: string) =>
  create(StartSessionEventSchema, { event: { case: "result", value: { sessionId } } });
const branchTaken = () =>
  create(StartSessionEventSchema, {
    event: {
      case: "result",
      value: {
        sessionId: "",
        branchConflict: create(BranchConflictSchema, {
          branch: "feat/auth",
          owner: { exists: true, sessionId: "s-7", isActive: true, status: "active" },
          suggestedBranchName: "feat/auth-1",
        }),
      },
    },
  });

/** A host whose every start plays `script(n)` for its n-th request, recording the requests. */
function aHost(script: (attempt: number) => AsyncGenerator<StartSessionEvent>) {
  const requests: StartSessionRequestInit[] = [];
  const startStream = (request: StartSessionRequestInit) => {
    requests.push(request);
    return script(requests.length);
  };
  return { requests, startStream };
}

// ---------------------------------------------------------------------------
// The screen's side: a starter that may unmount, and a reader of the store

/** Hands a start off on click; `onHandedOff` / `onRefused` record what the hand-off resolved to. */
function Starter(props: {
  args: Omit<HandOffArgs, "onStarted">;
  onHandedOff: (h: HandedOff) => void;
  onRefused: (reason: string) => void;
}) {
  const handOff = useHandOffStart();
  return (
    <button
      type="button"
      data-testid="hand-off"
      onClick={() => {
        handOff({ ...props.args, onStarted: () => undefined }).then(props.onHandedOff, (err: unknown) =>
          props.onRefused(ConnectError.from(err).rawMessage),
        );
      }}
    >
      Start
    </button>
  );
}

/** Shows what the store holds for a task, and retries it with an override on click. */
function Reader({ taskId, override }: { taskId: string; override?: Partial<StartSessionRequestInit> }) {
  const handedOff = useHandedOffStart(HOST, taskId);
  const retry = useRetryHandedOffStart();
  if (handedOff === null) return <div data-testid={`held-${taskId}`} data-held="false" />;
  const { outcome } = handedOff;
  return (
    <div
      data-testid={`held-${taskId}`}
      data-held="true"
      data-attachment-spec={handedOff.attachmentProgress["spec.md"] ?? ""}
      data-outcome={outcome.kind}
      data-session={outcome.kind === "succeeded" ? outcome.sessionId : ""}
      data-branch={outcome.kind === "branchConflict" ? outcome.conflict.branch : ""}
      data-owner={outcome.kind === "branchConflict" ? (outcome.conflict.owner?.sessionId ?? "") : ""}
      data-reason={outcome.kind === "missingTmux" || outcome.kind === "failed" ? outcome.reason : ""}
    >
      <button type="button" data-testid={`retry-${taskId}`} onClick={() => void retry(handedOff, override ?? {})}>
        Retry
      </button>
    </div>
  );
}

/** The store, with a starter the spec can unmount, and readers for both tasks. */
function TheStore(props: {
  args: Omit<HandOffArgs, "onStarted">;
  onHandedOff: (h: HandedOff) => void;
  onRefused: (reason: string) => void;
  retryOverride?: Partial<StartSessionRequestInit>;
}) {
  const [starterShown, setStarterShown] = useState(true);
  return (
    <HandedOffStartsProvider>
      {starterShown ? <Starter {...props} /> : null}
      <button type="button" data-testid="close-starter" onClick={() => setStarterShown(false)}>
        Close
      </button>
      <Reader taskId={TASK} override={props.retryOverride} />
      <Reader taskId={RETRY_TASK} />
    </HandedOffStartsProvider>
  );
}

function mountTheStore(
  host: ReturnType<typeof aHost>,
  extra: { onSucceeded?: (sessionId: string) => void; retryOverride?: Partial<StartSessionRequestInit> } = {},
) {
  cy.mount(
    <TheStore
      args={{
        startStream: host.startStream,
        request: REQUEST,
        label: "Claude Code · feat/auth",
        projectId: "p-tddy",
        onSucceeded: extra.onSucceeded,
      }}
      onHandedOff={cy.stub().as("handedOff")}
      onRefused={cy.stub().as("refused")}
      retryOverride={extra.retryOverride}
    />,
  );
}

const held = (taskId: string) => cy.get(`[data-testid='held-${taskId}']`, { timeout: 5000 });

// ---------------------------------------------------------------------------

describe("HandedOffStartsProvider", () => {
  it("keeps reading a handed-off start after the component that started it unmounts", () => {
    // Given a start that has its task and then waits
    const ready = aGate();
    const host = aHost(async function* () {
      yield started(TASK);
      await ready.held;
      yield resultFor("s-1");
    });
    mountTheStore(host);
    cy.get("[data-testid='hand-off']").click();
    held(TASK).should("have.attr", "data-outcome", "running");

    // When the starter is gone and the start then finishes
    cy.get("[data-testid='close-starter']").click();
    cy.wrap(null).then(() => ready.release());

    // Then
    held(TASK).should("have.attr", "data-outcome", "succeeded").and("have.attr", "data-session", "s-1");
  });

  it("resolves the hand-off with the start's task, its request and its label", () => {
    // Given
    const host = aHost(async function* () {
      yield started(TASK);
      await aGate().held;
    });
    mountTheStore(host);

    // When
    cy.get("[data-testid='hand-off']").click();

    // Then
    cy.get("@handedOff")
      .should("have.been.calledOnce")
      .its("firstCall.args.0")
      .then((h: HandedOff) => {
        expect({
          taskId: h.taskId,
          host: h.daemonInstanceId,
          label: h.label,
          projectId: h.projectId,
          branch: h.request.newBranchName,
        }).to.deep.equal({
          taskId: TASK,
          host: HOST,
          label: "Claude Code · feat/auth",
          projectId: "p-tddy",
          branch: "feat/auth",
        });
      });
  });

  it("refuses the hand-off with the host's reason when the start is refused before it has a task", () => {
    // Given
    const host = aHost(async function* () {
      throw new ConnectError("unknown project p-tddy", Code.NotFound);
    });
    mountTheStore(host);

    // When
    cy.get("[data-testid='hand-off']").click();

    // Then
    cy.get("@refused").should("have.been.calledOnceWith", "unknown project p-tddy");
    cy.get("@handedOff").should("not.have.been.called");
  });

  it("records a branch conflict, with the session that owns the branch, as the handed-off start's outcome", () => {
    // Given
    const host = aHost(async function* () {
      yield started(TASK);
      yield branchTaken();
    });
    mountTheStore(host);

    // When
    cy.get("[data-testid='hand-off']").click();

    // Then
    held(TASK)
      .should("have.attr", "data-outcome", "branchConflict")
      .and("have.attr", "data-branch", "feat/auth")
      .and("have.attr", "data-owner", "s-7");
  });

  it("records a missing-tmux refusal as the handed-off start's outcome", () => {
    // Given
    const host = aHost(async function* () {
      yield started(TASK);
      throw new ConnectError("tmux is not installed on devbox", Code.FailedPrecondition);
    });
    mountTheStore(host);

    // When
    cy.get("[data-testid='hand-off']").click();

    // Then
    held(TASK)
      .should("have.attr", "data-outcome", "missingTmux")
      .and("have.attr", "data-reason", "tmux is not installed on devbox");
  });

  it("records any other failure after the task with its reason", () => {
    // Given
    const host = aHost(async function* () {
      yield started(TASK);
      throw new ConnectError("repository not found", Code.FailedPrecondition);
    });
    mountTheStore(host);

    // When
    cy.get("[data-testid='hand-off']").click();

    // Then
    held(TASK).should("have.attr", "data-outcome", "failed").and("have.attr", "data-reason", "repository not found");
  });

  it("runs the success follow-up with the created session id", () => {
    // Given
    const host = aHost(async function* () {
      yield started(TASK);
      yield resultFor("s-1");
    });
    mountTheStore(host, { onSucceeded: cy.stub().as("followUp") });

    // When
    cy.get("[data-testid='hand-off']").click();

    // Then
    cy.get("@followUp").should("have.been.calledOnceWith", "s-1");
  });

  it("keeps the per-attachment materializing progress the host streams after the task", () => {
    // Given a start that reports one attachment 40% materialized, then waits
    const ready = aGate();
    const host = aHost(async function* () {
      yield started(TASK);
      yield create(StartSessionEventSchema, {
        event: {
          case: "attachmentProgress",
          value: { basename: "spec.md", attachmentIndex: 0, attachmentCount: 1, bytesDone: 400n, bytesTotal: 1000n },
        },
      });
      await ready.held;
      yield resultFor("s-1");
    });
    mountTheStore(host);

    // When
    cy.get("[data-testid='hand-off']").click();

    // Then the held start carries it — what its Progress tab renders (`#start-tab` 8/8) — and
    // settling the start keeps it
    held(TASK).should("have.attr", "data-attachment-spec", "40");
    cy.wrap(null).then(() => ready.release());
    held(TASK).should("have.attr", "data-outcome", "succeeded").and("have.attr", "data-attachment-spec", "40");
  });

  it("re-sends the request with the override and holds the retry as a new start", () => {
    // Given a start that found tmux missing, and whose retry succeeds
    const host = aHost(async function* (attempt) {
      if (attempt === 1) {
        yield started(TASK);
        throw new ConnectError("tmux is not installed on devbox", Code.FailedPrecondition);
      }
      yield started(RETRY_TASK);
      yield resultFor("s-2");
    });
    mountTheStore(host, { retryOverride: { runInTmux: false } });
    cy.get("[data-testid='hand-off']").click();
    held(TASK).should("have.attr", "data-outcome", "missingTmux");

    // When
    cy.get(`[data-testid='retry-${TASK}']`).click();

    // Then
    held(RETRY_TASK).should("have.attr", "data-outcome", "succeeded").and("have.attr", "data-session", "s-2");
    cy.wrap(host.requests).should("have.length", 2);
    cy.wrap(host.requests).then((requests) => {
      expect({ runInTmux: requests[1].runInTmux, branch: requests[1].newBranchName }).to.deep.equal({
        runInTmux: false,
        branch: "feat/auth",
      });
    });
  });
});
