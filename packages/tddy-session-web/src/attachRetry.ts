/**
 * The bounded backoff behind a re-attach: a failed `ConnectSession`, or a live session whose
 * terminal feed dropped, is attached again after a delay that doubles from the shared
 * reconnect backoff's `firstMs` to its `maxMs` (`reconnectBackoff.ts`, the same shape
 * `sessionManager.ts` retries a failed `WatchSessions` stream with).
 *
 * This is a retry, not a fallback: it re-issues the same attach, and it is bounded. At most
 * {@link MAX_ATTACH_RETRY_ATTEMPTS} retries are owed to one session's consecutive failures;
 * past that the tracker is exhausted, the attach claim stays held, and the failure stays on
 * the attachment's `error` status instead of spinning a `ConnectSession` per delay. A success
 * resets the tracker, so the next failure episode starts again at `firstMs`.
 *
 * Pure and timer-free: the caller (the drawer's attach-claims hook) owns the timer and asks
 * this tracker for the delay, and asks {@link AttachRetryTracker.shouldRetry} — with the
 * selection, liveness and visibility it owns — whether a due retry may still fire. A retry
 * stops when the attach succeeds, the session is deselected, the session is no longer live,
 * or the tab is hidden.
 */

import {
  DEFAULT_RECONNECT_BACKOFF,
  nextReconnectDelay,
  type ReconnectBackoff,
} from "./reconnectBackoff";

export const MAX_ATTACH_RETRY_ATTEMPTS = 5;

export interface AttachRetryContext {
  /** The session the owed retry would attach. */
  sessionId: string;
  /** The session the operator currently has selected; `null` when none is. */
  selectedSessionId: string | null;
  /** Whether the session is still live in the list. */
  isLive: boolean;
  /** Whether the tab is visible. */
  isVisible: boolean;
}

export class AttachRetryTracker {
  private readonly backoff: ReconnectBackoff;
  private readonly maxAttempts: number;
  private sessionId: string | null = null;
  private failures = 0;
  private nextDelayMs: number;

  constructor(
    backoff: ReconnectBackoff = DEFAULT_RECONNECT_BACKOFF,
    maxAttempts: number = MAX_ATTACH_RETRY_ATTEMPTS,
  ) {
    this.backoff = backoff;
    this.maxAttempts = maxAttempts;
    this.nextDelayMs = backoff.firstMs;
  }

  /** The session a retry is currently owed to, or `null` when none is. */
  get pendingSessionId(): string | null {
    return this.sessionId;
  }

  /** How many consecutive failures the pending session has recorded. */
  get attempts(): number {
    return this.failures;
  }

  /** Whether the pending session has spent its bounded retries. */
  get exhausted(): boolean {
    return this.sessionId !== null && this.failures > this.maxAttempts;
  }

  /**
   * Record a failed attach (or a dropped feed that owes a re-attach) for `sessionId` and
   * answer the delay before the next attempt, or `null` when the bound is spent. A failure
   * for a different session starts that session's episode from `firstMs`.
   */
  recordFailure(sessionId: string): number | null {
    if (this.sessionId !== sessionId) {
      this.sessionId = sessionId;
      this.failures = 0;
      this.nextDelayMs = this.backoff.firstMs;
    }
    this.failures += 1;
    if (this.failures > this.maxAttempts) return null;
    const delay = this.nextDelayMs;
    this.nextDelayMs = nextReconnectDelay(this.nextDelayMs, this.backoff);
    return delay;
  }

  /** A landed attach resets the episode: the next failure starts again at `firstMs`. */
  recordSuccess(sessionId: string): void {
    if (this.sessionId !== sessionId) return;
    this.sessionId = null;
    this.failures = 0;
    this.nextDelayMs = this.backoff.firstMs;
  }

  /** Forget any owed retry, for `sessionId` when named, or for whichever session is pending. */
  cancel(sessionId?: string): void {
    if (sessionId !== undefined && this.sessionId !== sessionId) return;
    this.sessionId = null;
    this.failures = 0;
    this.nextDelayMs = this.backoff.firstMs;
  }

  /** Whether a due retry may still fire, read off the caller's selection, list and tab. */
  shouldRetry(context: AttachRetryContext): boolean {
    if (this.sessionId === null || this.sessionId !== context.sessionId) return false;
    if (this.failures === 0 || this.exhausted) return false;
    if (context.selectedSessionId !== context.sessionId) return false;
    if (!context.isLive) return false;
    if (!context.isVisible) return false;
    return true;
  }
}
