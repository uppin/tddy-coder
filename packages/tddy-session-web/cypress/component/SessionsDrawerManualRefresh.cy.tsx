/**
 * Acceptance: the sessions drawer's manual refresh button — a temporary stop-gap while the
 * `WatchSessions` feed has no quiet-stream watchdog (the operator declined the watchdog; fixing
 * the feed itself is separate work, recorded in
 * docs/dev/todo/2026-12-06-drawer-list-has-no-watchdog-for-a-quiet-stream.md).
 *
 * Clicking the button triggers the same repair `SessionManager.refresh()` performs under an open
 * watch — the watch is reopened and its fresh snapshot reconciles the list — while the button
 * shows a spinner and refuses further clicks until the repair has settled.
 */

import React from "react";
import { create, type MessageInitShape } from "@bufbuild/protobuf";
import {
  SessionEntrySchema,
  SessionListEventSchema,
  SessionService,
} from "tddy-client-web/gen/session_pb";
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
import {
  aSessionServiceBackend,
  type SessionServiceBackend,
} from "../support/rpc/daemonSessionHostBackend";
import { mountWithRpc } from "../support/rpc/inMemory";
import { sessionsDrawerPage } from "../support/pages/sessionsDrawerPage";

// ---------------------------------------------------------------------------
// World: a drawer whose `WatchSessions` feed has gone quiet
// ---------------------------------------------------------------------------

/** A message init for one `SessionEntry` fixture. */
type SessionInit = MessageInitShape<typeof SessionEntrySchema>;

/** A running session the quiet feed already delivered. */
const RUNNING = {
  sessionId: "aaaaaaa1-0000-4000-8000-000000000001",
  createdAt: "2026-12-06T09:00:00Z",
  status: "active",
  repoPath: "/home/dev/alpha-main",
  pid: 41001,
  isActive: true,
  daemonInstanceId: "",
  pendingElicitation: false,
};

/** A session another orchestrator started after the feed went quiet — visible only to a fresh watch. */
const STARTED_ELSEWHERE = {
  sessionId: "bbbbbbb2-0000-4000-8000-000000000002",
  createdAt: "2026-12-06T11:00:00Z",
  status: "active",
  repoPath: "/home/dev/alpha-pr-12",
  pid: 41002,
  isActive: true,
  daemonInstanceId: "",
  pendingElicitation: false,
};

const snapshotEvent = (sessions: SessionInit[]) =>
  create(SessionListEventSchema, {
    event: { case: "snapshot", value: { sessions: sessions.map((s) => create(SessionEntrySchema, s)) } },
  });

/**
 * A drawer over a host whose `WatchSessions` feed has gone quiet: the watch opened once, delivered
 * its snapshot, and now delivers nothing — the shape a stalled stream leaves. `hostAnswer` is what
 * the host would say to a fresh watch; `holdsNextSnapshot` keeps a reopened watch's snapshot in
 * flight so a test can observe the repair mid-run.
 *
 * The world's state changes are driver methods that enqueue on Cypress's command queue (a bare
 * synchronous assignment would run before the queued mount has opened the watch — the feed would
 * not be quiet, and the hold would arm the *first* watch rather than the reopened one).
 */
function aQuietWatchWorld() {
  const world = {
    hostAnswer: [RUNNING] as SessionInit[],
    watchOpens: 0,
    holdNextSnapshot: false,
    releaseSnapshot: () => {},
  };
  const watchSessions = async function* (_req: unknown, context: { signal: AbortSignal }) {
    world.watchOpens += 1;
    if (world.holdNextSnapshot) {
      world.holdNextSnapshot = false;
      await new Promise<void>((resolve) => (world.releaseSnapshot = resolve));
    }
    yield snapshotEvent(world.hostAnswer);
    // The feed then goes quiet: nothing more until the watch is closed from the client side.
    await new Promise<void>((resolve) =>
      context.signal.addEventListener("abort", () => resolve(), { once: true }),
    );
  };
  const backend: SessionServiceBackend = aSessionServiceBackend({}).implement(SessionService, {
    watchSessions,
  });
  // `aSessionServiceBackend` already registered `SessionService` once, and the testkit's
  // unary-backed-stream detection reads that first registration — so the same generator is also
  // registered as the method entry that detection checks first, or the held-open unary-backed
  // watch (re-listing every 300 ms) would serve instead and the feed would never go quiet.
  (backend as unknown as { onUnary(method: unknown, handler: unknown): void }).onUnary(
    SessionService.method.watchSessions,
    watchSessions,
  );

  const driver = {
    mount() {
      mountWithRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
      sessionsDrawerPage.drawerItem(RUNNING.sessionId).should("exist");
      // The one open watch delivered its snapshot; the feed is now quiet.
      cy.wrap(world).its("watchOpens").should("equal", 1);
      return driver;
    },
    /** The host's answer changes behind the quiet feed — a session started elsewhere. */
    hostAnswers(answer: SessionInit[]) {
      cy.wrap(world).then(() => {
        world.hostAnswer = answer;
      });
      return driver;
    },
    /** The next reopened watch keeps its fresh snapshot in flight until `releaseHeldSnapshot`. */
    holdsNextSnapshot() {
      cy.wrap(world).then(() => {
        world.holdNextSnapshot = true;
      });
      return driver;
    },
    releaseHeldSnapshot() {
      cy.wrap(world).then(() => world.releaseSnapshot());
      return driver;
    },
    /** The drawer's manual refresh button, beneath the session list. */
    refreshButton: () => sessionsDrawerPage.drawerRefreshBtn(),
    /** The quiet feed's watch was opened again — the repair ran. */
    expectWatchReopened() {
      cy.wrap(world).its("watchOpens").should("equal", 2);
      return driver;
    },
  };
  return driver;
}

beforeEach(() => {
  cy.viewport(1280, 800); // desktop: the session list defaults open
  cy.clearLocalStorage();
  cy.clearAllSessionStorage();
  window.localStorage.setItem("tddy_session_token", "fake-token");
  window.location.hash = "";
});

describe("the sessions drawer's manual refresh button", () => {
  it("reopens the watch and its fresh snapshot reconciles the list", () => {
    // Given — a quiet feed over a list that no longer matches the host's answer: a session
    // started elsewhere after the feed went quiet is not listed
    const drawer = aQuietWatchWorld().mount();
    drawer.hostAnswers([RUNNING, STARTED_ELSEWHERE]);
    sessionsDrawerPage.drawerItem(STARTED_ELSEWHERE.sessionId).should("not.exist");

    // When — the operator asks for the repair with the refresh button
    drawer.refreshButton().click();

    // Then — the watch was reopened and the fresh snapshot is the list
    drawer.expectWatchReopened();
    sessionsDrawerPage.drawerItem(STARTED_ELSEWHERE.sessionId).should("exist");
    sessionsDrawerPage.drawerItem(RUNNING.sessionId).should("exist");
  });

  it("shows its spinner and disables itself while the repair runs", () => {
    // Given — a quiet feed whose reopened watch keeps its fresh snapshot in flight
    const drawer = aQuietWatchWorld().mount();
    drawer.hostAnswers([RUNNING, STARTED_ELSEWHERE]);
    drawer.holdsNextSnapshot();

    // When — the operator asks for the repair
    drawer.refreshButton().click();

    // Then — the repair is in flight: the spinner shows and the button waits with it
    sessionsDrawerPage.expectRefreshInFlight();

    // When — the host's fresh snapshot arrives
    drawer.releaseHeldSnapshot();

    // Then — the repair has settled: no spinner, and the button answers again
    sessionsDrawerPage.expectRefreshIdle();
  });
});
