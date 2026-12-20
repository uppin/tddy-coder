/**
 * Page object for a starting session's view (`#start-tab` 5/8): its tabs, steps, log lines and
 * controls. All raw selectors live here; test bodies call named methods.
 */

import { byTestId } from "../testIds";

type GetOptions = Parameters<typeof cy.get>[1];
const get = (testId: string, options?: GetOptions) => byTestId(testId, { timeout: 5000, ...options });

export const sessionStartPage = {
  view: (options?: GetOptions) => get("session-start-view", options),
  progressTab: (options?: GetOptions) => get("session-start-tab-progress", options),
  agentTab: (options?: GetOptions) => get("session-start-tab-agent", options),
  /** One step of the start, by its name (`clone`, `worktree`, `key_unlock`, …). */
  step: (name: string, options?: GetOptions) => get(`create-session-start-step-${name}`, options),
  cloneProgress: (options?: GetOptions) => get("create-session-clone-progress", options),
  /** The log line at `offset`. */
  line: (offset: number, options?: GetOptions) => get(`task-log-line-${offset}`, options),
  cancel: (options?: GetOptions) => get("session-start-cancel", options),
  error: (options?: GetOptions) => get("session-start-error", options),
  dismiss: (options?: GetOptions) => get("session-start-dismiss", options),
  unknown: (options?: GetOptions) => get("session-start-unknown", options),
  /**
   * A taken branch's **Add another agent on this branch** (`#start-tab` 7/8) — the pane's add-agent
   * choice: the same start again as `work_on_selected_branch` on the owned branch, sharing the owner's
   * worktree. Handed off as a new start.
   */
  retryOnExistingBranch: (options?: GetOptions) => get("session-start-retry-existing-branch", options),
  /**
   * A taken branch's **Switch to the existing session** (`#start-tab` 7/8): opens the session that owns
   * the branch; starts nothing.
   */
  switchToBranchOwner: (options?: GetOptions) => get("session-start-conflict-switch", options),
  /** The taken branch's new-name field, next to its **Use a different branch name** (`#start-tab` 8/8). */
  renameBranchInput: (options?: GetOptions) => get("session-start-conflict-rename-input", options),
  /**
   * A taken branch's **Use a different branch name** (`#start-tab` 7/8): the same start again on a new
   * branch named `branchName`, handed off as a new start.
   */
  retryOnBranchNamed(branchName: string) {
    get("session-start-conflict-rename-input").clear().type(branchName);
    get("session-start-conflict-rename").click();
  },
  /** A handed-off start's retry without tmux, offered when the target has none (`#start-tab` 7/8). */
  retryWithoutTmux: (options?: GetOptions) => get("session-start-retry-without-tmux", options),
  /** The passphrase prompt the host application provides, as the spec's double renders it. */
  passphrasePrompt: (options?: GetOptions) => get("start-passphrase-prompt-double", options),
  /** Assert the start's view is not shown. */
  expectNoView() {
    byTestId("session-start-view").should("not.exist");
  },
};
