import { describe, expect, test } from "bun:test";
import { TITLE, track } from "./vm-nightly-issue";

/** One open issue tells that the VM tests fail on master: a failed run opens it, the next green one closes it. */

const RUN = { commit: "4cf246d3b", url: "https://github.com/a/b/actions/runs/7" };
const BOT = { login: "app/github-actions" };

/** A `gh` that knows these open issues, and records what else it is asked to do. */
function aRepository(open: { number: number; title: string; author: { login: string } }[]) {
  const asked: string[][] = [];
  const gh = (args: string[]) => {
    if (args[0] === "issue" && args[1] === "list") return JSON.stringify(open);
    asked.push(args);
    return "";
  };
  return { gh, asked };
}

const tracked = { number: 12, title: TITLE, author: BOT };

describe("the issue that tracks the VM tests", () => {
  test("a failure opens it, naming the commit and the run", () => {
    // Given
    const { gh, asked } = aRepository([]);

    // When
    track("failure", RUN, gh);

    // Then
    expect(asked).toEqual([["issue", "create", "--title", TITLE, "--body", expect.stringContaining(RUN.url)]]);
    expect(asked[0].at(-1)).toContain(RUN.commit);
  });

  test("a failure while it is open adds a comment, and opens no second one", () => {
    // Given
    const { gh, asked } = aRepository([tracked]);

    // When
    track("failure", RUN, gh);

    // Then
    expect(asked).toEqual([["issue", "comment", "12", "--body", expect.stringContaining(RUN.url)]]);
  });

  test("a green run closes it, naming the run", () => {
    // Given
    const { gh, asked } = aRepository([tracked]);

    // When
    track("success", RUN, gh);

    // Then
    expect(asked).toEqual([["issue", "close", "12", "--comment", expect.stringContaining(RUN.url)]]);
  });

  test("a green run with no such issue does nothing", () => {
    // Given
    const { gh, asked } = aRepository([]);

    // When
    track("success", RUN, gh);

    // Then
    expect(asked).toEqual([]);
  });

  test("an issue of that title that a person opened is left alone", () => {
    // Given
    const { gh, asked } = aRepository([{ ...tracked, author: { login: "someone" } }]);

    // When
    track("success", RUN, gh);

    // Then
    expect(asked).toEqual([]);
  });

  test("a result that is neither, as of a cancelled run, is refused", () => {
    expect(() => track("cancelled", RUN, aRepository([]).gh)).toThrow("cancelled");
  });
});
