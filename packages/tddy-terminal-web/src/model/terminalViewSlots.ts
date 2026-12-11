/**
 * Which terminals have a rendered view: at most {@link TERMINAL_VIEW_CAP} across every attached
 * session and tab, chosen least-recently-shown. A terminal without a slot keeps its model (and its
 * stream) in the {@link TerminalModelStore}; only its view — DOM and GPU renderer — is gone.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-11-terminal-view-cap.md
 */

import { createContext, useContext } from "react";
import type { TerminalModelKey } from "./terminalModelStore";

/** How many terminals may have a rendered view at once. */
export const TERMINAL_VIEW_CAP = 4;

export class TerminalViewSlots {
  constructor(readonly capacity: number = TERMINAL_VIEW_CAP) {}

  /**
   * `key` is being shown: it holds a slot and becomes the most recently shown. Returns the key that
   * lost its slot to make room, or `null` when none had to.
   */
  show(key: TerminalModelKey): TerminalModelKey | null {
    void key;
    // TODO(view-cap): implement
    throw new Error("TODO(view-cap): TerminalViewSlots.show is not implemented");
  }

  /** Whether `key` holds a slot. */
  holds(key: TerminalModelKey): boolean {
    void key;
    // TODO(view-cap): implement
    throw new Error("TODO(view-cap): TerminalViewSlots.holds is not implemented");
  }

  /** The keys holding a slot, least recently shown first. */
  get granted(): readonly TerminalModelKey[] {
    // TODO(view-cap): implement
    throw new Error("TODO(view-cap): TerminalViewSlots.granted is not implemented");
  }

  /** `key` is gone (its owner released it): drop its slot without granting one to anybody. */
  forget(key: TerminalModelKey): void {
    void key;
    // TODO(view-cap): implement
    throw new Error("TODO(view-cap): TerminalViewSlots.forget is not implemented");
  }

  /** Called after every change of who holds a slot; returns the unsubscribe. */
  subscribe(listener: () => void): () => void {
    void listener;
    // TODO(view-cap): implement
    throw new Error("TODO(view-cap): TerminalViewSlots.subscribe is not implemented");
  }
}

/** The page's slots; a test or a story provides its own. */
export const TerminalViewSlotsContext = createContext<TerminalViewSlots>(new TerminalViewSlots());

/**
 * Whether the terminal `key` may render its view. While `shown`, it takes a slot (becoming the most
 * recently shown); it keeps a slot it holds until another terminal takes it.
 */
export function useTerminalViewSlot(key: TerminalModelKey, shown: boolean): boolean {
  void useContext(TerminalViewSlotsContext);
  void key;
  void shown;
  // TODO(view-cap): implement
  return true;
}
