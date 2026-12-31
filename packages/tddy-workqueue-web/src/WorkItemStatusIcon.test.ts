import { describe, expect, it } from "bun:test";
import { taskStatusOf } from "./WorkItemStatusIcon";

const status = (kind: string) => ({ kind, note: null, source: "" }) as never;

describe("taskStatusOf", () => {
  it("reads a task with no branch as planned and one with a branch as in progress", () => {
    expect(taskStatusOf({ internalStatus: null, branch: null }, undefined)).toBe("planned");
    expect(taskStatusOf({ internalStatus: null, branch: "feat/a" }, undefined)).toBe("branch");
  });

  it("reads the PR's state when no explicit status is recorded", () => {
    expect(taskStatusOf({ internalStatus: null, branch: "feat/a" }, "draft")).toBe("pr-draft");
    expect(taskStatusOf({ internalStatus: null, branch: "feat/a" }, "open")).toBe("pr-open");
    expect(taskStatusOf({ internalStatus: null, branch: "feat/a" }, "merged")).toBe("merged");
    expect(taskStatusOf({ internalStatus: null, branch: "feat/a" }, "closed")).toBe("closed");
  });

  it("lets an explicit status win over the PR's state", () => {
    expect(taskStatusOf({ internalStatus: status("blocked"), branch: "feat/a" }, "open")).toBe("blocked");
    expect(taskStatusOf({ internalStatus: status("on-hold"), branch: "feat/a" }, "open")).toBe("on-hold");
    expect(taskStatusOf({ internalStatus: status("ready-to-merge"), branch: "feat/a" }, "open")).toBe("ready");
    expect(taskStatusOf({ internalStatus: status("done"), branch: null }, undefined)).toBe("done");
    expect(taskStatusOf({ internalStatus: status("merged"), branch: "feat/a" }, "open")).toBe("merged");
  });

  it("falls through derived kinds it does not shape to the PR and branch", () => {
    expect(taskStatusOf({ internalStatus: status("needs-repoint"), branch: "feat/a" }, "open")).toBe("pr-open");
  });
});
