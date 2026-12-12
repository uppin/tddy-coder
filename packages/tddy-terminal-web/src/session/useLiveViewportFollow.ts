import { useCallback, useEffect, useState, type RefObject } from "react";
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
  const [scrolledUp, setScrolledUp] = useState(false);

  useEffect(() => {
    if (!ready) return;
    const term = termRef.current;
    if (!term) return;
    const read = () => {
      const scrollbar = term.getScrollbar?.();
      if (!scrollbar) return;
      setScrolledUp(scrollbar.offset < scrollbar.total - scrollbar.len);
    };
    read();
    const scrollSubscription = term.onScroll?.(() => read()) ?? { dispose() {} };
    const writeSubscription = term.onWriteParsed?.(() => read()) ?? { dispose() {} };
    return () => {
      scrollSubscription.dispose();
      writeSubscription.dispose();
    };
  }, [ready, termRef]);

  const jumpToLive = useCallback(() => termRef.current?.scrollToBottom?.(), [termRef]);

  return { scrolledUp, jumpToLive };
}
