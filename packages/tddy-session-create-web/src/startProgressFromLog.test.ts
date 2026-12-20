/**
 * A start's steps read back from its task's tagged log (`#start-tab` 5/8) — the same state the
 * create pane folds from the live stream.
 *
 * The tags are the start log's vocabulary (`#start-tab` 1/8): `start.step`, `start.clone`,
 * `start.call`, `start.end`.
 */

import { describe, expect, it } from "bun:test";
import { create } from "@bufbuild/protobuf";
import { StartPhase_Step } from "tddy-client-web/gen/session_pb";
import { TaskLogTagSchema } from "tddy-client-web/gen/tasks_pb";
import { startProgressFromLog, type TaggedLogLine } from "./startProgressFromLog";

const tagged = (kind: string, attributes: Record<string, string>): TaggedLogLine => ({
  tag: create(TaskLogTagSchema, { kind, attributes }),
});
const begins = (step: string, detail?: string) =>
  tagged("start.step", detail ? { step, boundary: "begin", detail } : { step, boundary: "begin" });
const ends = (step: string) => tagged("start.step", { step, boundary: "end" });
const untagged: TaggedLogLine = {};

describe("startProgressFromLog", () => {
  it("folds tagged step lines into begun and finished steps", () => {
    // When
    const progress = startProgressFromLog([begins("clone"), ends("clone"), begins("worktree")]);

    // Then
    expect(progress.steps).toEqual([
      { step: StartPhase_Step.CLONE, state: "done" },
      { step: StartPhase_Step.WORKTREE, state: "active" },
    ]);
  });

  it("carries a waiting step's detail", () => {
    // When
    const progress = startProgressFromLog([begins("key_unlock", "waiting for the SSH key passphrase")]);

    // Then
    expect(progress.steps).toEqual([
      { step: StartPhase_Step.KEY_UNLOCK, state: "active", detail: "waiting for the SSH key passphrase" },
    ]);
  });

  it("folds clone lines into the clone's progress", () => {
    // When
    const progress = startProgressFromLog([
      begins("clone"),
      tagged("start.clone", { stage: "Receiving objects", percent: "42" }),
    ]);

    // Then
    expect({ stage: progress.clone?.stage, percent: progress.clone?.percent }).toEqual({
      stage: "Receiving objects",
      percent: 42,
    });
  });

  it("marks the active step failed when the log ends failed", () => {
    // When
    const progress = startProgressFromLog([
      begins("clone"),
      tagged("start.end", { state: "failed", error: "repository not found" }),
    ]);

    // Then
    expect(progress.steps).toEqual([{ step: StartPhase_Step.CLONE, state: "failed" }]);
  });

  it("ignores untagged lines and call lines", () => {
    // When
    const progress = startProgressFromLog([
      begins("clone"),
      untagged,
      tagged("start.call", { call_id: "c-1", host: "mantas-ws", phase: "started" }),
      tagged("start.call", { call_id: "c-1", phase: "output" }),
    ]);

    // Then
    expect(progress).toEqual({ steps: [{ step: StartPhase_Step.CLONE, state: "active" }], clone: null });
  });
});
