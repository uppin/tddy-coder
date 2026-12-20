import React from "react";

/**
 * The retries a failed start offers in its Progress tab (`#start-tab` 7/8), filling
 * `SessionStartView`'s `failureActions` slot: for a start this browser handed off and still holds
 * the request of, **Use the existing branch** when the start found its branch taken
 * (`session-start-retry-existing-branch`, re-sent as `work_on_selected_branch` on that branch) and
 * **Start without tmux** when the target has none (`session-start-retry-without-tmux`, re-sent with
 * `run_in_tmux = false`). Each retry is a new handed-off start, which opens its own Progress tab.
 * Renders nothing for a start handed off elsewhere, or one still running.
 */
export function HandedOffStartActions(props: { taskId: string; host: string }): React.ReactElement | null {
  // TODO(modal-handoff): implement — useHandedOffStart(host, taskId) + useRetryHandedOffStart().
  void props;
  return null;
}
