/**
 * Page object for a session start's row in the session list (`#start-tab` 4/8).
 *
 * All raw selectors live here; test bodies call named methods.
 */

import { byTestId } from "../testIds";

type GetOptions = Parameters<typeof cy.get>[1];

export const sessionStartRowsPage = {
  /** The start's row. */
  row: (taskId: string, options?: GetOptions) => byTestId(`sessions-start-row-${taskId}`, { timeout: 5000, ...options }),
  /** The spinner a running start shows. */
  spinner: (taskId: string, options?: GetOptions) =>
    byTestId(`sessions-start-spinner-${taskId}`, { timeout: 5000, ...options }),
  /** The start's newest progress line. */
  latestLine: (taskId: string, options?: GetOptions) =>
    byTestId(`sessions-start-latest-${taskId}`, { timeout: 5000, ...options }),
  /** A failed or cancelled start's error — or why its dismiss was refused. */
  error: (taskId: string, options?: GetOptions) =>
    byTestId(`sessions-start-error-${taskId}`, { timeout: 5000, ...options }),
  /** The × that dismisses a failed or cancelled start. */
  dismiss: (taskId: string, options?: GetOptions) =>
    byTestId(`sessions-start-dismiss-${taskId}`, { timeout: 5000, ...options }),
  /** The project group a row sits in. */
  projectGroup: (projectKey: string, options?: GetOptions) =>
    byTestId(`sessions-drawer-project-group-${projectKey}`, { timeout: 5000, ...options }),
  /** Assert the start's row shows no error. */
  expectNoError(taskId: string) {
    byTestId(`sessions-start-error-${taskId}`).should("not.exist");
  },
  /** Assert the start has no row. */
  expectNoRow(taskId: string) {
    byTestId(`sessions-start-row-${taskId}`).should("not.exist");
  },
};
