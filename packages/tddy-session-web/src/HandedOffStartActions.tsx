import React from "react";

/**
 * The choices a failed start offers in its Progress tab (`#start-tab` 7/8), filling
 * `SessionStartView`'s `failureActions` slot, for a start this browser handed off and still holds the
 * request of.
 *
 * A taken branch offers the three choices the create pane's branch-conflict dialog offered (operator,
 * 2026-12-20), each from `startSessionOverridesFor`:
 * - **Switch to the existing session** (`session-start-conflict-switch`): `onOpenSession` with the
 *   owner's session id; starts nothing;
 * - **Add another agent on this branch** (`session-start-retry-existing-branch`): re-sent as
 *   `work_on_selected_branch` on that branch;
 * - **Use a different branch name** (`session-start-conflict-rename-input` +
 *   `session-start-conflict-rename`): re-sent as `new_branch_from_base` under the typed name.
 *
 * A target without tmux offers **Start without tmux** (`session-start-retry-without-tmux`, re-sent
 * with `run_in_tmux = false`). Each retry is a new handed-off start, which opens its own Progress
 * tab. Renders nothing for a start handed off elsewhere, or one still running.
 */
export function HandedOffStartActions(props: {
  taskId: string;
  host: string;
  /** Open a session that already exists — the taken branch's owner. */
  onOpenSession: (sessionId: string) => void;
}): React.ReactElement | null {
  // TODO(modal-handoff): implement — useHandedOffStart(host, taskId) + useRetryHandedOffStart().
  void props;
  return null;
}
