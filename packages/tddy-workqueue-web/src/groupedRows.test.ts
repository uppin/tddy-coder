import { describe, expect, it } from "bun:test";
import { aStackNode } from "../test-utils/builders";
import { groupedRows } from "./groupedRows";
import type { WorkItem } from "./workQueue";

/**
 * `groupedRows` (`#pr-groups` 2/5): a group's members leave the top level and come back, in group
 * order, as the group's sections.
 */

const idsOf = (nodes: WorkItem[]) => nodes.map((n) => n.itemId);

function aGroup(itemId: string, stacks: { number: number | null; members: string[] }[], free: string[]): WorkItem {
  return aStackNode({ itemId, title: `group ${itemId}`, group: { stacks, free } });
}

function aMemberOf(groupId: string, itemId: string): WorkItem {
  return aStackNode({ itemId, title: `member ${itemId}`, memberOf: groupId });
}

describe("groupedRows", () => {
  it("top-level rows hold plain items and groups but no members", () => {
    // Given — a plain item, a group of two members, and another plain item
    const ordered = [
      aStackNode({ itemId: "n1", title: "plain" }),
      aMemberOf("g1", "n2"),
      aGroup("g1", [{ number: 1100, members: ["n2"] }], ["n3"]),
      aMemberOf("g1", "n3"),
      aStackNode({ itemId: "n4", title: "plain" }),
    ];

    // When
    const rows = groupedRows(ordered);

    // Then
    expect(idsOf(rows.top)).toEqual(["n1", "g1", "n4"]);
  });

  it("a group's members come in group order with stack boundaries", () => {
    // Given — stack #1100 is n3 under n2, an unregistered stack holds n5, and n4 is free
    const ordered = [
      aMemberOf("g1", "n2"),
      aMemberOf("g1", "n3"),
      aMemberOf("g1", "n4"),
      aMemberOf("g1", "n5"),
      aGroup(
        "g1",
        [
          { number: 1100, members: ["n3", "n2"] },
          { number: null, members: ["n5"] },
        ],
        ["n4"],
      ),
    ];

    // When
    const sections = groupedRows(ordered).sectionsByGroupId.get("g1");

    // Then
    expect(
      sections?.map((section) => ({
        kind: section.kind,
        number: section.kind === "stack" ? section.number : undefined,
        members: idsOf(section.members),
      })),
    ).toEqual([
      { kind: "stack", number: 1100, members: ["n3", "n2"] },
      { kind: "stack", number: null, members: ["n5"] },
      { kind: "free", number: undefined, members: ["n4"] },
    ]);
  });

  it("a member whose group is missing is shown as a plain row", () => {
    // Given — n2 names a group the queue no longer holds
    const ordered = [aStackNode({ itemId: "n1", title: "plain" }), aMemberOf("gone", "n2")];

    // When
    const rows = groupedRows(ordered);

    // Then
    expect(idsOf(rows.top)).toEqual(["n1", "n2"]);
  });

  it("a group with no free members has no free section", () => {
    // Given
    const ordered = [aMemberOf("g1", "n2"), aGroup("g1", [{ number: 1100, members: ["n2"] }], [])];

    // When
    const kinds = groupedRows(ordered).sectionsByGroupId.get("g1")?.map((section) => section.kind);

    // Then
    expect(kinds).toEqual(["stack"]);
  });
});
