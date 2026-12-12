/**
 * Which terminals have a rendered view: at most {@link TERMINAL_VIEW_CAP} across every attached
 * session and tab, chosen least-recently-shown. A terminal without a slot keeps its model (and its
 * stream) in the {@link TerminalModelStore}; only its view — DOM and GPU renderer — is gone.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-11-terminal-view-cap.md
 */

import { createContext, useContext, useEffect, useCallback, useSyncExternalStore } from "react";
import type { TerminalModelKey } from "./terminalModelStore";

/** How many terminals may have a rendered view at once. */
export const TERMINAL_VIEW_CAP = 4;

export class TerminalViewSlots {
  /** The keys holding a slot, least recently shown first. */
  private held: TerminalModelKey[] = [];
  private readonly listeners = new Set<() => void>();

  constructor(readonly capacity: number = TERMINAL_VIEW_CAP) {}

  /**
   * `key` is being shown: it holds a slot and becomes the most recently shown. Returns the key that
   * lost its slot to make room, or `null` when none had to.
   */
  show(key: TerminalModelKey): TerminalModelKey | null {
    this.held = this.held.filter((held) => held !== key);
    if (this.held.length < this.capacity) {
      this.held.push(key);
      this.notify();
      return null;
    }
    // The shown terminal never gives way: it takes the newest slot, and the least recently shown
    // one loses its own.
    const evicted = this.held.shift() ?? null;
    this.held.push(key);
    this.notify();
    return evicted;
  }

  /** Whether `key` holds a slot. */
  holds(key: TerminalModelKey): boolean {
    return this.held.includes(key);
  }

  /** The keys holding a slot, least recently shown first. */
  get granted(): readonly TerminalModelKey[] {
    return this.held;
  }

  /** `key` is gone (its owner released it): drop its slot without granting one to anybody. */
  forget(key: TerminalModelKey): void {
    const before = this.held.length;
    this.held = this.held.filter((held) => held !== key);
    if (this.held.length !== before) this.notify();
  }

  /** Called after every change of who holds a slot; returns the unsubscribe. */
  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  private notify(): void {
    for (const listener of [...this.listeners]) listener();
  }
}

/** The page's slots; a test or a story provides its own. */
export const TerminalViewSlotsContext = createContext<TerminalViewSlots>(new TerminalViewSlots());

/**
 * Whether the terminal `key` may render its view. While `shown`, it takes a slot (becoming the most
 * recently shown); it keeps a slot it holds until another terminal takes it.
 *
 * The slot is taken in an effect, so the first render after `shown` turns true reports the slot the
 * terminal already had and the grant lands on the re-render the `show` notifies. When the component
 * using this hook unmounts, a slot it still holds is freed for nobody in particular — its owner is
 * going away, and a slot held by nothing must not throttle the terminals that remain.
 */
export function useTerminalViewSlot(key: TerminalModelKey, shown: boolean): boolean {
  const slots = useContext(TerminalViewSlotsContext);
  useEffect(() => {
    if (shown) slots.show(key);
  }, [slots, key, shown]);
  useEffect(() => () => slots.forget(key), [slots, key]);
  const subscribe = useCallback((listener: () => void) => slots.subscribe(listener), [slots]);
  return useSyncExternalStore(subscribe, () => slots.holds(key));
}
