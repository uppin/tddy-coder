import { describe, expect, it } from "bun:test";
import { heldReasons } from "./readinessHolds";
import { parseWorkQueue, type WorkItem } from "./workQueue";

/** `#queue-truth` 6/12: what holds a ready item, and the limits that hold it. */

const aSignal = (key: string, text: string) => ({
  key,
  text,
  tone: "info" as const,
  source: "readiness-holds",
  sinceUnixMs: 1,
});

const anItemWith = (signals: WorkItem["signals"]): WorkItem => ({ ...parseWorkQueue(anEmptyItemQueue()).nodes[0], signals });

const anEmptyItemQueue = () => JSON.stringify({ version: 1, nodes: [{ node_id: "n1", title: "One" }] });

describe("heldReasons", () => {
  it("reads the text of each limits signal and nothing else", () => {
    // Given
    const item = anItemWith([
      aSignal("session.lifecycle", "running"),
      aSignal("limits.ci_slots", "held: CI slots 2/2"),
      aSignal("limits.lane_cap", "held: lane cap 3/3"),
    ]);

    // When / Then
    expect(heldReasons(item)).toEqual(["held: CI slots 2/2", "held: lane cap 3/3"]);
  });

  it("counts a red trunk as a hold, and how far behind the trunk an item is as none", () => {
    // Given
    const item = anItemWith([
      aSignal("trunk.red", "trunk red: Rust tests"),
      aSignal("trunk.behind", "behind master"),
    ]);

    // When / Then
    expect(heldReasons(item)).toEqual(["trunk red: Rust tests"]);
  });

  it("is empty for an item no hold keeps back", () => {
    expect(heldReasons(anItemWith([aSignal("session.lifecycle", "running")]))).toEqual([]);
    expect(heldReasons(anItemWith(undefined))).toEqual([]);
  });
});

describe("parseWorkQueue limits", () => {
  it("reads the queue's limits, leaving an unset one absent", () => {
    // When
    const queue = parseWorkQueue(JSON.stringify({ version: 1, nodes: [], limits: { ci_slots: 2, disk_floor_bytes: 16106127360 } }));

    // Then
    expect(queue.limits).toEqual({ ciSlots: 2, diskFloorBytes: 16106127360 });
  });

  it("has no limits when the queue stores none", () => {
    expect(parseWorkQueue(JSON.stringify({ version: 1, nodes: [] })).limits).toBeUndefined();
  });
});
