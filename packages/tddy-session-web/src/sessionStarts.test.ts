/**
 * Unit tests for a start's row view model and the folds that keep the listed starts current
 * (`#start-tab` 4/8).
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-rows.md
 */

import { describe, it, expect } from "bun:test";
import { create, type MessageInitShape } from "@bufbuild/protobuf";
import {
  SessionEntrySchema,
  SessionListEventSchema,
  SessionStartEntrySchema,
  SessionStartState,
  type SessionListEvent,
  type SessionStartEntry,
} from "tddy-client-web/gen/session_pb";
import {
  sessionStartOf,
  startsAfter,
  startsWithoutListedSessions,
  type SessionStart,
} from "./sessionStarts";

const HOST = "mac-studio";
const PEER = "build-box";

function anEntry(overrides: Omit<MessageInitShape<typeof SessionStartEntrySchema>, "$typeName">): SessionStartEntry {
  return create(SessionStartEntrySchema, {
    taskId: "task-1",
    daemonInstanceId: HOST,
    projectId: "widgets",
    sessionType: "claude-cli",
    agent: "claude",
    state: SessionStartState.SESSION_START_RUNNING,
    latestLine: "Cloning repository…",
    startedUnixMs: BigInt(1_797_000_000_000),
    ...overrides,
  });
}

function aStart(overrides: Partial<SessionStart>): SessionStart {
  return {
    taskId: "task-1",
    daemonInstanceId: HOST,
    projectId: "widgets",
    label: "claude · claude-cli",
    state: "running",
    latestLine: "Cloning repository…",
    error: "",
    sessionId: "",
    startedUnixMs: 1_797_000_000_000,
    ...overrides,
  };
}

const anUpsertOf = (entry: SessionStartEntry): SessionListEvent =>
  create(SessionListEventSchema, { event: { case: "startUpsert", value: entry } });
const aRemovalOf = (taskId: string, daemonInstanceId: string): SessionListEvent =>
  create(SessionListEventSchema, { event: { case: "startRemoved", value: { taskId, daemonInstanceId } } });
const aSnapshotWith = (starts: SessionStartEntry[]): SessionListEvent =>
  create(SessionListEventSchema, { event: { case: "snapshot", value: { sessions: [], starts } } });

describe("sessionStartOf", () => {
  it("labels a start by its display name, else its agent and session type", () => {
    // When
    const named = sessionStartOf(anEntry({ displayName: "Fix the flaky test" }));
    const unnamed = sessionStartOf(anEntry({ displayName: "" }));

    // Then
    expect([named.label, unnamed.label]).toEqual(["Fix the flaky test", "claude · claude-cli"]);
  });

  it("reads a running entry into the row's view of it", () => {
    // When
    const start = sessionStartOf(anEntry({}));

    // Then
    expect(start).toEqual(aStart({}));
  });

  it("reads a failed entry's error and a succeeded entry's session", () => {
    // When
    const failed = sessionStartOf(
      anEntry({ state: SessionStartState.SESSION_START_FAILED, error: "repository not found" }),
    );
    const succeeded = sessionStartOf(
      anEntry({ state: SessionStartState.SESSION_START_SUCCEEDED, sessionId: "s-9" }),
    );
    const cancelled = sessionStartOf(anEntry({ state: SessionStartState.SESSION_START_CANCELLED }));

    // Then
    expect([failed.state, failed.error, succeeded.state, succeeded.sessionId, cancelled.state]).toEqual([
      "failed",
      "repository not found",
      "succeeded",
      "s-9",
      "cancelled",
    ]);
  });
});

describe("startsAfter", () => {
  it("upserts a start by its host and task id", () => {
    // Given the same task id on two hosts
    const starts = [aStart({}), aStart({ daemonInstanceId: PEER, latestLine: "on the peer" })];

    // When this host's start says something new
    const after = startsAfter(starts, anUpsertOf(anEntry({ latestLine: "Receiving objects: 45%" })));

    // Then only this host's row changed, and nothing was added
    expect(after.map((s) => [s.daemonInstanceId, s.latestLine])).toEqual([
      [HOST, "Receiving objects: 45%"],
      [PEER, "on the peer"],
    ]);
  });

  it("adds a start it has not seen, and drops a removed one", () => {
    // Given
    const starts = [aStart({})];

    // When
    const added = startsAfter(starts, anUpsertOf(anEntry({ taskId: "task-2" })));
    const removed = startsAfter(added, aRemovalOf("task-1", HOST));

    // Then
    expect([added.map((s) => s.taskId), removed.map((s) => s.taskId)]).toEqual([
      ["task-1", "task-2"],
      ["task-2"],
    ]);
  });

  it("replaces the starts with a snapshot's", () => {
    // When
    const after = startsAfter([aStart({ taskId: "gone" })], aSnapshotWith([anEntry({ taskId: "task-7" })]));

    // Then
    expect(after.map((s) => s.taskId)).toEqual(["task-7"]);
  });
});

describe("startsWithoutListedSessions", () => {
  it("drops a start whose session is listed", () => {
    // Given a succeeded start whose session is listed, one whose session is not yet, and a running one
    const starts = [
      aStart({ taskId: "task-1", state: "succeeded", sessionId: "s-1" }),
      aStart({ taskId: "task-2", state: "succeeded", sessionId: "s-2" }),
      aStart({ taskId: "task-3" }),
    ];
    const sessions = [create(SessionEntrySchema, { sessionId: "s-1", daemonInstanceId: HOST })];

    // When
    const still = startsWithoutListedSessions(starts, sessions);

    // Then
    expect(still.map((s) => s.taskId)).toEqual(["task-2", "task-3"]);
  });
});
