/**
 * The dialog Tddy Desktop shows while it quits with agents still running (`#hard-stop` 5/5):
 * - a progress bar, and "N of M agents stopped";
 * - the tasks still running, in a list that is collapsed until clicked: each session's label and
 *   its task's current step;
 * - Force quit, which cancels every remaining termination (each agent SIGKILLed at once), then
 *   exits.
 *
 * It renders while a progress report names any task, and cannot be dismissed. A quit with nothing
 * to wait for shows nothing. Mounted by the app shell only inside the host application, where
 * `bridge` is not `null`.
 *
 * PRD: docs/ft/desktop/1-WIP/PRD-2026-12-09-hard-stop-quit-dialog.md
 */
import { useEffect, useState, type ReactElement } from "react";
import type { ShutdownBridge, ShutdownProgress } from "tddy-tauri-web";

/** The `data-testid`s the dialog renders. */
export const SHUTDOWN_DIALOG_TEST_IDS = {
  dialog: "shutdown-dialog",
  progress: "shutdown-progress",
  summary: "shutdown-summary",
  listToggle: "shutdown-task-list-toggle",
  row: "shutdown-task-row",
  forceQuit: "shutdown-force-quit",
} as const;

export interface ShutdownDialogProps {
  /** The host application's quit; `null` in a browser, where the dialog renders nothing. */
  bridge: ShutdownBridge | null;
}

export function ShutdownDialog({ bridge }: ShutdownDialogProps): ReactElement | null {
  const [report, setReport] = useState<ShutdownProgress | null>(null);
  const [expanded, setExpanded] = useState(false);

  useEffect(() => {
    if (bridge === null) {
      return;
    }
    let unlisten: (() => void) | null = null;
    void bridge.listen(setReport).then((stop) => {
      unlisten = stop;
    });
    return () => {
      unlisten?.();
    };
  }, [bridge]);

  if (bridge === null || report === null || report.remaining.length === 0) {
    return null;
  }
  const stopped = report.total - report.remaining.length;
  return (
    <div
      data-testid={SHUTDOWN_DIALOG_TEST_IDS.dialog}
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50"
    >
      <div className="w-96 rounded-lg bg-white p-6 shadow-xl">
        <h2>Quitting Tddy Desktop</h2>
        <div
          data-testid={SHUTDOWN_DIALOG_TEST_IDS.progress}
          role="progressbar"
          aria-valuenow={stopped}
          aria-valuemax={report.total}
        />
        <p data-testid={SHUTDOWN_DIALOG_TEST_IDS.summary}>
          {stopped} of {report.total} agents stopped
        </p>
        <button
          type="button"
          data-testid={SHUTDOWN_DIALOG_TEST_IDS.listToggle}
          onClick={() => setExpanded((was) => !was)}
        >
          {expanded ? "Hide" : "Show"} waiting agents ({report.remaining.length})
        </button>
        {expanded && (
          <ul>
            {report.remaining.map((row) => (
              <li key={row.taskId} data-testid={SHUTDOWN_DIALOG_TEST_IDS.row}>
                {row.label} · {row.step}
              </li>
            ))}
          </ul>
        )}
        <button
          type="button"
          data-testid={SHUTDOWN_DIALOG_TEST_IDS.forceQuit}
          onClick={() => void bridge.forceQuit()}
        >
          Force quit
        </button>
      </div>
    </div>
  );
}
