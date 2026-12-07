/**
 * `SessionRuntimeRegistry` — the per-session runtime store that keeps one mounted terminal per
 * attached session and survives focus switches. A backgrounded session's runtime stays alive
 * (receiving bytes) until it is explicitly disconnected; there is no auto-eviction cap.
 *
 * Observable store (subscribe/notify, snapshot cached for `useSyncExternalStore`); no React or RPC
 * dependency of its own — those are fed in by the screen — so it is unit-testable in isolation.
 *
 * The connection fields (`connection`, `hint`, `room`) are optional so the store remains usable in
 * isolation tests that only exercise focus/eviction/byte accounting. The screen populates them from
 * the attach — the connection the host opened, and the routing hint it was opened with — and the
 * runtime layer renders each attached session's terminal from them.
 *
 * The registry **owns** each runtime's session connection: a runtime outlives the focus that
 * created it, so nothing else is in a position to release one. Evicting a runtime, or replacing its
 * connection on re-attach, closes the connection that goes — without that, every re-attach would
 * leave a joined room nobody will ever disconnect.
 *
 * Changeset: `2026-07-12-fast-session-change`
 * Feature: `docs/ft/web/session-drawer.md#fast-session-change` (req 2, 3)
 */

import type { ByteDelta } from "tddy-terminal-web";
import type { SessionAttachmentHint, SessionConnection } from "tddy-client-web/connections/session";

export interface SessionRuntimeState {
  readonly sessionId: string;
  /** True while the session's connection + terminal are attached (mounted). */
  attached: boolean;
  /** The session's own connection — its RPC route, its capabilities and its live status. Which
   *  terminal component the runtime layer renders is derived from the capabilities, never from a
   *  status string. */
  connection?: SessionConnection;
  /** How the daemon said to reach this session — read by the screens whose chat panels join the
   *  session's room as a participant of their own. */
  hint?: SessionAttachmentHint;
  /** Cumulative bytes received over the session's LiveKit transport. */
  bytesIn: number;
  /** Cumulative bytes sent over the session's LiveKit transport. */
  bytesOut: number;
  /** Epoch-ms of the most recent `DataReceived` event, or `null` when none has arrived yet. */
  lastDataReceivedAt: number | null;
  /** Types text into this session's Agent terminal (no newline appended). Registered by the
   *  session's terminal once mounted, so the inspector's Files tab can insert an uploaded file's
   *  host path into the focused session's terminal via a click/tap. `undefined` until the terminal
   *  registers it (or for a non-interactive runtime). */
  insertInput?: (text: string) => void;
}

/** Connection-only patch applied when an attach resolves for an existing runtime. */
export interface SessionRuntimeConnection {
  connection: SessionConnection;
  hint: SessionAttachmentHint;
}

export interface ByteSample {
  bytesIn: number;
  bytesOut: number;
  /** Epoch-ms when the sample was observed. */
  at: number;
}

/** The terminal's `onBytes` event, owned by `tddy-terminal-web`. */
export type { ByteDelta };

/**
 * Bind an `onBytes` sink to one session's runtime. Each call folds the delta into the registry's
 * cumulative counters and stamps `lastDataReceivedAt` from `now()` (default {@link Date.now}). This
 * is the bridge the terminal fires per output chunk / input yield so a backgrounded session's byte
 * counters keep ticking in the inspector.
 */
export function makeByteTap(
  registry: SessionRuntimeRegistry,
  sessionId: string,
  now: () => number = () => Date.now(),
): (delta: ByteDelta) => void {
  return (delta: ByteDelta) => {
    registry.recordBytes(sessionId, {
      bytesIn: delta.bytesIn ?? 0,
      bytesOut: delta.bytesOut ?? 0,
      at: now(),
    });
  };
}

export class SessionRuntimeRegistry {
  private readonly runtimeBySessionId = new Map<string, SessionRuntimeState>();
  private focusedId: string | null = null;
  private readonly listeners = new Set<() => void>();
  /** Cached snapshot of `runtimes` for `useSyncExternalStore` (rebuilt only on `notify`). */
  private cachedRuntimes: SessionRuntimeState[] = [];

  /** Add (or replace) a session's runtime state. Does not change focus. */
  add(sessionId: string, state: SessionRuntimeState): void {
    this.releaseConnection(this.runtimeBySessionId.get(sessionId), state.connection);
    this.runtimeBySessionId.set(sessionId, state);
    if (this.focusedId === null) this.focusedId = sessionId;
    this.notify();
  }

  /** Patch an existing runtime's connection (from a re-attach) without resetting byte counters.
   *  The connection it replaces is closed. No-op when the session has no runtime. */
  updateConnection(sessionId: string, conn: SessionRuntimeConnection): void {
    const state = this.runtimeBySessionId.get(sessionId);
    if (!state) return;
    this.releaseConnection(state, conn.connection);
    this.runtimeBySessionId.set(sessionId, {
      ...state,
      connection: conn.connection,
      hint: conn.hint,
    });
    this.notify();
  }

  /** Close `previous`'s connection unless `replacement` is the very same one — a re-attach that
   *  resolved to the connection already held must not close the connection it is installing. */
  private releaseConnection(
    previous: SessionRuntimeState | undefined,
    replacement: SessionConnection | undefined,
  ): void {
    const held = previous?.connection;
    if (held && held !== replacement) held.close();
  }

  /** Register the session's terminal text-insert function (captured from the mounted terminal), so
   *  the Files-tab Insert/tap route can reach the focused session's terminal. No-op when the session
   *  has no runtime. `insertInput` is not part of the `runtimes` snapshot, so no notify is needed. */
  setInsertInput(sessionId: string, insertInput: (text: string) => void): void {
    const state = this.runtimeBySessionId.get(sessionId);
    if (!state) return;
    state.insertInput = insertInput;
  }

  /** Focus a session's runtime. The previously focused runtime stays mounted (backgrounded). */
  focus(sessionId: string): void {
    if (!this.runtimeBySessionId.has(sessionId)) return;
    this.focusedId = sessionId;
    this.notify();
  }

  /** Explicitly disconnect (evict) a session's runtime, releasing its connection. Other runtimes
   *  are unaffected. */
  disconnect(sessionId: string): void {
    this.releaseConnection(this.runtimeBySessionId.get(sessionId), undefined);
    this.runtimeBySessionId.delete(sessionId);
    if (this.focusedId === sessionId) this.focusedId = null;
    this.notify();
  }

  /**
   * Release **every** runtime's connection and drop them all — what the owning screen owes on
   * unmount.
   *
   * The registry is held in the screen's own ref, so a route change takes the whole store with it.
   * Without this, each session it was holding would keep a joined LiveKit room and a
   * self-rescheduling token-refresh timer alive for the life of the page: nothing else has a
   * reference left to close them with. `useCommonRoom` used to disconnect its room in an effect
   * cleanup for exactly this reason; owning the connection moved that obligation here.
   */
  closeAll(): void {
    for (const state of this.runtimeBySessionId.values()) state.connection?.close();
    this.runtimeBySessionId.clear();
    this.focusedId = null;
    this.notify();
  }

  /** The focused session id, or `null` when no runtime is focused. */
  get focusedSessionId(): string | null {
    return this.focusedId;
  }

  /** A runtime state by session id, or `undefined` when not mounted. */
  get(sessionId: string): SessionRuntimeState | undefined {
    return this.runtimeBySessionId.get(sessionId);
  }

  /** All mounted runtimes (focused first, then the rest in insertion order). */
  get runtimes(): SessionRuntimeState[] {
    return this.cachedRuntimes;
  }

  /**
   * The registry's non-secret slice, as the app debug state reader reads it (`#app-debug` n4):
   * which sessions are mounted, which is focused, and each one's byte counters. The connections
   * and callbacks are deliberately left out — routing internals and live handles are not a
   * non-secret slice.
   */
  debugState(): {
    focusedSessionId: string | null;
    runtimes: ReadonlyArray<{
      sessionId: string;
      attached: boolean;
      bytesIn: number;
      bytesOut: number;
      lastDataReceivedAt: number | null;
    }>;
  } {
    return {
      focusedSessionId: this.focusedId,
      runtimes: this.runtimes.map((runtime) => ({
        sessionId: runtime.sessionId,
        attached: runtime.attached,
        bytesIn: runtime.bytesIn,
        bytesOut: runtime.bytesOut,
        lastDataReceivedAt: runtime.lastDataReceivedAt,
      })),
    };
  }

  private rebuildRuntimes(): void {
    const focused = this.focusedId;
    const entries = Array.from(this.runtimeBySessionId.values());
    if (focused && this.runtimeBySessionId.has(focused)) {
      const head = this.runtimeBySessionId.get(focused)!;
      this.cachedRuntimes = [head, ...entries.filter((r) => r.sessionId !== focused)];
    } else {
      this.cachedRuntimes = entries;
    }
  }

  /** Update a (background or focused) runtime's byte counters. `lastDataReceivedAt` tracks inbound
   *  data only, so it is stamped from `sample.at` solely when the sample carries received bytes. */
  recordBytes(sessionId: string, sample: ByteSample): void {
    const state = this.runtimeBySessionId.get(sessionId);
    if (!state) return;
    state.bytesIn += sample.bytesIn;
    state.bytesOut += sample.bytesOut;
    // "last data received" tracks inbound only — a pure-outbound event (user input) must not reset it.
    if (sample.bytesIn > 0) state.lastDataReceivedAt = sample.at;
    this.notify();
  }

  subscribe(listener: () => void): () => void {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  private notify(): void {
    this.rebuildRuntimes();
    for (const listener of this.listeners) listener();
  }
}
