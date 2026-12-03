import { describe, expect, it } from "bun:test";
import { create } from "@bufbuild/protobuf";
import { GroupAttentionViewSchema, GroupRollupViewSchema } from "tddy-client-web/gen/work_queue_pb";
import { groupRollupView } from "./groupRollup";

/** `groupRollupView` (`#pr-groups` 2/5): the stream's roll-up as the group row reads it. */
describe("groupRollupView", () => {
  it("maps the phase, the counts, the summed checks and the attention list", () => {
    // Given
    const view = create(GroupRollupViewSchema, {
      phase: "open",
      memberCount: 4,
      merged: 1,
      open: 3,
      planned: 0,
      closed: 0,
      checksRunning: 1,
      checksFailed: 1,
      checksSucceeded: 3,
      attention: [create(GroupAttentionViewSchema, { itemId: "n2", reason: "checks-failed" })],
    });

    // When
    const rollup = groupRollupView(view);

    // Then
    expect(rollup).toEqual({
      phase: "open",
      memberCount: 4,
      merged: 1,
      open: 3,
      planned: 0,
      closed: 0,
      checks: { running: 1, failed: 1, succeeded: 3 },
      attention: [{ itemId: "n2", reason: "checks-failed" }],
    });
  });

  it("maps every phase word", () => {
    // Given
    const phases = ["empty", "planned", "open", "merged", "closed"];

    // When
    const mapped = phases.map((phase) => groupRollupView(create(GroupRollupViewSchema, { phase })).phase);

    // Then
    expect(mapped).toEqual(["empty", "planned", "open", "merged", "closed"]);
  });
});
