import type React from "react";
import { inputClass, labelClass } from "./createSessionFormStyles";
import type { ShellDirectory, ShellTerminal } from "./newSessionModalRequest";

export interface NewSessionModalShellFieldsProps {
  /** Where the shell session runs: the home directory, a new worktree or an existing one. */
  directory: ShellDirectory;
  onChooseDirectory: (kind: "home" | "new-worktree" | "existing-worktree") => void;
  /** The new worktree's branch name; blank lets the daemon generate one. */
  branchName: string;
  onChooseBranchName: (name: string) => void;
  /** The host's worktrees for the project (`ListWorktreesForProject`), for the existing choice. */
  worktrees: readonly { path: string; branchLabel: string }[];
  /** False on a derived host, where existing worktrees cannot be listed or adopted. */
  existingWorktreeAvailable: boolean;
  /** Picks the existing worktree the session runs in, by its path. */
  onChooseWorktree: (path: string) => void;
  /** What the session's tab runs: the login shell or a fresh tmux session. */
  terminal: ShellTerminal;
  onChooseTerminal: (kind: "bash" | "tmux") => void;
  /** The tmux session a tmux tab creates, when the operator named one. */
  tmuxName: string;
  onChooseTmuxName: (name: string) => void;
}

const DIRECTORY_OPTIONS: { value: "home" | "new-worktree" | "existing-worktree"; label: string }[] = [
  { value: "home", label: "Home directory" },
  { value: "new-worktree", label: "New worktree" },
  { value: "existing-worktree", label: "Existing worktree" },
];

/**
 * The Shell kind's fields (n34): a directory and the terminal the session's tab runs — no prompt,
 * no agent, no branch of the Coding kind's.
 *
 * Feature: docs/ft/web/1-WIP/PRD-2026-12-03-new-session-modal.md § Web — NewSessionModal (7)
 */
export function NewSessionModalShellFields({
  directory,
  onChooseDirectory,
  branchName,
  onChooseBranchName,
  worktrees,
  existingWorktreeAvailable,
  onChooseWorktree,
  terminal,
  onChooseTerminal,
  tmuxName,
  onChooseTmuxName,
}: NewSessionModalShellFieldsProps): React.ReactElement {
  return (
    <>
      <div className="grid grid-cols-2 gap-3">
        <div>
          <label className={labelClass} htmlFor="new-session-modal-shell-directory">
            Directory
          </label>
          <select
            id="new-session-modal-shell-directory"
            data-testid="new-session-modal-shell-directory"
            className={inputClass}
            value={directory.kind}
            onChange={(e) => onChooseDirectory(e.target.value as ShellDirectory["kind"])}
          >
            {DIRECTORY_OPTIONS.map((option) => (
              <option
                key={option.value}
                value={option.value}
                disabled={option.value === "existing-worktree" && !existingWorktreeAvailable}
              >
                {option.label}
                {option.value === "existing-worktree" && !existingWorktreeAvailable ? " — daemons only" : ""}
              </option>
            ))}
          </select>
        </div>
        {directory.kind === "new-worktree" && (
          <div>
            <label className={labelClass} htmlFor="new-session-modal-shell-branch">
              Branch name
            </label>
            <input
              id="new-session-modal-shell-branch"
              data-testid="new-session-modal-branch-input"
              className={inputClass}
              value={branchName}
              placeholder="Generated when blank"
              onChange={(e) => onChooseBranchName(e.target.value)}
            />
          </div>
        )}
        {directory.kind === "existing-worktree" && (
          <div>
            <label className={labelClass} htmlFor="new-session-modal-shell-worktree">
              Worktree
            </label>
            <select
              id="new-session-modal-shell-worktree"
              data-testid="new-session-modal-shell-worktree"
              className={inputClass}
              value={directory.path}
              onChange={(e) => onChooseWorktree(e.target.value)}
            >
              <option value="">Choose a worktree</option>
              {worktrees.map((worktree) => (
                <option key={worktree.path} value={worktree.path}>
                  {worktree.branchLabel === "" ? worktree.path : `${worktree.branchLabel} (${worktree.path})`}
                </option>
              ))}
            </select>
          </div>
        )}
        <div>
          <label className={labelClass} htmlFor="new-session-modal-shell-terminal">
            Terminal
          </label>
          <select
            id="new-session-modal-shell-terminal"
            data-testid="new-session-modal-shell-terminal"
            className={inputClass}
            value={terminal.kind}
            onChange={(e) => onChooseTerminal(e.target.value as "bash" | "tmux")}
          >
            <option value="bash">Bash</option>
            <option value="tmux">tmux</option>
          </select>
        </div>
        {terminal.kind === "tmux" && (
          <div>
            <label className={labelClass} htmlFor="new-session-modal-shell-tmux-name">
              tmux session name
            </label>
            <input
              id="new-session-modal-shell-tmux-name"
              data-testid="new-session-modal-shell-tmux-name"
              className={inputClass}
              value={tmuxName}
              onChange={(e) => onChooseTmuxName(e.target.value)}
            />
          </div>
        )}
      </div>
    </>
  );
}
