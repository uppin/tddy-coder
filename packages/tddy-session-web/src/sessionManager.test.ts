/**
 * Unit tests for the `SessionManager` store: merging the selected host's fetched sessions with live
 * cross-host participants, refresh, optimistic entries, and change notifications.
 *
 * Changeset: `show-active-sessions-across-hosts`
 */

import { describe, it, expect } from "bun:test";
import { create, type MessageInitShape } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import {
  SessionEntrySchema,
  SessionListEventSchema,
  SessionStartEntrySchema,
  SessionStartState,
  type SessionEntry,
  type SessionListEvent,
  type SessionStartEntry,
} from "tddy-client-web/gen/session_pb";
import { SessionManager } from "./sessionManager";
import type { SessionStart } from "./sessionStarts";

const SELECTED = "workstation-1";
const OTHER = "server-2";
const SID_ON_SELECTED = "aaaaaaaa-0000-4000-8000-000000000001";
const SID_ON_OTHER = "bbbbbbbb-0000-4000-8000-000000000002";

function aSession(overrides: Omit<MessageInitShape<typeof SessionEntrySchema>, "$typeName">): SessionEntry {
  return create(SessionEntrySchema, { sessionId: "sess", daemonInstanceId: "", ...overrides });
}

function managerFor(fetched: SessionEntry[]) {
  const manager = new SessionManager();
  manager.setSelectedInstanceId(SELECTED);
  manager.setFetcher(async () => fetched);
  return manager;
}

/** A selected host whose pulls fail while `failing` is set, and answer one session otherwise. */
function aFlakyHost() {
  const host = { failing: false, manager: new SessionManager() };
  host.manager.setSelectedInstanceId(SELECTED);
  host.manager.setFetcher(async () => {
    if (host.failing) throw new Error("daemon is restarting");
    return [aSession({ sessionId: SID_ON_SELECTED, daemonInstanceId: SELECTED })];
  });
  return host;
}

describe("SessionManager", () => {
  it("lists the selected host's sessions once a fetcher is set", async () => {
    const manager = managerFor([aSession({ sessionId: SID_ON_SELECTED, daemonInstanceId: SELECTED })]);
    await Promise.resolve(); // let the fetch settle
    expect(manager.sessions.map((s) => s.sessionId)).toEqual([SID_ON_SELECTED]);
  });

  it("adds a live cross-host session from participants that the selected host never returned", async () => {
    const manager = managerFor([aSession({ sessionId: SID_ON_SELECTED, daemonInstanceId: SELECTED })]);
    await Promise.resolve();
    manager.setActiveParticipants([{ sessionId: SID_ON_OTHER, owningInstanceId: OTHER }]);

    const byId = new Map(manager.sessions.map((s) => [s.sessionId, s]));
    expect(byId.has(SID_ON_SELECTED)).toBe(true);
    expect(byId.get(SID_ON_OTHER)?.daemonInstanceId).toBe(OTHER);
    expect(byId.get(SID_ON_OTHER)?.isActive).toBe(true);
  });

  it("notifies subscribers when the list changes", () => {
    const manager = new SessionManager();
    manager.setSelectedInstanceId(SELECTED);
    let notifications = 0;
    manager.subscribe(() => {
      notifications += 1;
    });
    manager.setActiveParticipants([{ sessionId: SID_ON_OTHER, owningInstanceId: OTHER }]);
    expect(notifications).toBe(1);
    expect(manager.sessions.map((s) => s.sessionId)).toEqual([SID_ON_OTHER]);
  });

  it("re-pulls the selected host's sessions on refresh()", async () => {
    let current: SessionEntry[] = [];
    const manager = new SessionManager();
    manager.setSelectedInstanceId(SELECTED);
    manager.setFetcher(async () => current);
    await Promise.resolve();
    expect(manager.sessions).toHaveLength(0);

    current = [aSession({ sessionId: SID_ON_SELECTED, daemonInstanceId: SELECTED })];
    manager.refresh();
    await Promise.resolve();
    expect(manager.sessions.map((s) => s.sessionId)).toEqual([SID_ON_SELECTED]);
  });

  it("keeps an optimistic session until a refresh, without duplicating a fetched one", async () => {
    const manager = managerFor([]);
    await Promise.resolve();
    manager.addOptimisticSession(aSession({ sessionId: SID_ON_SELECTED, daemonInstanceId: SELECTED }));
    expect(manager.sessions.map((s) => s.sessionId)).toEqual([SID_ON_SELECTED]);

    manager.addOptimisticSession(aSession({ sessionId: SID_ON_SELECTED, daemonInstanceId: SELECTED }));
    expect(manager.sessions).toHaveLength(1); // de-duplicated
  });

  it("keeps the last good list and says why when a later pull fails", async () => {
    // Given a host whose first pull answered
    const host = aFlakyHost();
    await host.manager.refresh();

    // When the next pull fails
    host.failing = true;
    await host.manager.refresh();

    // Then
    expect(host.manager.loadError).toBe("daemon is restarting");
    expect(host.manager.sessions.map((s) => s.sessionId)).toEqual([SID_ON_SELECTED]);
  });

  it("clears the load error once a later pull succeeds", async () => {
    // Given a host whose last pull failed
    const host = aFlakyHost();
    host.failing = true;
    await host.manager.refresh();
    expect(host.manager.loadError).toBe("daemon is restarting");

    // When the next pull answers
    host.failing = false;
    await host.manager.refresh();

    // Then
    expect(host.manager.loadError).toBeNull();
  });

  it("says why there is no list when no fetcher can reach the host", () => {
    const manager = new SessionManager();
    manager.setFetcher(null, "Not connected to server-2");
    expect(manager.loadError).toBe("Not connected to server-2");
  });

  it("keeps the newer list when an older, slower pull answers after it", async () => {
    // Given two pulls in flight, the first slower than the second (the host waits on its peers)
    const answers: Array<(sessions: SessionEntry[]) => void> = [];
    const manager = new SessionManager();
    manager.setSelectedInstanceId(SELECTED);
    manager.setFetcher(() => new Promise<SessionEntry[]>((resolve) => answers.push(resolve)));
    const second = manager.refresh();

    // When the second answers first, and then the first
    answers[1]([aSession({ sessionId: SID_ON_OTHER, daemonInstanceId: OTHER })]);
    await second;
    answers[0]([aSession({ sessionId: SID_ON_SELECTED, daemonInstanceId: SELECTED })]);
    await Promise.resolve();
    await Promise.resolve();

    // Then the list is the newer pull's
    expect(manager.sessions.map((s) => s.sessionId)).toEqual([SID_ON_OTHER]);
  });
});

/**
 * `WatchSessions`: the drawer follows a pushed list instead of pulling `ListSessions` every two
 * seconds (71k pulls in 51 h of the 2026-12-04 Desktop log).
 */

/** A `WatchSessions` stream the test drives: push events into it, fail it, and see whether it was closed. */
function aWatchStream() {
  const queued: Array<SessionListEvent | Error> = [];
  let wake: (() => void) | null = null;
  const stream = {
    opened: 0,
    closed: 0,
    push(event: SessionListEvent) {
      queued.push(event);
      wake?.();
    },
    fail(reason: string) {
      queued.push(new Error(reason));
      wake?.();
    },
    watcher: (signal: AbortSignal): AsyncIterable<SessionListEvent> => {
      stream.opened += 1;
      signal.addEventListener("abort", () => {
        stream.closed += 1;
        wake?.();
      });
      return {
        async *[Symbol.asyncIterator]() {
          while (!signal.aborted) {
            const next = queued.shift();
            if (next instanceof Error) throw next;
            if (next) {
              yield next;
              continue;
            }
            await new Promise<void>((resolve) => (wake = resolve));
          }
        },
      };
    },
  };
  return stream;
}

const aSnapshot = (sessions: SessionEntry[]): SessionListEvent =>
  create(SessionListEventSchema, { event: { case: "snapshot", value: { sessions } } });
const anUpsert = (session: SessionEntry): SessionListEvent =>
  create(SessionListEventSchema, { event: { case: "upsert", value: session } });
const aRemoval = (sessionId: string, daemonInstanceId: string): SessionListEvent =>
  create(SessionListEventSchema, { event: { case: "removed", value: { sessionId, daemonInstanceId } } });

const settle = () => new Promise((resolve) => setTimeout(resolve, 20));
const FAST_RECONNECT = { watchReconnect: { firstMs: 10, maxMs: 40 } };

function aWatchingManager() {
  const stream = aWatchStream();
  const manager = new SessionManager(FAST_RECONNECT);
  manager.setSelectedInstanceId(SELECTED);
  manager.setWatcher(stream.watcher);
  return { manager, stream };
}

describe("SessionManager following WatchSessions", () => {
  it("lists the snapshot and applies the upserts and removals that follow it", async () => {
    // Given
    const { manager, stream } = aWatchingManager();

    // When
    stream.push(aSnapshot([aSession({ sessionId: "s-1", daemonInstanceId: SELECTED }), aSession({ sessionId: "s-2", daemonInstanceId: SELECTED })]));
    stream.push(anUpsert(aSession({ sessionId: "s-3", daemonInstanceId: SELECTED })));
    stream.push(aRemoval("s-1", SELECTED));
    await settle();

    // Then
    expect(manager.sessions.map((s) => s.sessionId).sort()).toEqual(["s-2", "s-3"]);
  });

  it("makes no ListSessions call while its watch is open", async () => {
    // Given
    const { manager, stream } = aWatchingManager();
    let pulls = 0;
    manager.setFetcher(async () => {
      pulls += 1;
      return [];
    });
    stream.push(aSnapshot([]));

    // When — a repair is asked for: under a watch that is a re-open, never a pull
    manager.refresh();
    await settle();

    // Then — the stream was reconciled by being opened again, and no pull was made
    expect({ opened: stream.opened, pulls }).toEqual({ opened: 2, pulls: 0 });
  });

  it("shows why a failed watch stopped, opens it again and clears the error on the next event", async () => {
    // Given
    const { manager, stream } = aWatchingManager();
    stream.push(aSnapshot([]));
    await settle();

    // When the stream fails, and the reopened one answers
    stream.fail("daemon is restarting");
    await settle();
    const errorWhileDown = manager.loadError;
    stream.push(aSnapshot([aSession({ sessionId: "s-1", daemonInstanceId: SELECTED })]));
    await settle();

    // Then
    expect({
      errorWhileDown: errorWhileDown !== null,
      opened: stream.opened,
      errorAfter: manager.loadError,
      sessions: manager.sessions.map((s) => s.sessionId),
    }).toEqual({ errorWhileDown: true, opened: 2, errorAfter: null, sessions: ["s-1"] });
  });

  it("reconciles by reopening its watch when a repair is asked for while the stream has gone quiet", async () => {
    // Given — a watch whose snapshot arrived and whose feed has since gone quiet (no error, no
    // end: frames stopped arriving, the shape a dropped data channel leaves)
    const { manager, stream } = aWatchingManager();
    stream.push(aSnapshot([aSession({ sessionId: "s-1", daemonInstanceId: SELECTED })]));
    await settle();

    // When — a repair is asked for, the signal `requestSessionsRefresh` (a created, closed,
    // terminated or bulk-deleted session) fires
    manager.refresh();

    // Then — the watch is opened again, and its next snapshot is the list
    expect(stream.opened).toBe(2);
    stream.push(aSnapshot([aSession({ sessionId: "s-2", daemonInstanceId: SELECTED })]));
    await settle();
    expect(manager.sessions.map((s) => s.sessionId)).toEqual(["s-2"]);
  });

  it("settles a repair's promise only once the reopened watch's snapshot is applied", async () => {
    // Given — a watch whose snapshot arrived and whose feed has since gone quiet
    const { manager, stream } = aWatchingManager();
    stream.push(aSnapshot([aSession({ sessionId: "s-1", daemonInstanceId: SELECTED })]));
    await settle();

    // When — a repair is asked for, and its fresh snapshot is still in flight
    let settled = false;
    void manager.refresh().then(() => (settled = true));
    await settle();

    // Then — the repair has not settled: the snapshot has not arrived yet
    expect(settled).toBe(false);

    // When — the reopened watch's snapshot arrives
    stream.push(aSnapshot([aSession({ sessionId: "s-2", daemonInstanceId: SELECTED })]));
    await settle();

    // Then — the repair settled with the snapshot as the list
    expect({ settled, sessions: manager.sessions.map((s) => s.sessionId) }).toEqual({
      settled: true,
      sessions: ["s-2"],
    });
  });

  it("settles a repair whose reopened watch fails, leaving the failure said", async () => {
    // Given — a watch whose snapshot arrived and whose feed has since gone quiet
    const { manager, stream } = aWatchingManager();
    stream.push(aSnapshot([aSession({ sessionId: "s-1", daemonInstanceId: SELECTED })]));
    await settle();

    // When — a repair is asked for, and its reopened watch fails
    const repair = manager.refresh();
    stream.fail("daemon is restarting");
    await repair;

    // Then — the repair settled with the failure said beside the last good list
    expect({ errorSaid: manager.loadError !== null, sessions: manager.sessions.map((s) => s.sessionId) }).toEqual({
      errorSaid: true,
      sessions: ["s-1"],
    });
  });

  it("asks no repair while the tab is hidden, and reconciles when it is shown again", async () => {
    // Given — a watch whose feed has gone quiet, over a hidden tab
    const { manager, stream } = aWatchingManager();
    stream.push(aSnapshot([aSession({ sessionId: "s-1", daemonInstanceId: SELECTED })]));
    await settle();
    manager.setVisible(false);
    await settle();

    // When — a repair is asked for while nobody is looking, and the tab is then shown
    await manager.refresh();
    const whileHidden = stream.opened;
    manager.setVisible(true);
    await settle();

    // Then — the hidden ask did nothing; showing the tab opened the fresh watch
    expect({ whileHidden, afterShown: stream.opened }).toEqual({ whileHidden: 1, afterShown: 2 });
  });

  it("asks no repair of a host that does not serve WatchSessions — its upgrade notice stands", async () => {
    // Given a selected host too old to serve WatchSessions
    const manager = new SessionManager(FAST_RECONNECT);
    manager.setSelectedInstanceId(SELECTED);
    manager.setFetcher(async () => []);
    let opens = 0;
    manager.setWatcher((): AsyncIterable<SessionListEvent> => {
      opens += 1;
      return {
        async *[Symbol.asyncIterator]() {
          throw new ConnectError("WatchSessions is not served by this host", Code.Unimplemented);
        },
      };
    });
    await settle();

    // When — a repair is asked for
    await manager.refresh();

    // Then — the upgrade notice stands and no stream is reopened against it
    expect({ opens, namesUpgrade: /upgrade/i.test(manager.loadError ?? "") }).toEqual({
      opens: 1,
      namesUpgrade: true,
    });
  });

  it("closes its stream when stopped, and starting again opens a fresh one", async () => {
    // Given
    const { manager, stream } = aWatchingManager();
    stream.push(aSnapshot([]));
    await settle();

    // When — the manager is stopped (its screen unmounted) and started again (it remounted)
    manager.stop();
    await settle();
    const whileStopped = { opened: stream.opened, closed: stream.closed };
    manager.start();
    await settle();

    // Then — stopping closed the stream; starting opened a fresh one
    expect({ whileStopped, afterStart: stream.opened }).toEqual({
      whileStopped: { opened: 1, closed: 1 },
      afterStart: 2,
    });
  });

  it("closes its watch while the tab is hidden and opens a fresh one when shown again", async () => {
    // Given
    const { manager, stream } = aWatchingManager();
    stream.push(aSnapshot([]));
    await settle();

    // When
    manager.setVisible(false);
    await settle();
    const whileHidden = { opened: stream.opened, closed: stream.closed };
    manager.setVisible(true);
    await settle();

    // Then
    expect({ whileHidden, afterShown: stream.opened }).toEqual({
      whileHidden: { opened: 1, closed: 1 },
      afterShown: 2,
    });
  });
});

describe("SessionManager watching a host that does not serve WatchSessions", () => {
  it("says the host needs an upgrade, naming it, and lists no sessions — without falling back to ListSessions", async () => {
    // Given a selected host too old to serve WatchSessions, whose ListSessions would still answer
    const manager = new SessionManager(FAST_RECONNECT);
    manager.setSelectedInstanceId(SELECTED);
    let pulls = 0;
    manager.setFetcher(async () => {
      pulls += 1;
      return [aSession({ sessionId: SID_ON_SELECTED, daemonInstanceId: SELECTED })];
    });
    await settle();
    pulls = 0;

    // When
    manager.setWatcher((): AsyncIterable<SessionListEvent> => ({
      async *[Symbol.asyncIterator]() {
        throw new ConnectError("WatchSessions is not served by this host", Code.Unimplemented);
      },
    }));
    await manager.refresh();
    await settle();

    // Then
    expect({
      namesTheHost: manager.loadError?.includes(SELECTED) ?? false,
      saysUpgrade: /upgrade/i.test(manager.loadError ?? ""),
      sessions: manager.sessions.map((s) => s.sessionId),
      pulls,
    }).toEqual({ namesTheHost: true, saysUpgrade: true, sessions: [], pulls: 0 });
  });
});

// ---------------------------------------------------------------------------------------------
// Starts listed beside the sessions (`#start-tab` 4/8)

function aStartEntry(taskId: string, overrides: Omit<MessageInitShape<typeof SessionStartEntrySchema>, "$typeName"> = {}) {
  return create(SessionStartEntrySchema, {
    taskId,
    daemonInstanceId: SELECTED,
    projectId: "widgets",
    state: SessionStartState.SESSION_START_RUNNING,
    latestLine: "Cloning repository…",
    ...overrides,
  });
}

function anOptimisticStart(taskId: string): SessionStart {
  return {
    taskId,
    daemonInstanceId: SELECTED,
    projectId: "widgets",
    label: "claude · claude-cli",
    state: "running",
    latestLine: "Starting…",
    error: "",
    sessionId: "",
    startedUnixMs: 0,
  };
}

const aStartsSnapshot = (starts: SessionStartEntry[]): SessionListEvent =>
  create(SessionListEventSchema, { event: { case: "snapshot", value: { sessions: [], starts } } });
const aStartUpsert = (entry: SessionStartEntry): SessionListEvent =>
  create(SessionListEventSchema, { event: { case: "startUpsert", value: entry } });
const aStartRemoval = (taskId: string): SessionListEvent =>
  create(SessionListEventSchema, { event: { case: "startRemoved", value: { taskId, daemonInstanceId: SELECTED } } });

describe("SessionManager following a host's starts", () => {
  it("lists the snapshot's starts and applies the start upserts and removals that follow it", async () => {
    // Given
    const { manager, stream } = aWatchingManager();

    // When
    stream.push(aStartsSnapshot([aStartEntry("task-1"), aStartEntry("task-2")]));
    stream.push(aStartUpsert(aStartEntry("task-1", { latestLine: "Receiving objects: 45%" })));
    stream.push(aStartRemoval("task-2"));
    await settle();

    // Then
    expect(manager.starts.map((s) => [s.taskId, s.latestLine])).toEqual([["task-1", "Receiving objects: 45%"]]);
  });

  it("drops a succeeded start once its session is listed", async () => {
    // Given a start that succeeded with session s-9
    const { manager, stream } = aWatchingManager();
    stream.push(
      aStartsSnapshot([aStartEntry("task-1", { state: SessionStartState.SESSION_START_SUCCEEDED, sessionId: "s-9" })]),
    );
    await settle();
    const whileItsSessionIsNotListed = manager.starts.map((s) => s.taskId);

    // When its session is listed
    stream.push(anUpsert(aSession({ sessionId: "s-9", daemonInstanceId: SELECTED })));
    await settle();

    // Then
    expect([whileItsSessionIsNotListed, manager.starts.map((s) => s.taskId)]).toEqual([["task-1"], []]);
  });

  it("shows an optimistically added start at once and does not duplicate it when listed", async () => {
    // Given
    const { manager, stream } = aWatchingManager();
    stream.push(aStartsSnapshot([]));
    await settle();

    // When it is added, then the feed lists it under the same host and task
    manager.addOptimisticStart(anOptimisticStart("task-1"));
    const atOnce = manager.starts.map((s) => [s.taskId, s.latestLine]);
    stream.push(aStartUpsert(aStartEntry("task-1", { latestLine: "Cloning repository…" })));
    await settle();

    // Then
    expect([atOnce, manager.starts.map((s) => [s.taskId, s.latestLine])]).toEqual([
      [["task-1", "Starting…"]],
      [["task-1", "Cloning repository…"]],
    ]);
  });

  it("removes a dismissed start and tells its subscribers", async () => {
    // Given
    const { manager, stream } = aWatchingManager();
    stream.push(aStartsSnapshot([aStartEntry("task-1", { state: SessionStartState.SESSION_START_FAILED })]));
    await settle();
    let notified = 0;
    manager.subscribe(() => (notified += 1));

    // When
    manager.removeStart(SELECTED, "task-1");

    // Then
    expect({ starts: manager.starts.length, notified: notified > 0 }).toEqual({ starts: 0, notified: true });
  });
});
