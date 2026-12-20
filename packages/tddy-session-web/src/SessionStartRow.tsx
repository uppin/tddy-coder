import type React from "react";
import type { SessionStart } from "./sessionStarts";

/**
 * One start in the session list (`#start-tab` 4/8), in its project's group above the sessions:
 * a spinner and its latest progress line while it runs (`sessions-start-spinner-<taskId>`,
 * `sessions-start-latest-<taskId>`), its error and a dismiss control once it failed or was cancelled
 * (`sessions-start-error-<taskId>`, `sessions-start-dismiss-<taskId>`), and Ready once it succeeded
 * (`sessions-start-ready-<taskId>`). The row is `sessions-start-row-<taskId>`, its phase in
 * `data-state`; a cancelled start says so and shows no error, with the same ×.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-20-start-rows.md
 */
export function SessionStartRow(props: {
  start: SessionStart;
  /** Dismisses a failed or cancelled start on its host. */
  onDismiss: (start: SessionStart) => void;
  /** Why the last dismiss was refused, shown in place of the error; `null` when it was not. */
  dismissRefusal?: string | null;
}): React.ReactElement | null {
  // TODO(start-rows): implement
  void props;
  return null;
}
