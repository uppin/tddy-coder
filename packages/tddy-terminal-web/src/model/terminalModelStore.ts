/**
 * Where a terminal's state lives, apart from the component that renders it: one model per
 * `sessionId/terminalId`, holding the terminal's feed subscription, its live and history-page
 * engines (buffer, scrollback, modes) and the viewport it was left at. A model outlives its view —
 * the view is destroyed when the terminal loses its {@link TerminalViewSlots} slot — and lives until
 * its owner (the component that opened its stream) releases it.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-11-terminal-view-cap.md
 */

import { createContext, useContext, useEffect, useState } from "react";
import { TerminalStreamOffset } from "../lib/terminalStreamOffset";
import { createOsc52Recognizer } from "../lib/osc52";
import { copyToClipboard } from "../lib/clipboard";
import type { TerminalFeed, TerminalFrame } from "tddy-client-web/connections/terminal";
import { dHistory } from "../session/sessionDiagnostics";
import { xtermEngine } from "../engine/xtermEngine";
import type { TerminalEngine, TerminalEngineFactory } from "../engine/TerminalEngine";

/** A terminal's identity across views: its session and its terminal id (`""` is the Agent's). */
export type TerminalModelKey = string & { readonly __terminalModelKey: unique symbol };

export function terminalModelKey(sessionId: string, terminalId: string): TerminalModelKey {
  // A separator a session or terminal id cannot carry keeps `s1=""`+`t="2+x"` from colliding with
  // `s1="2"`+`t="+x"`.
  return `${sessionId}\u0000${terminalId}` as TerminalModelKey;
}

/** The `sessionId` and `terminalId` halves of a model key (neither half carries the separator). */
export function terminalModelKeyParts(key: TerminalModelKey): {
  sessionId: string;
  terminalId: string;
} {
  const separator = key.indexOf("\u0000");
  return { sessionId: key.slice(0, separator), terminalId: key.slice(separator + 1) };
}

/** Where a view last left the live viewport: a top-based line, or following the live tip. */
export type RememberedViewport = number | "bottom";

/**
 * Normal-screen scrollback lines the live terminal keeps, so the wheel scrolls it natively. The
 * alternate screen never adds to it. Older output stays one toggle away on the history page.
 */
export const LIVE_SCROLLBACK = 10_000;

/** Scrollback lines retained by the older-history page terminal (large enough to hold a full session). */
export const PAGE_SCROLLBACK = 50_000;

/**
 * The history view's greyish color scheme (also a stopped session's Agent tab), so it never reads as
 * the live terminal. The page's replayed output is desaturated in the view (`HISTORY_FILTER` in
 * `TerminalSession`), which a theme can't do for the SGR colors a program chose.
 */
export const HISTORY_THEME = { background: "#232326", foreground: "#9a9aa0" };

/** The live terminal's scheme, the one an engine-owning `TerminalView` used to create it with. */
const LIVE_ENGINE_THEME = { background: "#1a1b26", foreground: "#a9b1d6" };

/** What one frame told the view that watches the model's feed — the model has already parsed it. */
export type TerminalModelFrameListener = (frame: TerminalFrame) => void;

/** The state the history double-buffer chains its fills from, captured from the feed's frames. */
export interface TerminalHistoryAnchor {
  readonly endOffset: bigint;
  readonly atOldest: boolean;
}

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
  /** Where the history page viewport was when the view last let go of it. */
  readonly pageViewport: RememberedViewport;
  rememberPageViewport(viewport: RememberedViewport): void;

  /** The cumulative output offset the feed has been consumed up to. */
  readonly offset: bigint;
  /** The lazy-history anchor captured from the feed's initial replay frame, once it has arrived. */
  readonly anchor: TerminalHistoryAnchor | null;
  /** Whether any output frame has arrived. */
  readonly receivedFirstFrame: boolean;
  /** Whether the feed's far end is gone for good. */
  readonly ended: boolean;
  /** Whether the older-history page has been forward-filled at least once. */
  readonly pageFilled: boolean;
  /** Called by the history double-buffer once a fill wrote the page terminal. */
  markPageFilled(): void;
  /** A forward-filled history chunk, taken in through the same path as the feed's frames. */
  writePage(data: string | Uint8Array): void;
  /** Every frame, after the model has accounted for it and parsed it into the live engine. */
  onFrame(listener: TerminalModelFrameListener): () => void;
  /** Fires when the feed's far end is gone for good (never later than `feed.ended`). */
  onEnded(listener: () => void): () => void;
}

class OwnedTerminalModel implements TerminalModel {
  readonly key: TerminalModelKey;
  readonly live: TerminalEngine;
  readonly page: TerminalEngine;
  private feedValue: TerminalFeed;
  private offsetValue = 0n;
  private streamOffset = new TerminalStreamOffset(0n);
  private anchorValue: { endOffset: bigint; atOldest: boolean } | null = null;
  private receivedFirst = false;
  private endedValue = false;
  private viewportValue: RememberedViewport = "bottom";
  private pageViewportValue: RememberedViewport = "bottom";
  private pageFilledValue = false;
  private readonly frameListeners = new Set<TerminalModelFrameListener>();
  private readonly endedListeners = new Set<() => void>();
  private released = false;
  /**
   * The terminal's OSC 52 recognizer. Every byte the terminal takes in crosses the model — the
   * feed's frames here, the history page's forward-filled chunks through `writePage` — so the
   * clipboard copy travels with the model, not with whichever view happens to be mounted.
   */
  private readonly osc52Tap = createOsc52Recognizer((text) => void copyToClipboard(text));

  constructor(key: TerminalModelKey, feed: TerminalFeed, makeEngine: TerminalEngineFactory) {
    this.key = key;
    this.feedValue = feed;
    this.live = makeEngine({
      cols: 80,
      rows: 24,
      fontSize: 14,
      theme: LIVE_ENGINE_THEME,
      scrollback: LIVE_SCROLLBACK,
    });
    this.page = makeEngine({
      cols: 80,
      rows: 24,
      fontSize: 14,
      theme: HISTORY_THEME,
      scrollback: PAGE_SCROLLBACK,
    });
    this.subscribeTo(feed);
    this.watchEnded(feed);
  }

  get feed(): TerminalFeed {
    return this.feedValue;
  }

  /** The cumulative output offset the feed has been consumed up to. */
  get offset(): bigint {
    return this.offsetValue;
  }

  /** The lazy-history anchor captured from the feed's initial replay frame, once it has arrived. */
  get anchor(): { endOffset: bigint; atOldest: boolean } | null {
    return this.anchorValue;
  }

  /** Whether any output frame has arrived. */
  get receivedFirstFrame(): boolean {
    return this.receivedFirst;
  }

  /** Whether the feed's far end is gone for good. */
  get ended(): boolean {
    return this.endedValue;
  }

  /** Whether the older-history page has been forward-filled at least once. */
  get pageFilled(): boolean {
    return this.pageFilledValue;
  }

  /** Called by the history double-buffer once a fill wrote the page terminal. */
  markPageFilled(): void {
    this.pageFilledValue = true;
  }

  /** Every frame, after the model has accounted for it and parsed it into the live engine. */
  onFrame(listener: TerminalModelFrameListener): () => void {
    this.frameListeners.add(listener);
    return () => {
      this.frameListeners.delete(listener);
    };
  }

  /** Fires when the feed's far end is gone for good (never later than `feed.ended`). */
  onEnded(listener: () => void): () => void {
    this.endedListeners.add(listener);
    return () => {
      this.endedListeners.delete(listener);
    };
  }

  rememberViewport(viewport: RememberedViewport): void {
    this.viewportValue = viewport;
  }

  get viewport(): RememberedViewport {
    return this.viewportValue;
  }

  rememberPageViewport(viewport: RememberedViewport): void {
    this.pageViewportValue = viewport;
  }

  get pageViewport(): RememberedViewport {
    return this.pageViewportValue;
  }

  /**
   * The terminal's stream was re-opened (a transport blip, a re-attach): consume the new feed with
   * everything held so far — the engines' buffers and the cumulative offset survive the swap, as
   * they did when the subscription lived in the view. The old stream is closed, as the view's
   * cleanup closed it. The re-open's snapshot repaints the live engine from scratch, so the live
   * viewport the last view remembered no longer points at real lines and is forgotten; the page
   * engine is untouched by a snapshot and keeps its memory.
   */
  rewire(feed: TerminalFeed): void {
    if (this.released || feed === this.feedValue) return;
    this.feedValue.stream.close();
    this.feedValue = feed;
    this.streamOffset = new TerminalStreamOffset(this.offsetValue);
    this.viewportValue = "bottom";
    this.subscribeTo(feed);
    this.watchEnded(feed);
  }

  /** The owner is done with this terminal: close its feed's stream and dispose its engines. */
  release(): void {
    if (this.released) return;
    this.released = true;
    this.feedValue.stream.close();
    this.live.dispose();
    this.page.dispose();
  }

  private subscribeTo(feed: TerminalFeed): void {
    feed.stream.onMessage((frame) => this.accept(frame));
  }

  /**
   * The far end going away while no view is mounted must not be lost: the model records it, and
   * the view that renders the "session ended" state reads it — whenever that view next exists.
   */
  private watchEnded(feed: TerminalFeed): void {
    void feed.ended?.then(() => {
      this.endedValue = true;
      for (const listener of [...this.endedListeners]) listener();
    });
  }

  /**
   * The older-history page takes a forward-filled chunk: tapped for OSC 52 like every other byte
   * the terminal takes in, then parsed — whether or not this terminal has a view right now.
   */
  writePage(data: string | Uint8Array): void {
    if (this.released) return;
    this.osc52Tap(data);
    this.page.write(data);
  }

  private accept(frame: TerminalFrame): void {
    if (this.released) return;
    this.receivedFirst = true;
    // Capture the lazy-history anchor from the initial replay frame (endOffset > 0). The anchor
    // drives the forward fill of the older-history terminal.
    if (frame.endOffset > 0n && this.anchorValue === null) {
      this.anchorValue = { endOffset: frame.endOffset, atOldest: frame.atOldest };
      dHistory(
        "lazy history anchor endOffset=%s atOldest=%o key=%s",
        frame.endOffset.toString(),
        frame.atOldest,
        this.key,
      );
    }
    // Advance the cumulative output offset the forward fill is bounded by.
    this.offsetValue = this.streamOffset.accept(frame);
    // The engine exists from the moment the model does: output is parsed with or without a view.
    this.osc52Tap(frame.data);
    this.live.write(frame.data);
    for (const listener of [...this.frameListeners]) listener(frame);
  }
}

export class TerminalModelStore {
  private readonly models = new Map<TerminalModelKey, OwnedTerminalModel>();
  private readonly listeners = new Set<() => void>();

  constructor(private readonly makeEngine?: TerminalEngineFactory) {}

  /**
   * The model for `key`, created on first acquire: it subscribes to `feed` once and parses every
   * frame into its engines from then on, with or without a view. A second acquire with the same
   * feed returns the same model; with a re-opened stream's new feed it rewires the model onto it,
   * keeping its engines' buffers.
   */
  acquire(key: TerminalModelKey, feed: TerminalFeed): TerminalModel {
    const existing = this.models.get(key);
    if (existing) {
      existing.rewire(feed);
      return existing;
    }
    const model = new OwnedTerminalModel(key, feed, this.makeEngine ?? xtermEngine);
    this.models.set(key, model);
    this.notify();
    return model;
  }

  get(key: TerminalModelKey): TerminalModel | undefined {
    return this.models.get(key);
  }

  /** The owner is done with `key`: close its feed's stream and dispose its engines. */
  release(key: TerminalModelKey): void {
    const model = this.models.get(key);
    if (!model) return;
    this.models.delete(key);
    model.release();
    this.notify();
  }

  /** How many models are held. */
  get size(): number {
    return this.models.size;
  }

  /** Fires whenever a model is acquired or released; returns the unsubscribe. */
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

/** The page's store; a test or a story provides its own. */
export const TerminalModelStoreContext = createContext<TerminalModelStore>(new TerminalModelStore());

export function useTerminalModelStore(): TerminalModelStore {
  return useContext(TerminalModelStoreContext);
}

/**
 * For the component that owns a terminal's stream (it opened the feed): the model for `key`,
 * acquired with `feed` while the component is mounted and released when it unmounts. The view
 * (`TerminalSession` with `modelKey`) may come and go in between without touching the stream.
 *
 * A stream re-open for the same terminal (the feed's identity changing under a stable key) is
 * acquired again: the model is rewired onto the new feed instead of discarded — the buffer a
 * re-open's snapshot repaints over is the one the terminal already had.
 */
export function useOwnedTerminalModel(key: TerminalModelKey, feed: TerminalFeed): TerminalModel | null {
  const store = useTerminalModelStore();
  const [model, setModel] = useState<TerminalModel | null>(() => store.get(key) ?? null);
  useEffect(() => {
    setModel(store.acquire(key, feed));
  }, [store, key, feed]);
  useEffect(() => {
    // The stream's lifetime belongs to the owner: releasing here is what closes it, whether or not
    // the terminal ever had a view.
    return () => store.release(key);
  }, [store, key]);
  return model;
}
