import { describe, expect, it } from "bun:test";
import { aStackNode } from "../test-utils/builders";
import { groupSessionInitialValues, startGroupSessionBlocker } from "./groupSessionStart";
import type { WorkItem } from "./workQueue";

/** `#pr-groups` 5/5: starting a group's one session from its row. */

const ADDRESS = { projectId: "proj", queueId: "q1", daemonInstanceId: "" };

function aMember(itemId: string, number: number, phase: string): WorkItem {
  return aStackNode({
    itemId,
    title: `PR #${number}`,
    branch: `feat/${number}`,
    memberOf: "g1",
    prStatus: { phase },
  });
}

const GROUP = aStackNode({
  itemId: "g1",
  title: "#automations",
  description: "idle events and the automations engine",
  group: { stacks: [{ number: 1100, members: ["n1", "n2"] }], free: [] },
});

describe("groupSessionInitialValues", () => {
  it("opens on the first unmerged member's branch, for the group item, with the group's brief", () => {
    // Given
    const nodes = [aMember("n1", 1096, "merged"), aMember("n2", 1097, "open"), GROUP];

    // When
    const initial = groupSessionInitialValues(GROUP, nodes, { address: ADDRESS, workQueueParent: "q1" });

    // Then
    expect({
      workItemId: initial.workItemId,
      branchIntent: initial.branchIntent,
      selectedBranch: initial.selectedBranch,
      workQueueParent: initial.workQueueParent,
      initialPrompt: initial.initialPrompt,
    }).toEqual({
      workItemId: "g1",
      branchIntent: "work_on_selected_branch",
      selectedBranch: "feat/1097",
      workQueueParent: "q1",
      initialPrompt: "#automations\n\nidle events and the automations engine",
    });
  });
});

describe("startGroupSessionBlocker", () => {
  it("lets a group with an unmerged member and no live session start one", () => {
    // Given
    const nodes = [aMember("n1", 1096, "merged"), aMember("n2", 1097, "open"), GROUP];

    // When
    const blocker = startGroupSessionBlocker(GROUP, nodes, new Set());

    // Then
    expect(blocker).toBeNull();
  });

  it("names a live group session", () => {
    // Given
    const group = { ...GROUP, sessionId: "sess-group" };
    const nodes = [aMember("n2", 1097, "open"), group];

    // When
    const blocker = startGroupSessionBlocker(group, nodes, new Set(["sess-group"]));

    // Then
    expect(blocker).toContain("sess-group");
  });

  it("names a group with nothing left to work on", () => {
    // Given
    const nodes = [aMember("n1", 1096, "merged"), aMember("n2", 1097, "merged"), GROUP];

    // When
    const blocker = startGroupSessionBlocker(GROUP, nodes, new Set());

    // Then
    expect(blocker).toContain("merged");
  });
});
