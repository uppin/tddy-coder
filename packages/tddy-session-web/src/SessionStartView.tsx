import type React from "react";
import type { UseSessionStart } from "./useSessionStart";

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
export function SessionStartView(props: {
  taskId: string;
  host: string;
  sessionToken: string;
  /** What the create flow offers a failed start (retry, rename the branch); n6 and n7 fill it. */
  failureActions?: (start: UseSessionStart) => React.ReactNode;
  /** The start succeeded: open its session, on its Agent tab. */
  onReady: (sessionId: string, host: string) => void;
  /** The ended start was dismissed: back to the list. */
  onDismissed: () => void;
}): React.ReactElement {
  // TODO(progress-tab): implement — steps, lines, Cancel, passphrase, error, Dismiss, hand-over.
  void props;
  return (
    <div data-testid="session-start-view">
      <div role="tablist">
        <button type="button" role="tab" aria-selected="true" data-testid="session-start-tab-progress">
          Progress
        </button>
      </div>
    </div>
  );
}
