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
import type { ReactElement } from "react";
import type { ShutdownBridge } from "tddy-tauri-web";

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
  // TODO(quit-dialog): implement — listen to `bridge`, render while a report names any task.
  void bridge;
  return null;
}
