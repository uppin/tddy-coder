import { describe, expect, it } from "bun:test";
import { parseWorkQueue } from "./workQueue";

/** `parseWorkQueue` reads a group and its members' `member_of` (`#pr-groups` 2/5). */
describe("parseWorkQueue with groups", () => {
  it("reads a group's stacks and free members, and each member's group", () => {
    // Given
    const json = JSON.stringify({
      version: 1,
      nodes: [
        { node_id: "n1", title: "one", member_of: "g1" },
        { node_id: "n2", title: "two", member_of: "g1" },
        {
          node_id: "g1",
          title: "#automations",
          group: { stacks: [{ number: 1100, members: ["n1"] }, { members: [] }], free: ["n2"] },
        },
      ],
    });

    // When
    const nodes = parseWorkQueue(json).nodes;

    // Then
    expect(nodes.map((n) => ({ id: n.itemId, group: n.group, memberOf: n.memberOf }))).toEqual([
      { id: "n1", group: null, memberOf: "g1" },
      { id: "n2", group: null, memberOf: "g1" },
      {
        id: "g1",
        group: {
          stacks: [
            { number: 1100, members: ["n1"] },
            { number: null, members: [] },
          ],
          free: ["n2"],
        },
        memberOf: null,
      },
    ]);
  });
});
