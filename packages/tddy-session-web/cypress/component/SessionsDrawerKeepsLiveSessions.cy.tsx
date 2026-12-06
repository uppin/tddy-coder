/**
 * Acceptance: clicking around a project's area of the sessions drawer never loses the sessions
 * that are running — a running child of another orchestrator, or a live session on another host —
 * and the project group's collapse state and **More** fold never filter a live session out.
 *
 * The operator's report this guards: after clicking inside a project's area, the list collapsed to
 * the project's main, the current orchestrator and a **More (N)** of ended sessions — running
 * children of other orchestrators and sessions on other hosts were gone until a page reload.
 *
 * PRD: docs/ft/web/session-drawer.md.
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { SessionEntrySchema, type SessionEntry } from "tddy-client-web/gen/session_pb";
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
import {
  aSessionServiceBackend,
  DAEMON_LOCAL,
  DAEMON_PEER,
  type SessionServiceBackend,
} from "../support/rpc/daemonSessionHostBackend";
import { mountWithRecordingLiveKitRpc } from "../support/rpc/recordingLiveKitRpc";
import { sessionsDrawerPage } from "../support/pages/sessionsDrawerPage";
import { sessionsDrawerProjectGroup, sessionsDrawerProjectGroupHeader } from "../support/testIds";
import { byTestId } from "../support/testIds";

// ---------------------------------------------------------------------------
// World: one project on the selected host, a peer host, and the sessions the
// operator reported on — a main, two orchestrators with running children, ended
// sessions under **More**, and a live session on the peer.
// ---------------------------------------------------------------------------

const HOST_LOCAL = DAEMON_LOCAL;
const HOST_PEER = DAEMON_PEER;
const ALPHA = "proj-alpha";

const LIVEKIT_CONNECT = {
  livekitRoom: "room-keeps-live",
  livekitUrl: "ws://127.0.0.1:7880",
  livekitServerIdentity: "server",
};

/** The project's pinned main: active, home role, and the row `ListProjects.homeSessionId` names. */
const MAIN = {
  sessionId: "11111111-0000-4000-8000-000000000001",
  createdAt: "2026-12-06T09:00:00Z",
  status: "active",
  repoPath: "/home/dev/alpha-main",
  pid: 40001,
  isActive: true,
  projectId: ALPHA,
  daemonInstanceId: HOST_LOCAL.instanceId,
  sessionRole: "project-home",
  pendingElicitation: false,
};

/** The orchestrator the operator was reading — its children must survive any click. */
const ORCH_READING = {
  sessionId: "22222222-0000-4000-8000-000000000002",
  createdAt: "2026-12-06T10:00:00Z",
  status: "active",
  repoPath: "/home/dev/alpha-pr-12",
  pid: 40002,
  isActive: true,
  projectId: ALPHA,
  daemonInstanceId: HOST_LOCAL.instanceId,
  sessionRole: "orchestrator",
  pendingElicitation: false,
};

/** A running child of the orchestrator being read. */
const CHILD_OF_READING = {
  sessionId: "33333333-0000-4000-8000-000000000003",
  createdAt: "2026-12-06T10:05:00Z",
  status: "active",
  repoPath: "/home/dev/alpha-pr-12-step-1",
  pid: 40003,
  isActive: true,
  projectId: ALPHA,
  daemonInstanceId: HOST_LOCAL.instanceId,
  orchestratorSessionId: ORCH_READING.sessionId,
  pendingElicitation: false,
};

/** A second orchestrator on the same project, with a running child of its own. */
const ORCH_OTHER = {
  sessionId: "44444444-0000-4000-8000-000000000004",
  createdAt: "2026-12-06T10:10:00Z",
  status: "active",
  repoPath: "/home/dev/alpha-pr-13",
  pid: 40004,
  isActive: true,
  projectId: ALPHA,
  daemonInstanceId: HOST_LOCAL.instanceId,
  sessionRole: "orchestrator",
  pendingElicitation: false,
};

const CHILD_OF_OTHER = {
  sessionId: "55555555-0000-4000-8000-000000000005",
  createdAt: "2026-12-06T10:15:00Z",
  status: "active",
  repoPath: "/home/dev/alpha-pr-13-step-1",
  pid: 40005,
  isActive: true,
  projectId: ALPHA,
  daemonInstanceId: HOST_LOCAL.instanceId,
  orchestratorSessionId: ORCH_OTHER.sessionId,
  pendingElicitation: false,
};

/** Ended sessions — the rows the report says stayed, folded under **More**. */
const ENDED_ONE = {
  sessionId: "66666666-0000-4000-8000-000000000006",
  createdAt: "2026-12-06T08:00:00Z",
  status: "exited",
  repoPath: "/home/dev/alpha-pr-11",
  pid: 0,
  isActive: false,
  projectId: ALPHA,
  daemonInstanceId: HOST_LOCAL.instanceId,
  pendingElicitation: false,
};

const ENDED_TWO = {
  sessionId: "77777777-0000-4000-8000-000000000007",
  createdAt: "2026-12-06T07:00:00Z",
  status: "exited",
  repoPath: "/home/dev/alpha-pr-10",
  pid: 0,
  isActive: false,
  projectId: ALPHA,
  daemonInstanceId: HOST_LOCAL.instanceId,
  pendingElicitation: false,
};

/** A live session on the peer host — listed by the selected host's fan-out and present in the room. */
const PEER_LIVE = {
  sessionId: "88888888-0000-4000-8000-000000000008",
  createdAt: "2026-12-06T10:20:00Z",
  status: "active",
  repoPath: "/srv/alpha-pr-14",
  pid: 40008,
  isActive: true,
  projectId: ALPHA,
  daemonInstanceId: HOST_PEER.instanceId,
  pendingElicitation: false,
};

const ALL_SESSIONS = [MAIN, ORCH_READING, CHILD_OF_READING, ORCH_OTHER, CHILD_OF_OTHER, ENDED_ONE, ENDED_TWO, PEER_LIVE];

/** Rows the drawer renders for this world: every session but main, which stands as the pinned entry. */
const EXPECTED_ROWS = [ORCH_READING, CHILD_OF_READING, ORCH_OTHER, CHILD_OF_OTHER, ENDED_ONE, ENDED_TWO, PEER_LIVE];

/** The common-room coder identity of a live session on its owning host. */
function coderIdentityFor(session: { sessionId: string; daemonInstanceId: string }): string {
  return `daemon-${session.daemonInstanceId}-${session.sessionId}`;
}

/** The drawer mounted over two hosts and the alpha project, every live session present in the room. */
function aProjectWorld() {
  const backend: SessionServiceBackend = aSessionServiceBackend({
    sessions: ALL_SESSIONS,
    daemons: [HOST_LOCAL, HOST_PEER],
    projectsOverride: [
      {
        projectId: ALPHA,
        name: "alpha",
        gitUrl: "https://github.com/test/alpha.git",
        mainRepoPath: "/home/dev/alpha",
        daemonInstanceId: HOST_LOCAL.instanceId,
        homeSessionId: MAIN.sessionId,
      },
    ],
    connectSession: LIVEKIT_CONNECT,
  });

  const driver = {
    mount() {
      // The room's roster is seeded from the world's listing, as the coders' live processes make it.
      mountWithRecordingLiveKitRpc(
        withSelectedDaemon(
          <SessionsDrawerScreen />,
          [HOST_LOCAL, HOST_PEER],
          ALL_SESSIONS.filter((s) => s.isActive).map(coderIdentityFor),
        ),
        backend,
      );
      return driver;
    },
    group: () => byTestId(sessionsDrawerProjectGroup(ALPHA)),
    groupHeader: () => byTestId(sessionsDrawerProjectGroupHeader(ALPHA)),
    /** Every row of this project's group, in DOM order. */
    groupRows: () =>
      driver.group().find("button[data-testid^='sessions-drawer-item-']:not([data-testid^='sessions-drawer-item-close-']):not([data-testid^='sessions-drawer-item-remove-worktree-'])"),
    row: (sessionId: string) => sessionsDrawerPage.drawerItem(sessionId),
    rowVisible: (sessionId: string) => sessionsDrawerPage.drawerItem(sessionId).should("be.visible"),
    /** The project's **More** fold header, inside the group. */
    moreFold: () => driver.group().find("[data-testid='sessions-drawer-separator-remaining']"),
  };
  return driver;
}

describe("SessionsDrawerKeepsLiveSessions — clicking in a project's area never loses a live session", () => {
  beforeEach(() => {
    cy.viewport(1280, 800); // desktop: session list defaults open
    cy.clearLocalStorage();
    cy.clearAllSessionStorage();
    window.localStorage.setItem("tddy_session_token", "fake-token");
    window.location.hash = "";
  });

  it("selecting a running child keeps every other live row — the other orchestrator's child and the peer host's session", () => {
    // Given — the drawer listing the whole project
    const drawer = aProjectWorld().mount();
    drawer.groupRows().should("have.length", EXPECTED_ROWS.length);

    // When — the operator clicks a running child of the orchestrator they are reading
    drawer.row(CHILD_OF_READING.sessionId).click();

    // Then — every session the drawer listed before the click is still listed
    for (const session of EXPECTED_ROWS) {
      drawer.row(session.sessionId).should("exist");
    }
    drawer.rowVisible(CHILD_OF_OTHER.sessionId);
    drawer.rowVisible(PEER_LIVE.sessionId);
  });

  it("collapsing and re-expanding the project group keeps every live row", () => {
    // Given — the whole project listed, its two ended sessions folded under **More**
    const drawer = aProjectWorld().mount();
    drawer.groupRows().should("have.length", EXPECTED_ROWS.length);
    drawer.moreFold().should("contain", "More (2)");

    // When — the group is collapsed, then expanded again
    drawer.groupHeader().click();
    drawer.row(CHILD_OF_READING.sessionId).should("not.be.visible");
    drawer.groupHeader().click();

    // Then — every session is still listed, live ones visible
    for (const session of EXPECTED_ROWS) {
      drawer.row(session.sessionId).should("exist");
    }
    drawer.rowVisible(CHILD_OF_OTHER.sessionId);
    drawer.rowVisible(PEER_LIVE.sessionId);
  });
});
