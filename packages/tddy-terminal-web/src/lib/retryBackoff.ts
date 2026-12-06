/**
 * The shared back-off behind the retries a screen shows the operator: a delay that doubles from
 * `firstMs` to `maxMs`, with ±50% jitter so a fleet of screens that all lost the daemon at once
 * do not retry in lockstep.
 *
 * One definition for the two operator-visible retries — the terminal claim
 * (`useTerminalControl`) and the session resume (`resumeRetryCycle`) — so the two cannot drift
 * into different retry shapes. The session web's `reconnectBackoff.ts` keeps its deterministic
 * no-jitter shape for the machine-paced retries (`WatchSessions` reconnect, attach retry),
 * whose tests pin exact delays.
 */

export interface RetryBackoff {
  firstMs: number;
  maxMs: number;
}

export const DEFAULT_RETRY_BACKOFF: RetryBackoff = { firstMs: 1_000, maxMs: 30_000 };

/** The wait before the `attempt`-th retry (attempts are 1-based): double the last wait, capped
 *  at `maxMs`, multiplied by a uniform 0.5–1.5 jitter factor. */
export function retryBackoffMs(attempt: number, backoff: RetryBackoff = DEFAULT_RETRY_BACKOFF): number {
  const base = Math.min(backoff.firstMs * 2 ** (attempt - 1), backoff.maxMs);
  return Math.round(base * (0.5 + Math.random()));
}
