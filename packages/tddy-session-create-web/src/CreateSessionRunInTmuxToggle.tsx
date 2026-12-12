export interface CreateSessionRunInTmuxToggleProps {
  /**
   * The operator's tmux choice, tri-state (`#target-tmux-default` 2/2): `undefined` until they
   * touch the toggle, and rendered then by this start's default — on for a start naming a target
   * (the daemon runs such a session in tmux unless told otherwise), off otherwise. `true` and
   * `false` render and send as chosen, across target changes too.
   */
  runInTmux: boolean | undefined;
  setRunInTmux: (runInTmux: boolean) => void;
  /** Whether the start names a target (a derived host): the daemon's tmux default for one is on. */
  namesTarget: boolean;
  /**
   * The placement rules out a tmux-run agent (sandbox, jailed codebase or split placement), so the
   * checkbox is disabled. `useCreateSessionPlacement` owns that rule and clears the choice with it.
   */
  unavailable: boolean;
}

/**
 * "Run the agent in tmux", offered for claude-cli and every CLI harness type (`#tmux-agent` 3/3,
 * docs/ft/daemon/cursor-cli-session.md § tmux mode and its siblings). One control for all of them,
 * so the label, the enable rule and the test id cannot drift between session types.
 */
export function CreateSessionRunInTmuxToggle({
  runInTmux,
  setRunInTmux,
  namesTarget,
  unavailable,
}: CreateSessionRunInTmuxToggleProps) {
  return (
    <div>
      <label className="flex items-center gap-2 text-sm text-muted-foreground">
        <input
          data-testid="create-session-tmux-toggle"
          type="checkbox"
          className="h-4 w-4 rounded border-input"
          checked={runInTmux ?? namesTarget}
          onChange={(e) => setRunInTmux(e.target.checked)}
          disabled={unavailable}
        />
        Run the agent in tmux
      </label>
    </div>
  );
}
