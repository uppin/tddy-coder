import React, { useEffect, useState } from "react";
import {
  startSessionOverridesFor,
  useHandedOffStart,
  useRetryHandedOffStart,
} from "tddy-session-create-web";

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
  const handedOff = useHandedOffStart(props.host, props.taskId);
  const retry = useRetryHandedOffStart();
  const [branchName, setBranchName] = useState("");

  const conflict = handedOff?.outcome.kind === "branchConflict" ? handedOff.outcome.conflict : null;
  useEffect(() => {
    if (conflict !== null) setBranchName(conflict.suggestedBranchName);
  }, [conflict]);

  if (handedOff === null) return null;
  const { outcome } = handedOff;

  if (outcome.kind === "branchConflict") {
    const { conflict: taken } = outcome;
    return (
      <div className="flex flex-col gap-2">
        <p className="text-sm text-muted-foreground">
          <code className="text-foreground">{taken.branch}</code> is already used by session{" "}
          <code className="text-foreground">{taken.owner?.sessionId ?? ""}</code>. Nothing was created.
        </p>
        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            data-testid="session-start-conflict-switch"
            onClick={() => props.onOpenSession(taken.owner?.sessionId ?? "")}
            className="rounded border border-border px-3 py-1.5 text-sm hover:bg-muted"
          >
            Switch to the existing session
          </button>
          <button
            type="button"
            data-testid="session-start-retry-existing-branch"
            onClick={() => {
              const overrides = startSessionOverridesFor({ choice: "add-agent" }, taken);
              if (overrides !== null) void retry(handedOff, overrides);
            }}
            className="rounded border border-border px-3 py-1.5 text-sm hover:bg-muted"
          >
            Add another agent on this branch
          </button>
        </div>
        <label className="text-sm text-muted-foreground" htmlFor="session-start-conflict-rename-input">
          Use a different branch name
        </label>
        <div className="flex gap-2">
          <input
            id="session-start-conflict-rename-input"
            data-testid="session-start-conflict-rename-input"
            type="text"
            value={branchName}
            onChange={(e) => setBranchName(e.target.value)}
            className="w-full rounded-md border border-input bg-background px-3 py-1.5 text-sm shadow-sm"
          />
          <button
            type="button"
            data-testid="session-start-conflict-rename"
            disabled={branchName.trim() === ""}
            onClick={() => {
              const overrides = startSessionOverridesFor({ choice: "rename", branchName }, taken);
              if (overrides !== null) void retry(handedOff, overrides);
            }}
            className="rounded border border-border px-3 py-1.5 text-sm hover:bg-muted disabled:opacity-60"
          >
            Create
          </button>
        </div>
      </div>
    );
  }

  if (outcome.kind === "missingTmux") {
    return (
      <div className="flex flex-col gap-2">
        <button
          type="button"
          data-testid="session-start-retry-without-tmux"
          onClick={() => void retry(handedOff, { runInTmux: false })}
          className="rounded border border-border px-3 py-1.5 text-sm hover:bg-muted self-start"
        >
          Start without tmux
        </button>
      </div>
    );
  }

  return null;
}
