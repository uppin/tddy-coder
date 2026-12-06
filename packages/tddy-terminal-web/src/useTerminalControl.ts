import { useState, useEffect, useCallback, useRef } from "react";
import { Code, ConnectError, type Client } from "@connectrpc/connect";
import { TerminalSessionService } from "tddy-client-web/gen/terminal_session_pb";
import type { ClaimTerminalControlResponse } from "tddy-client-web/gen/terminal_session_pb";
import { getScreenId } from "./lib/screenId";
import { hostNotConnected, rpcFailureText } from "tddy-client-web";
import {
  type TerminalControlState,
  type TerminalControlEventData,
  initialTerminalControlState,
  applyTerminalControlEvent,
} from "./terminalControlState";

// ---------------------------------------------------------------------------
// Session vs ConnectedSession
// ---------------------------------------------------------------------------

type ControlClient = Client<typeof TerminalSessionService>;

/**
 * A reference to a session addressed via the daemon's LiveKit-RPC participant (`daemon-{instanceId}`).
 * Carries the daemon `TerminalSessionService` client used for the daemon-served terminal **output** stream
 * (`streamTerminalOutput`, no token) and as the auto-claim target. You cannot send terminal input on
 * a bare `Session` — input requires a {@link ConnectedSession} (the claim's lease).
 */
export interface Session {
  sessionId: string;
  client: ControlClient;
}

/**
 * A {@link Session} that has been claimed for control — carries the lease token granted by
 * `ClaimTerminalControl`. Produced *only* by a successful claim; `null` while the claim is in flight
 * or was denied. Terminal input (`sendTerminalInput`) is callable exclusively on a `ConnectedSession`,
 * so input can never race the claim: there is no `ConnectedSession` to send with until the claim
 * resolves. Both the auto-claim-on-attach and the explicit steal-claim ("Claim terminal" button)
 * address the same client — the owning daemon's, the registry that arbitrates the session's
 * terminals and re-validates every input chunk — so the token a claim grants is always one the
 * arbitrating lease issued.
 */
export interface ConnectedSession {
  sessionId: string;
  controlToken: string;
}

// ---------------------------------------------------------------------------
// Hook result
// ---------------------------------------------------------------------------

export interface UseTerminalControlResult {
  controlState: TerminalControlState;
  /** The claimed session (lease token in hand), or `null` while the claim is in flight / denied.
   *  Reactive state — the terminal re-renders when the claim resolves, so input gating and the
   *  flush of queued input are driven by this object, not a ref. */
  connected: ConnectedSession | null;
  /** Steal control from the current holder (steal=true ClaimTerminalControl). Never rejects: a
   *  failure is {@link UseTerminalControlResult.claimError}. */
  claim(): Promise<void>;
  /** Why the last manual {@link UseTerminalControlResult.claim} did not take control; `null` while
   *  none has failed. Cleared when a claim is granted or the session changes. */
  claimError: string | null;
  /** Reset state (call when detaching from a session). */
  reset(): void;
}

// ---------------------------------------------------------------------------
// Retry cadence
// ---------------------------------------------------------------------------

const FIRST_RETRY_MS = 1_000;
const RETRY_CAP_MS = 30_000;
/** How long a claim RPC may take before the attempt is failed and retried like any other. */
const CLAIM_TIMEOUT_MS = 10_000;
const CLAIM_TIMED_OUT = "the claim timed out before the daemon answered";

/** The wait before the `attempt`-th retry (attempts are 1-based): double the last wait, capped,
 *  with ±50% jitter so a fleet of screens that all lost the daemon at once do not retry in
 *  lockstep. */
function backoffMs(attempt: number): number {
  const base = Math.min(FIRST_RETRY_MS * 2 ** (attempt - 1), RETRY_CAP_MS);
  return Math.round(base * (0.5 + Math.random()));
}

/** A wait that ends early when `signal` aborts (the effect was torn down); it never rejects. */
function sleepMs(ms: number, signal: AbortSignal): Promise<void> {
  return new Promise((resolve) => {
    const finish = () => {
      clearTimeout(timer);
      signal.removeEventListener("abort", finish);
      resolve();
    };
    const timer = setTimeout(finish, ms);
    signal.addEventListener("abort", finish, { once: true });
  });
}

/**
 * A claim RPC bounded by {@link CLAIM_TIMEOUT_MS}: the daemon's answer must arrive inside the
 * window or the attempt fails with {@link CLAIM_TIMED_OUT} and is retried like any other
 * failure — a hung daemon must not hang the screen. The wire call is aborted at the timeout and
 * at `signal`'s teardown too, where the transport honours it.
 */
async function claimWithTimeout(
  client: ControlClient,
  request: { sessionToken: string; sessionId: string; screenId: string; steal: boolean },
  signal?: AbortSignal,
): Promise<ClaimTerminalControlResponse> {
  const attempt = new AbortController();
  const forwardAbort = () => attempt.abort();
  signal?.addEventListener("abort", forwardAbort, { once: true });
  try {
    return await new Promise<ClaimTerminalControlResponse>((resolve, reject) => {
      let settled = false;
      const settle = (fn: () => void) => {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        fn();
      };
      const timer = setTimeout(() => {
        attempt.abort();
        settle(() => reject(new ConnectError(CLAIM_TIMED_OUT, Code.DeadlineExceeded)));
      }, CLAIM_TIMEOUT_MS);
      client.claimTerminalControl(request, { signal: attempt.signal }).then(
        (resp) => settle(() => resolve(resp)),
        (err) => settle(() => reject(err)),
      );
    });
  } finally {
    signal?.removeEventListener("abort", forwardAbort);
  }
}

// ---------------------------------------------------------------------------
// Claim loop
// ---------------------------------------------------------------------------

/** What the claim loop must respect between attempts, kept current by every state write. */
interface LeaseFacts {
  holderNamed: () => boolean;
  held: () => boolean;
}

/**
 * The auto-claim as a loop: while nobody holds the lease, claim it (`steal:false`) again and
 * again on a capped exponential back-off with jitter, until it is granted. A denial naming a
 * holder stops the loop — a `steal:false` claim cannot win against one; the "Claim terminal"
 * button (steal:true) is the way in, and a free-lease report from the feed restarts the loop.
 * A failure (RPC or the claim's timeout) is said and retried.
 */
async function runAutoClaimLoop(
  sessionId: string,
  sessionToken: string,
  screenId: string,
  client: ControlClient,
  onConnected: (connected: ConnectedSession) => void,
  onState: (s: TerminalControlState) => void,
  leaseFacts: LeaseFacts,
  signal: AbortSignal,
): Promise<void> {
  let attempt = 0;
  while (!signal.aborted && !leaseFacts.held() && !leaseFacts.holderNamed()) {
    attempt += 1;
    try {
      const resp = await claimWithTimeout(
        client,
        { sessionToken, sessionId, screenId, steal: false },
        signal,
      );
      if (signal.aborted) return;
      if (resp.granted) {
        onConnected({ sessionId, controlToken: resp.controlToken });
        onState({ isController: true, holderScreenId: screenId, failure: null });
        return;
      }
      if (resp.currentHolderScreenId !== "") {
        onState({ isController: false, holderScreenId: resp.currentHolderScreenId, failure: null });
        return;
      }
      // A denial that names no holder says nothing about who holds the lease — treated like a
      // failed attempt: said, and retried.
      onState({
        isController: false,
        holderScreenId: "",
        failure: "the daemon denied the claim without naming a holder",
      });
    } catch (err) {
      if (signal.aborted) return;
      onState({ isController: false, holderScreenId: "", failure: rpcFailureText(err) });
    }
    await sleepMs(backoffMs(attempt), signal);
  }
}

// ---------------------------------------------------------------------------
// Lease watch
// ---------------------------------------------------------------------------

/**
 * The lease feed, kept alive for as long as the screen is mounted: a stream that ends — cleanly
 * (the daemon dropped the feed) or with an error — is subscribed again after the same capped
 * exponential back-off with jitter the claim loop uses, instead of leaving the control state
 * stale until a reload.
 */
async function watchControlLease(
  sessionId: string,
  sessionToken: string,
  controlToken: string,
  client: ControlClient,
  onEvent: (event: TerminalControlEventData) => void,
  signal: AbortSignal,
): Promise<void> {
  let attempt = 0;
  while (!signal.aborted) {
    attempt += 1;
    try {
      for await (const event of client.watchTerminalControl(
        { sessionToken, sessionId, controlToken },
        { signal },
      )) {
        // A superseded subscription (a steal-claim minted a new token and this effect was replaced)
        // must not clobber the current state with a stale-token verdict.
        if (signal.aborted) break;
        onEvent({
          holderScreenId: event.holderScreenId,
          youAreController: event.youAreController,
        });
      }
    } catch {
      // A refused or dropped feed is one that ended — subscribed again below.
    }
    if (signal.aborted) return;
    await sleepMs(backoffMs(attempt), signal);
  }
}

// ---------------------------------------------------------------------------
// Hook
// ---------------------------------------------------------------------------

export function useTerminalControl(
  /** The session to claim control for. `null` until the owning daemon client is reachable; the
   *  effect waits until a `Session` is available. Pass the owning daemon's client (not the
   *  selected-daemon client) so a cross-host session's lease is acquired on the host that owns it.
   *  Every claim — the auto-claim and the explicit steal-claim alike — and the lease watch go
   *  through this one client, because the daemon behind it is the registry that arbitrates the
   *  session's terminal input: a claim granted by any other participant's coordinate would hand
   *  back a token that registry never issued, and the arbitrating daemon would then refuse this
   *  screen's typing with "terminal controlled by another screen" while its own lease still names
   *  this screen. */
  session: Session | null,
  sessionToken: string,
): UseTerminalControlResult {
  const sessionId = session?.sessionId ?? null;
  const client = session?.client ?? null;

  const [controlState, setControlState] = useState<TerminalControlState>(
    initialTerminalControlState,
  );
  const [connected, setConnected] = useState<ConnectedSession | null>(null);
  const [claimError, setClaimError] = useState<string | null>(null);
  // Bumped when the lease feed reports the lease free after a holder was named: the claim loop,
  // which stopped because retrying against a holder cannot win, starts again.
  const [claimRunId, setClaimRunId] = useState(0);
  const screenId = getScreenId();

  // Mirrors of the lease facts the claim loop must respect between attempts, kept current by
  // every state write below (synchronously, so an in-flight loop never acts on a stale fact).
  const holderNamedRef = useRef(false);
  const heldRef = useRef(false);
  // Whether the claim loop is between attempts right now, and whether a free-lease report has
  // landed since the running loop last looked — read together when the loop ends, so a free
  // report that races the loop's exit is not lost.
  const claimLoopActiveRef = useRef(false);
  const leaseFreeSeenRef = useRef(false);
  // Mirror of `controlState`, so the feed folds each event into the state as it stands.
  const controlStateRef = useRef(initialTerminalControlState);

  const updateControlState = useCallback((next: TerminalControlState) => {
    holderNamedRef.current = next.holderScreenId !== "" || next.isController;
    if (next.isController) heldRef.current = true;
    controlStateRef.current = next;
    setControlState(next);
  }, []);

  const connect = useCallback((connectedSession: ConnectedSession) => {
    heldRef.current = true;
    setConnected(connectedSession);
  }, []);

  const requestClaimRun = useCallback(() => {
    leaseFreeSeenRef.current = true;
    // A running loop re-checks the lease facts itself when it wakes; only a stopped one needs
    // restarting.
    if (!claimLoopActiveRef.current) setClaimRunId((n) => n + 1);
  }, []);

  const applyLeaseEvent = useCallback(
    (event: TerminalControlEventData) => {
      updateControlState(applyTerminalControlEvent(controlStateRef.current, event));
      if (event.holderScreenId === "" && !event.youAreController) requestClaimRun();
    },
    [updateControlState, requestClaimRun],
  );

  // On session attach (or when the owning client becomes available): drop any stale lease from a
  // previous session so the new session's terminal input never leaks the previous session's token,
  // then claim control (steal=false) — retrying for as long as nobody holds the lease.
  // `connected` stays null until the claim is granted — the terminal gates input on it.
  useEffect(() => {
    if (!sessionId || !client) return;
    holderNamedRef.current = false;
    heldRef.current = false;
    leaseFreeSeenRef.current = false;
    setConnected(null);
    updateControlState(initialTerminalControlState);
    setClaimError(null);
    claimLoopActiveRef.current = true;
    const abortController = new AbortController();

    void runAutoClaimLoop(
      sessionId,
      sessionToken,
      screenId,
      client,
      connect,
      updateControlState,
      { holderNamed: () => holderNamedRef.current, held: () => heldRef.current },
      abortController.signal,
    ).finally(() => {
      claimLoopActiveRef.current = false;
      // A free-lease report may have landed between the loop's last look and this exit — honour
      // it, or a loop stopped by a now-gone holder would stay stopped until a reload.
      if (leaseFreeSeenRef.current && !heldRef.current) setClaimRunId((n) => n + 1);
    });

    return () => {
      abortController.abort();
    };
    // `session` is intentionally decomposed into `sessionId`/`client` so the effect is keyed on the
    // stable primitives, not the `Session` object identity (which the caller rebuilds each render).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sessionId, sessionToken, client, screenId, claimRunId]);

  // Subscribe to lease changes using the token this screen currently holds ("" while it holds none).
  // Keyed on `heldToken` so a steal-claim (which mints a new token) re-subscribes: the daemon
  // re-validates the *current* token, so a post-steal change event reports `youAreController: true`
  // instead of flipping control back against the stale (denied) token — the bug that made the
  // "Claim terminal" click take effect only on the second press. The subscription is also kept
  // alive across feed drops: a stream that ends is subscribed again with back-off.
  const heldToken = connected?.controlToken ?? "";
  useEffect(() => {
    if (!sessionId || !client) return;
    const abortController = new AbortController();

    void watchControlLease(
      sessionId,
      sessionToken,
      heldToken,
      client,
      applyLeaseEvent,
      abortController.signal,
    );

    return () => abortController.abort();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sessionId, sessionToken, client, screenId, heldToken, applyLeaseEvent]);

  const claim = useCallback(async () => {
    if (!sessionId) return;
    setClaimError(null);
    try {
      if (!client) throw hostNotConnected(null);
      const resp = await claimWithTimeout(client, {
        sessionToken,
        sessionId,
        screenId,
        steal: true,
      });
      if (resp.granted) {
        connect({ sessionId, controlToken: resp.controlToken });
        updateControlState({ isController: true, holderScreenId: screenId, failure: null });
        setClaimError(null);
      } else {
        setClaimError(`The daemon did not grant control${resp.currentHolderScreenId ? ` — ${resp.currentHolderScreenId} still holds it` : ""}.`);
      }
    } catch (err) {
      // State remains isController:false and the overlay keeps its button, so the operator may retry.
      setClaimError(rpcFailureText(err));
    }
  }, [sessionId, sessionToken, client, screenId, connect, updateControlState]);

  const reset = useCallback(() => {
    holderNamedRef.current = false;
    heldRef.current = false;
    setConnected(null);
    updateControlState(initialTerminalControlState);
    setClaimError(null);
  }, [updateControlState]);

  return { controlState, connected, claim, claimError, reset };
}
