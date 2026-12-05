/**
 * The shared reconnect backoff: a delay that doubles from `firstMs` to `maxMs`.
 *
 * One definition for every bounded retry in this package — the `WatchSessions` stream's
 * reconnect (`sessionManager.ts`, which re-exports it as `WatchReconnect`) and the attach
 * retry (`attachRetry.ts`) — so the two cannot drift into different retry shapes.
 */

export interface ReconnectBackoff {
  firstMs: number;
  maxMs: number;
}

export const DEFAULT_RECONNECT_BACKOFF: ReconnectBackoff = { firstMs: 1000, maxMs: 30_000 };

/** The delay after `currentMs`: double it, capped at the backoff's `maxMs`. */
export function nextReconnectDelay(currentMs: number, backoff: ReconnectBackoff): number {
  return Math.min(currentMs * 2, backoff.maxMs);
}
