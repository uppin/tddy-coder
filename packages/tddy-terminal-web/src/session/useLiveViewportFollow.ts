import type { RefObject } from "react";
import type { TerminalViewHandle } from "../terminal/types";

/**
 * Whether the live terminal's viewport is scrolled up into its scrollback, re-read on every scroll
 * and after every parsed write; and the way back to the bottom. New output never moves a scrolled-up
 * viewport (the emulator keeps it where the operator put it); this only reports it.
 */
export interface LiveViewportFollow {
  readonly scrolledUp: boolean;
  readonly jumpToLive: () => void;
}

export function useLiveViewportFollow(
  termRef: RefObject<TerminalViewHandle | null>,
  ready: boolean,
): LiveViewportFollow {
  void termRef;
  void ready;
  // TODO(live-scrollback): implement
  return { scrolledUp: false, jumpToLive: () => {} };
}
