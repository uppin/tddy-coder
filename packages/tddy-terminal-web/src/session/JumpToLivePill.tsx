/**
 * "Jump to live ↓": shown on the live pane while its viewport is scrolled up into the scrollback,
 * so output that keeps arriving below is one click away. Clicking it returns to the bottom.
 *
 * Docs: packages/tddy-terminal-web/docs/terminal-session.md
 */

export interface JumpToLivePillProps {
  /** Whether the live viewport is above the bottom. */
  readonly visible: boolean;
  /** Return the live viewport to the bottom. */
  readonly onJump: () => void;
}

export const JUMP_TO_LIVE_TEST_ID = "jump-to-live";

export function JumpToLivePill({ visible, onJump }: JumpToLivePillProps) {
  void visible;
  void onJump;
  // TODO(live-scrollback): implement
  return null;
}
