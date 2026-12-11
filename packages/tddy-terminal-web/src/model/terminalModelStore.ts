/**
 * Where a terminal's state lives, apart from the component that renders it: one model per
 * `sessionId/terminalId`, holding the terminal's feed subscription, its live and history-page
 * engines (buffer, scrollback, modes) and the viewport it was left at. A model outlives its view —
 * the view is destroyed when the terminal loses its {@link TerminalViewSlots} slot — and lives until
 * its owner (the component that opened its stream) releases it.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-11-terminal-view-cap.md
 */

import { createContext, useContext } from "react";
import type { TerminalFeed } from "tddy-client-web/connections/terminal";
import type { TerminalEngine, TerminalEngineFactory } from "../engine/TerminalEngine";

/** A terminal's identity across views: its session and its terminal id (`""` is the Agent's). */
export type TerminalModelKey = string & { readonly __terminalModelKey: unique symbol };

export function terminalModelKey(sessionId: string, terminalId: string): TerminalModelKey {
  void sessionId;
  void terminalId;
  // TODO(view-cap): implement
  throw new Error("TODO(view-cap): terminalModelKey is not implemented");
}

/** Where a view last left the live viewport: a top-based line, or following the live tip. */
export type RememberedViewport = number | "bottom";

export interface TerminalModel {
  readonly key: TerminalModelKey;
  readonly feed: TerminalFeed;
  /** The live terminal (n1's bounded scrollback). */
  readonly live: TerminalEngine;
  /** The grey older-history page terminal. */
  readonly page: TerminalEngine;
  /** Where the live viewport was when the view last let go of it. */
  readonly viewport: RememberedViewport;
  rememberViewport(viewport: RememberedViewport): void;
}

export class TerminalModelStore {
  constructor(private readonly makeEngine?: TerminalEngineFactory) {}

  /**
   * The model for `key`, created on first acquire: it subscribes to `feed` once and parses every
   * frame into its engines from then on, with or without a view. A second acquire with the same
   * feed returns the same model.
   */
  acquire(key: TerminalModelKey, feed: TerminalFeed): TerminalModel {
    void key;
    void feed;
    void this.makeEngine;
    // TODO(view-cap): implement
    throw new Error("TODO(view-cap): TerminalModelStore.acquire is not implemented");
  }

  get(key: TerminalModelKey): TerminalModel | undefined {
    void key;
    // TODO(view-cap): implement
    throw new Error("TODO(view-cap): TerminalModelStore.get is not implemented");
  }

  /** The owner is done with `key`: close its feed's stream and dispose its engines. */
  release(key: TerminalModelKey): void {
    void key;
    // TODO(view-cap): implement
    throw new Error("TODO(view-cap): TerminalModelStore.release is not implemented");
  }

  /** How many models are held. */
  get size(): number {
    // TODO(view-cap): implement
    throw new Error("TODO(view-cap): TerminalModelStore.size is not implemented");
  }
}

/** The page's store; a test or a story provides its own. */
export const TerminalModelStoreContext = createContext<TerminalModelStore>(new TerminalModelStore());

export function useTerminalModelStore(): TerminalModelStore {
  return useContext(TerminalModelStoreContext);
}

/**
 * For the component that owns a terminal's stream (it opened the feed): the model for `key`,
 * acquired with `feed` while the component is mounted and released when it unmounts. The view
 * (`TerminalSession` with `modelKey`) may come and go in between without touching the stream.
 */
export function useOwnedTerminalModel(key: TerminalModelKey, feed: TerminalFeed): TerminalModel {
  void useTerminalModelStore();
  void key;
  void feed;
  // TODO(view-cap): implement
  throw new Error("TODO(view-cap): useOwnedTerminalModel is not implemented");
}
