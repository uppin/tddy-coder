import type React from "react";
import type { CreateSessionInitialValues } from "./createSessionPaneProps";
import type { KindStorage } from "./lastUsedKind";

export interface NewSessionModalProps {
  /** The project whose header's "+" opened the modal. */
  projectId: string;
  /** The host the modal opens on — the drawer's selected host; its host picker can change it. */
  daemonInstanceId: string;
  sessionToken: string;
  /**
   * The started session's id: the screen selects and attaches it as a created session. `notice` is
   * set when the session started but something after it did not — a Shell start whose tab failed to
   * open — and says why, for the screen to show once it has left the modal.
   */
  onStarted: (sessionId: string, notice?: string) => void;
  /** Close, Escape, or the backdrop: the screen leaves the modal's route. */
  onClose: () => void;
  /** **More options**: the screen opens the New-session form with these values. */
  onMoreOptions: (values: CreateSessionInitialValues) => void;
  /** Where the last-started kind is remembered; the browser's `localStorage` when absent. */
  kindStorage?: KindStorage | null;
}

/**
 * **NewSessionModal** (n34): the dialog a project header's "+" opens, starting a Coding,
 * Orchestrator, Main checkout or Shell session from one prompt box. Replaces `OrchestratorComposer`.
 *
 * Test ids: `new-session-modal` (the dialog), `new-session-modal-kind-<kind>`,
 * `new-session-modal-input`, `new-session-modal-start`, `new-session-modal-error`,
 * `new-session-modal-close`, `new-session-modal-more-options`, `new-session-modal-agent-select`,
 * `new-session-modal-agent-reason-<sessionType>`, `new-session-modal-branch-input`,
 * `new-session-modal-use-composer`, `new-session-modal-shell-directory`,
 * `new-session-modal-shell-worktree`, `new-session-modal-shell-terminal`,
 * `new-session-modal-shell-tmux-name`; and the field pieces' own
 * `create-session-model-select`, `create-session-effort-select`, `create-session-provider-select`,
 * `create-session-host-select`.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md
 */
export function NewSessionModal(props: NewSessionModalProps): React.ReactElement | null {
  // TODO(n34): implement — the contract is pinned by the NewSessionModal*Acceptance specs.
  void props;
  return null;
}
