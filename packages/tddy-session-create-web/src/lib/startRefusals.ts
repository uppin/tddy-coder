import { Code, ConnectError } from "@connectrpc/connect";

/**
 * The daemon's missing-tmux refusal (`#target-tmux-default` 1/2): a `FAILED_PRECONDITION` that
 * names tmux — the one refusal a start is answered with a choice ("Start without tmux") rather than
 * its text. Shared by the create pane and the hand-off store (`#start-tab` 7/8).
 */
export function isMissingTmuxRefusal(error: unknown): boolean {
  const failure = ConnectError.from(error);
  return failure.code === Code.FailedPrecondition && failure.rawMessage.includes("tmux");
}
