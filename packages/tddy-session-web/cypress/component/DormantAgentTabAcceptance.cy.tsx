/**
 * Cypress component acceptance: a stopped session's Agent tab shows what the agent last printed,
 * greyed and read-only, under a toast that offers Resume — and Resume turns it live in place.
 *
 * PRD: docs/ft/web/session-terminal-tabs.md (`#session-tabs 6/7`)
 *
 * The daemon is in memory: `GetTerminalHistory` serves the recorded output, `ResumeSession` succeeds
 * or fails per test, and `ListSessions` keeps reporting the session stopped — so a view that goes
 * live after Resume can only have done so from the resume itself, not from a session-list refresh.
 */

import React from "react";
import { Code, ConnectError } from "@connectrpc/connect";
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
import { mountWithRpc } from "../support/rpc/inMemory";
import {
  aSessionServiceBackend,
  type SessionServiceBackend,
} from "../support/rpc/daemonSessionHostBackend";
import { sessionsDrawerPage } from "../support/pages/sessionsDrawerPage";
import { sessionTerminalTabsPage as tabs } from "../support/pages/sessionTerminalTabsPage";
import { sessionActivitiesPage } from "../support/pages/sessionActivitiesPage";
import { dormantAgentTabPage } from "../support/pages/dormantAgentTabPage";
import { agentChatPage } from "../support/pages/agentChatPage";
import { replayAgentText } from "../support/rpc/acpReplay";
import { byTestId, TEST_IDS } from "../support/testIds";
import { create } from "@bufbuild/protobuf";
import {
  ResumeSessionEventSchema,
  ResumeSessionResponseSchema,
  StartPhase_Boundary,
  StartPhase_Step,
  StartPhaseSchema,
  type ResumeSessionEvent,
} from "tddy-client-web/gen/session_pb";

const STOPPED = {
  sessionId: "stopped-agent-aaaaaaaa-0000-0000-0000-000000000001",
  createdAt: "2026-11-02T09:00:00Z",
  status: "exited",
  repoPath: "/home/dev/finished-work",
  pid: 0,
  isActive: false,
  projectId: "proj-stopped-agent-1",
  daemonInstanceId: "local",
  sessionType: "claude-cli",
  pendingElicitation: false,
};

const RECORDED_OUTPUT = new TextEncoder().encode("Rewrote the tokenizer.\r\n$ ");

const { terminal: dormantTerminal, toast, toastResume, toastError, toastProgressStep } = dormantAgentTabPage;

/** A streamed resume's phase event. */
function aResumePhase(step: StartPhase_Step, boundary: StartPhase_Boundary): ResumeSessionEvent {
  return create(ResumeSessionEventSchema, {
    event: { case: "phase", value: create(StartPhaseSchema, { step, boundary }) },
  });
}

/** A streamed resume's result for `sessionId`. */
function aResumeResult(sessionId: string): ResumeSessionEvent {
  return create(ResumeSessionEventSchema, {
    event: { case: "result", value: create(ResumeSessionResponseSchema, { sessionId }) },
  });
}

/**
 * A daemon serving the stopped session: `history` decides whether its agent terminal was recorded,
 * `resume` what `ResumeSession` does, and `transcript` whether it has a replayable ACP transcript.
 */
function aStoppedSessionBackend({
  history = "recorded",
  resume = "succeeds",
  transcript = false,
  streamedResume,
}: {
  history?: "recorded" | "none";
  resume?: "succeeds" | "fails";
  transcript?: boolean;
  /** What `StreamResumeSession` streams; absent, it answers with the unary resume's result. */
  streamedResume?: (sessionId: string) => AsyncIterable<ResumeSessionEvent>;
} = {}) {
  const resumes: string[] = [];
  const backend = aSessionServiceBackend({
    sessions: [STOPPED],
    acpReplay: transcript
      ? { counts: [1], snapshot: [replayAgentText("Rewrote the tokenizer.", 1_000)] }
      : undefined,
    connectSession: () => ({ livekitRoom: "", livekitUrl: "", livekitServerIdentity: "" }),
    terminalHistory:
      history === "recorded"
        ? [{ data: RECORDED_OUTPUT, startOffset: 0n, endOffset: BigInt(RECORDED_OUTPUT.length), atOldest: true, atEnd: true }]
        : undefined,
    terminalHistoryNotFound: history === "none",
    resumeSession: (sessionId) => {
      resumes.push(sessionId);
      if (resume === "fails") {
        throw new ConnectError("the daemon refused the resume", Code.FailedPrecondition);
      }
      return { sessionId, livekitRoom: "", livekitUrl: "", livekitServerIdentity: "" };
    },
    streamResumeSession: streamedResume,
  });
  return { backend, resumes };
}

function selectTheStoppedSession(backend: SessionServiceBackend) {
  mountWithRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  sessionsDrawerPage.selectEndedSession(STOPPED.sessionId);
}

describe("A stopped session's Agent tab", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
    cy.clearLocalStorage();
    cy.clearAllSessionStorage();
    window.localStorage.setItem("tddy_session_token", "fake-token");
  });

  it("a stopped session's Agent tab shows its recorded output in the history colour scheme", () => {
    // Given
    const { backend } = aStoppedSessionBackend();

    // When
    selectTheStoppedSession(backend);

    // Then
    dormantTerminal().should("have.attr", "data-color-scheme", "history");
    dormantTerminal().within(() => {
      byTestId(TEST_IDS.terminalBufferText, { timeout: 20000 }).should("contain.text", "Rewrote the tokenizer.");
    });
    cy.wrap(backend).should((b: SessionServiceBackend) => {
      expect(b.getTerminalHistoryCalls.map((c) => [c.sessionId, c.terminalId])).to.deep.include([
        STOPPED.sessionId,
        "main",
      ]);
    });
  });

  it("typing into a stopped session's Agent tab sends no input", () => {
    // Given
    const { backend } = aStoppedSessionBackend();
    selectTheStoppedSession(backend);
    dormantTerminal().should("exist");

    // When
    dormantTerminal().click().type("ls{enter}");

    // Then
    cy.wrap(backend).should((b: SessionServiceBackend) => {
      expect(b.sentTerminalInput).to.deep.equal([]);
    });
  });

  it("a toast says the session is not running and offers Resume", () => {
    // Given / When
    const { backend } = aStoppedSessionBackend();
    selectTheStoppedSession(backend);

    // Then
    toast().should("be.visible").and("contain.text", "This session is not running");
    toastResume().should("be.visible").and("contain.text", "Resume");
  });

  it("Resume from the toast goes live in the Agent tab without waiting for a session refresh", () => {
    // Given a stopped session whose listing will keep saying it is stopped
    const { backend, resumes } = aStoppedSessionBackend();
    selectTheStoppedSession(backend);

    // When
    toastResume().click();

    // Then it was resumed once, and the Agent tab holds the live terminal
    cy.wrap(resumes).should("deep.equal", [STOPPED.sessionId]);
    dormantTerminal().should("not.exist");
    toast().should("not.exist");
    tabs.paneTerminal("main").should("exist");
  });

  it("a bash tab opened before Resume is the same terminal after it", () => {
    // Given a stopped session with a bash tab opened while it was stopped
    const { backend } = aStoppedSessionBackend();
    selectTheStoppedSession(backend);
    tabs.newTab().click();
    tabs.newTabOption("bash").click();
    tabs.tab("bash-1").should("exist");

    // When
    tabs.agentTab().click();
    toastResume().click();

    // Then the tab is still there and no second terminal was started for it
    dormantTerminal().should("not.exist");
    tabs.tab("bash-1").should("exist");
    cy.wrap(backend).should((b: SessionServiceBackend) => {
      expect(b.startTerminalSessionIds).to.deep.equal([STOPPED.sessionId]);
    });
  });

  it("a failed Resume shows its error in the toast and keeps the greyed view", () => {
    // Given a daemon that refuses the resume
    const { backend } = aStoppedSessionBackend({ resume: "fails" });
    selectTheStoppedSession(backend);

    // When
    toastResume().click();

    // Then
    toastError().should("contain.text", "the daemon refused the resume");
    dormantTerminal().should("have.attr", "data-color-scheme", "history");
  });

  it("a stopped session with no recorded output says so", () => {
    // Given a session whose agent terminal was never recorded
    const { backend } = aStoppedSessionBackend({ history: "none" });

    // When
    selectTheStoppedSession(backend);

    // Then
    dormantAgentTabPage.empty().should("contain.text", "No recorded output");
    toast().should("be.visible");
  });

  it("a stopped session's recorded transcript is in the inspector's Activity tab", () => {
    // Given a stopped session whose agent recorded a transcript, and whose Agent tab shows its output
    const { backend } = aStoppedSessionBackend({ transcript: true });
    selectTheStoppedSession(backend);
    dormantTerminal().should("exist");

    // When the operator opens the inspector's Activity tab
    sessionsDrawerPage.inspectorToggle().click();
    sessionsDrawerPage.inspectorActivityTab().click();

    // Then the transcript is there, and the Agent tab still shows the greyed recorded output
    sessionActivitiesPage.pane().should("exist");
    agentChatPage.chatMessage(0).should("have.text", "Rewrote the tokenizer.");
    dormantTerminal().should("have.attr", "data-color-scheme", "history");
  });
});

describe("A stopped session's Resume toast while the resume runs (#live-truth 2/5)", () => {
  beforeEach(() => {
    cy.viewport(1280, 800);
    cy.clearLocalStorage();
    cy.clearAllSessionStorage();
    window.localStorage.setItem("tddy_session_token", "fake-token");
  });

  it("lists the resume's steps as the daemon reports them", () => {
    // Given a resume that re-attached and now places the session's files, until the spec lets it on
    let letItFinish: () => void = () => {};
    const placing = new Promise<void>((resolve) => {
      letItFinish = resolve;
    });
    const { backend } = aStoppedSessionBackend({
      streamedResume: async function* (sessionId) {
        yield aResumePhase(StartPhase_Step.REATTACH, StartPhase_Boundary.BEGIN);
        yield aResumePhase(StartPhase_Step.REATTACH, StartPhase_Boundary.END);
        yield aResumePhase(StartPhase_Step.SESSION_FILES, StartPhase_Boundary.BEGIN);
        await placing;
        yield aResumePhase(StartPhase_Step.SESSION_FILES, StartPhase_Boundary.END);
        yield aResumeResult(sessionId);
      },
    });
    selectTheStoppedSession(backend);

    // When Resume is pressed in the toast
    toastResume().click();

    // Then the toast lists the re-attach done and the files being placed
    toast().within(() => {
      toastProgressStep("Re-attaching the tmux session").should("have.attr", "data-state", "done");
      toastProgressStep("Placing the session's files").should("have.attr", "data-state", "running");
    });
    cy.then(() => letItFinish());
  });

  it("keeps the failure, and the step it failed in, after a streamed resume fails", () => {
    // Given a resume that fails while re-attaching
    const { backend } = aStoppedSessionBackend({
      streamedResume: async function* () {
        yield aResumePhase(StartPhase_Step.REATTACH, StartPhase_Boundary.BEGIN);
        throw new ConnectError("the target cannot be reached", Code.Unavailable);
      },
    });
    selectTheStoppedSession(backend);

    // When Resume is pressed in the toast
    toastResume().click();

    // Then the toast says why, next to the step that was running
    toastError().should("contain.text", "the target cannot be reached");
    toast().within(() => {
      toastProgressStep("Re-attaching the tmux session").should("have.attr", "data-state", "running");
    });
  });
});
