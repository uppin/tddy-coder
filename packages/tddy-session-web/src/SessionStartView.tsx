import React, { useEffect, useRef } from "react";
import { StartPhase_Step } from "tddy-client-web/gen/session_pb";
import { useHostLabel } from "tddy-client-web";
import { StartPassphrasePrompt, useHandedOffStart } from "tddy-session-create-web";
import { useSessionStart, type UseSessionStart } from "./useSessionStart";

/**
 * A starting session opened from its row (`#start-tab` 5/8), routed at
 * `/sessions/start/:taskId?host=`: a tab strip with **Progress** active and **Agent** disabled
 * ("Appears when the session is ready"), the start's steps and live log lines, Cancel while it runs,
 * the host's passphrase prompt while it waits to unlock the SSH key, and a failed start's error with
 * Dismiss and the create flow's failure actions. Once the start succeeds it hands over:
 * `onReady(sessionId, host)` opens the session on its Agent tab.
 *
 * Test ids: `session-start-view`, `session-start-tab-progress`, `session-start-tab-agent`,
 * `session-start-cancel`, `session-start-error`, `session-start-dismiss`,
 * `session-start-failure-actions`, `session-start-unknown`; steps reuse
 * `create-session-start-step-<name>`, lines `task-log-line-<offset>`.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-progress-tab.md
 */

const STEP_LABEL: Partial<Record<StartPhase_Step, string>> = {
  [StartPhase_Step.CLONE]: "Cloning repository",
  [StartPhase_Step.KEY_UNLOCK]: "Unlocking SSH key",
  [StartPhase_Step.WORKTREE]: "Worktree",
  [StartPhase_Step.SEMANTIC_INDEX]: "Semantic index",
  [StartPhase_Step.AGENT]: "Agent",
  [StartPhase_Step.REATTACH]: "Reattaching",
  [StartPhase_Step.SESSION_FILES]: "Session files",
};

const STATE_MARK = { active: "…", done: "✓", failed: "✗" } as const;

function stepName(step: StartPhase_Step): string {
  return (StartPhase_Step[step] ?? "step").toLowerCase();
}

export function SessionStartView(props: {
  taskId: string;
  host: string;
  sessionToken: string;
  /** What the create flow offers a failed start (retry, rename the branch); n7 and n8 fill it. */
  failureActions?: (start: UseSessionStart) => React.ReactNode;
  /** The start succeeded: open its session, on its Agent tab. */
  onReady: (sessionId: string, host: string) => void;
  /** The ended start was dismissed: back to the list. */
  onDismissed: () => void;
}): React.ReactElement {
  const { taskId, host, sessionToken, failureActions, onReady, onDismissed } = props;
  const start = useSessionStart({ taskId, host, sessionToken });
  // Per-attachment materializing progress reaches only the handing browser, through its hand-off
  // store (`#start-tab` 8/8): the start task's log carries no such line, and no new host tag is
  // added for it. Null for a start handed off elsewhere — nothing is shown then.
  const handedOff = useHandedOffStart(host, taskId);
  const hostLabel = useHostLabel();
  const readySent = useRef(false);

  useEffect(() => {
    if (start.state === "succeeded" && start.sessionId && !readySent.current) {
      readySent.current = true;
      onReady(start.sessionId, host);
    }
  }, [start.state, start.sessionId, host, onReady]);

  const passphraseActive = start.progress.steps.some(
    (entry) => entry.step === StartPhase_Step.KEY_UNLOCK && entry.state === "active",
  );
  const ended = start.state === "failed" || start.state === "cancelled";

  return (
    <div data-testid="session-start-view" data-state={start.state} className="flex flex-1 min-h-0 flex-col">
      <div role="tablist" className="flex gap-1 border-b border-border px-3 pt-2">
        <button
          type="button"
          role="tab"
          aria-selected="true"
          data-testid="session-start-tab-progress"
          className="px-3 py-1.5 text-sm font-medium"
        >
          Progress
        </button>
        <button
          type="button"
          role="tab"
          aria-selected="false"
          disabled
          title="Appears when the session is ready"
          data-testid="session-start-tab-agent"
          className="px-3 py-1.5 text-sm text-muted-foreground disabled:opacity-60"
        >
          Agent
        </button>
      </div>
      {start.state === "unknown" ? (
        <div data-testid="session-start-unknown" className="px-4 py-6 text-sm text-muted-foreground">
          This start is no longer known on {hostLabel(host)}.
        </div>
      ) : (
        <div className="flex flex-1 min-h-0 flex-col gap-3 overflow-y-auto px-4 py-3">
          {start.progress.steps.length > 0 && (
            <ul className="flex flex-col gap-1 text-sm">
              {start.progress.steps.map(({ step, state, detail }) => (
                <li
                  key={stepName(step)}
                  data-testid={`create-session-start-step-${stepName(step)}`}
                  data-state={state}
                  className={state === "failed" ? "text-destructive" : "text-muted-foreground"}
                >
                  <span aria-hidden="true">{STATE_MARK[state]}</span> {STEP_LABEL[step] ?? stepName(step)}
                  {state === "active" && detail ? <span className="ml-2 text-xs">{detail}</span> : null}
                  {step === StartPhase_Step.CLONE && state === "active" && start.progress.clone ? (
                    <span data-testid="create-session-clone-progress" className="ml-2 text-xs">
                      {start.progress.clone.stage} · {start.progress.clone.percent}%
                    </span>
                  ) : null}
                </li>
              ))}
            </ul>
          )}
          {handedOff !== null && Object.keys(handedOff.attachmentProgress).length > 0 && (
            <ul className="flex flex-col gap-1 text-sm text-muted-foreground">
              {Object.entries(handedOff.attachmentProgress).map(([basename, percent]) => (
                <li
                  key={basename}
                  data-testid="session-start-attachment-progress"
                  data-attachment={basename}
                  data-attachment-percent={percent}
                >
                  {basename} · {percent}%
                </li>
              ))}
            </ul>
          )}
          <div className="flex flex-col rounded bg-black p-3 font-mono text-xs">
            {start.lines.map((line) => (
              <div
                key={String(line.offset)}
                data-testid={`task-log-line-${line.offset}`}
                data-stream={line.stream}
                className="whitespace-pre-wrap break-all text-green-400"
              >
                {line.text}
              </div>
            ))}
          </div>
          {passphraseActive && (
            <StartPassphrasePrompt instanceId={host} active sessionToken={sessionToken} />
          )}
          {start.state === "running" && (
            <div>
              <button
                type="button"
                data-testid="session-start-cancel"
                onClick={() => void start.cancel()}
                className="rounded border border-border px-3 py-1.5 text-sm hover:bg-muted"
              >
                Cancel
              </button>
            </div>
          )}
          {ended && (
            <div className="flex flex-col gap-2">
              {start.state === "cancelled" && <p className="text-sm text-muted-foreground">Cancelled</p>}
              {start.error ? (
                <div data-testid="session-start-error" className="text-sm text-destructive">
                  {start.error}
                </div>
              ) : null}
              <div>
                <button
                  type="button"
                  data-testid="session-start-dismiss"
                  onClick={() =>
                    void start.dismiss().then((outcome) => {
                      if (outcome.dismissed) onDismissed();
                    })
                  }
                  className="rounded border border-border px-3 py-1.5 text-sm hover:bg-muted"
                >
                  Dismiss
                </button>
              </div>
              {failureActions ? (
                <div data-testid="session-start-failure-actions">{failureActions(start)}</div>
              ) : null}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
