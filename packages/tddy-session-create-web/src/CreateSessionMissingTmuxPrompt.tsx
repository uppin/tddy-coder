export interface CreateSessionMissingTmuxPromptProps {
  /** The target the refused start named, as the operator knows it (its alias or workspace). */
  targetLabel: string;
  /** Retry the same start once with `run_in_tmux = false`. */
  onStartWithoutTmux: () => void;
  /** Start nothing; the form stays as filled. */
  onCancel: () => void;
}

/**
 * The prompt a target start meets when the target has no tmux (`#target-tmux-default` 2/2):
 * the daemon refused the start naming tmux, so the operator chooses — start without tmux, or
 * cancel and install tmux on the target first. Rendered by the pane only for that refusal on a
 * start that did not explicitly opt out.
 */
export function CreateSessionMissingTmuxPrompt({
  targetLabel,
  onStartWithoutTmux,
  onCancel,
}: CreateSessionMissingTmuxPromptProps) {
  return (
    <div data-testid="create-session-missing-tmux-prompt" role="alertdialog">
      <p>
        The target {targetLabel} has no tmux, so this session cannot run in tmux there. Start
        without tmux, or cancel and install tmux on {targetLabel} first.
      </p>
      <button
        type="button"
        data-testid="create-session-start-without-tmux"
        onClick={onStartWithoutTmux}
      >
        Start without tmux
      </button>
      <button type="button" data-testid="create-session-missing-tmux-cancel" onClick={onCancel}>
        Cancel
      </button>
    </div>
  );
}
