import { describe, expect, it } from "bun:test";
import { AttachRetryTracker } from "./attachRetry";
import { nextReconnectDelay } from "./reconnectBackoff";

/**
 * The bounded backoff behind the sessions drawer's re-attach (`useSessionsDrawerAttachClaims`):
 * a failed attach, or a dropped terminal feed on a live session, is retried with delays that
 * double and cap, reset on success, and stop when the session is deselected, ends, or the tab
 * hides. The tracker is pure — the hook owns the timer — so the whole bound is pinned here.
 */

const SESSION = "019fc148-ae2c-7363-98a1-269c46f432ce";
const OTHER_SESSION = "01a051f0-482d-7841-927d-a8983d2af9a8";
const FAST_BACKOFF = { firstMs: 100, maxMs: 250 };

function aTracker(maxAttempts = 5) {
  return new AttachRetryTracker(FAST_BACKOFF, maxAttempts);
}

function aContext(overrides: Partial<Parameters<AttachRetryTracker["shouldRetry"]>[0]> = {}) {
  return {
    sessionId: SESSION,
    selectedSessionId: SESSION,
    isLive: true,
    isVisible: true,
    ...overrides,
  };
}

describe("nextReconnectDelay", () => {
  it("doubles the delay and caps it at maxMs", () => {
    // Given the fast backoff the tracker tests use
    // When the delay is advanced repeatedly
    // Then it doubles until the cap, then holds there
    expect(nextReconnectDelay(100, FAST_BACKOFF)).toBe(200);
    expect(nextReconnectDelay(200, FAST_BACKOFF)).toBe(250);
    expect(nextReconnectDelay(250, FAST_BACKOFF)).toBe(250);
  });
});

describe("AttachRetryTracker delays", () => {
  it("doubles the delay from firstMs and caps it at maxMs", () => {
    // Given a tracker on the fast backoff
    const tracker = aTracker(10);

    // When failures keep coming
    const delays = [
      tracker.recordFailure(SESSION),
      tracker.recordFailure(SESSION),
      tracker.recordFailure(SESSION),
      tracker.recordFailure(SESSION),
    ];

    // Then the owed delays double, then hold at the cap
    expect(delays).toEqual([100, 200, 250, 250]);
  });

  it("stops after the bounded number of attempts", () => {
    // Given a tracker bounded to three retries
    const tracker = aTracker(3);

    // When a fourth consecutive failure lands
    tracker.recordFailure(SESSION);
    tracker.recordFailure(SESSION);
    tracker.recordFailure(SESSION);
    const fourth = tracker.recordFailure(SESSION);

    // Then no further retry is owed and a due one may not fire
    expect(fourth).toBeNull();
    expect(tracker.exhausted).toBe(true);
    expect(tracker.shouldRetry(aContext())).toBe(false);
  });

  it("starts a different session's episode at firstMs", () => {
    // Given one session deep into its backoff
    const tracker = aTracker();
    tracker.recordFailure(SESSION);
    tracker.recordFailure(SESSION);

    // When another session fails
    const delay = tracker.recordFailure(OTHER_SESSION);

    // Then its episode starts over
    expect(delay).toBe(100);
    expect(tracker.pendingSessionId).toBe(OTHER_SESSION);
  });
});

describe("AttachRetryTracker reset on success", () => {
  it("resets the backoff so the next failure starts at firstMs", () => {
    // Given a session whose failures have doubled the delay
    const tracker = aTracker();
    tracker.recordFailure(SESSION);
    tracker.recordFailure(SESSION);

    // When its attach lands
    tracker.recordSuccess(SESSION);

    // Then nothing is owed, and the next failure starts at firstMs again
    expect(tracker.pendingSessionId).toBeNull();
    expect(tracker.recordFailure(SESSION)).toBe(100);
  });

  it("ignores a success for a session with no episode", () => {
    // Given a tracker owing a retry to one session
    const tracker = aTracker();
    tracker.recordFailure(SESSION);

    // When a different session's attach lands
    tracker.recordSuccess(OTHER_SESSION);

    // Then the owed retry is untouched
    expect(tracker.pendingSessionId).toBe(SESSION);
    expect(tracker.shouldRetry(aContext())).toBe(true);
  });
});

describe("AttachRetryTracker stop conditions", () => {
  it("allows a due retry for the selected live session on a visible tab", () => {
    // Given a failed attach for the selected session
    const tracker = aTracker();
    tracker.recordFailure(SESSION);

    // When the retry comes due under the operator's current view
    const allowed = tracker.shouldRetry(aContext());

    // Then it may fire
    expect(allowed).toBe(true);
  });

  it("stops when the session is deselected", () => {
    // Given a failed attach for a session
    const tracker = aTracker();
    tracker.recordFailure(SESSION);

    // When the operator has selected another session, or none
    const forOther = tracker.shouldRetry(aContext({ selectedSessionId: OTHER_SESSION }));
    const forNone = tracker.shouldRetry(aContext({ selectedSessionId: null }));

    // Then the retry may not fire
    expect(forOther).toBe(false);
    expect(forNone).toBe(false);
  });

  it("stops when the session has ended", () => {
    // Given a failed attach for a session
    const tracker = aTracker();
    tracker.recordFailure(SESSION);

    // When the list no longer reports it live
    const allowed = tracker.shouldRetry(aContext({ isLive: false }));

    // Then the retry may not fire
    expect(allowed).toBe(false);
  });

  it("stops while the tab is hidden", () => {
    // Given a failed attach for a session
    const tracker = aTracker();
    tracker.recordFailure(SESSION);

    // When the tab is hidden as the retry comes due
    const allowed = tracker.shouldRetry(aContext({ isVisible: false }));

    // Then the retry may not fire
    expect(allowed).toBe(false);
  });

  it("stops once cancelled", () => {
    // Given a failed attach for a session
    const tracker = aTracker();
    tracker.recordFailure(SESSION);

    // When the retry is cancelled
    tracker.cancel(SESSION);

    // Then nothing is owed and nothing may fire
    expect(tracker.pendingSessionId).toBeNull();
    expect(tracker.shouldRetry(aContext())).toBe(false);
  });
});
