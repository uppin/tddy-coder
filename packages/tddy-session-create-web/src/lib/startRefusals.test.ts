import { describe, expect, it } from "bun:test";
import { Code, ConnectError } from "@connectrpc/connect";
import { isMissingTmuxRefusal } from "./startRefusals";

describe("isMissingTmuxRefusal", () => {
  it("reads a failed precondition naming tmux as the missing-tmux refusal", () => {
    expect(isMissingTmuxRefusal(new ConnectError("tmux is not installed on devbox", Code.FailedPrecondition))).toBe(
      true,
    );
  });

  it("reads no other refusal as missing tmux", () => {
    expect([
      isMissingTmuxRefusal(new ConnectError("tmux is not installed on devbox", Code.Unavailable)),
      isMissingTmuxRefusal(new ConnectError("repository not found", Code.FailedPrecondition)),
    ]).toEqual([false, false]);
  });
});
