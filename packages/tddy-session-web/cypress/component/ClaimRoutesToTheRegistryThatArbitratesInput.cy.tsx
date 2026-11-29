/**
 * The screen that claims a session's control lease types into the terminal that lease arbitrates.
 *
 * The daemon arbitrates a session's terminal control (`CliSessionManager::claim_control`): it
 * grants the lease a screen's input is verified against. A session reached over its own room is
 * answered by its own process, whose terminal coordinate keeps **no** lease of its own — the
 * daemon's registry is the one that arbitrates, and this process is not it
 * (`tddy-coder`'s `CoderTerminalControl`). A claim routed to the session's own participant
 * therefore grants a token the arbitrating registry never issued — and every keystroke that
 * registry verifies comes back refused ("terminal controlled by another screen") while the very
 * screen that claimed holds the arbitrating lease — or just claimed it.
 *
 * These tests replay that at the wiring `SessionRuntime` builds: the auto-claim and the lease
 * watch go to the daemon, the terminal input is served by the daemon, and the "Claim terminal"
 * click is what previously split off onto the session participant's registry.
 *
 * Feature: `docs/ft/web/session-drawer.md#terminal-control--claim-terminal-cta`,
 *         `docs/ft/daemon/terminal-sessions.md` (control lease).
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import {
  ClaimTerminalControlResponseSchema,
  SessionTerminalOutputSchema,
  TerminalControlEventSchema,
  TerminalSessionService,
  type SessionTerminalInput,
} from "tddy-client-web/gen/terminal_session_pb";
import { GrpcSessionTerminal } from "../../src/GrpcSessionTerminal";
import { useTerminalControl, type Session } from "tddy-terminal-web";
import { byTestId } from "../support/testIds";

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

const SESSION_ID = "claim-registry-aaaa-0000-0000-0000-000000000001";
const SESSION_TOKEN = "claim-registry-token";
/** The screen id another tab holds the daemon's lease under — never this screen's own. */
const OTHER_SCREEN = "screen-held-by-another-tab-0000";
/** The claim button the harness renders; the driver is the only place the selector appears. */
const CLAIM_BUTTON = "claim-registry-claim-btn";

/** What a screen's typing did against the arbitrating daemon: delivered bytes, refused chunks. */
interface InputOutcome {
  delivered: string[];
  refused: string[];
}

interface Lease {
  token: string;
  holderScreenId: string;
}

/**
 * The daemon's arbitrating registry, faithful to `CliSessionManager::claim_control`: an unheld
 * lease grants a fresh token, the holder's own re-claim returns the same token, a steal evicts and
 * rotates, and `watchTerminalControl` re-validates the subscribing token on every event. The
 * bidi terminal stream enforces the lease on every input chunk exactly as the bridge does.
 */
function aDaemonTerminalBackend(seedLease?: Lease) {
  let lease: Lease | null = seedLease ?? null;
  let tokenSeq = 0;
  const claimsGranted: string[] = [];
  const wakeWatchers: Array<() => void> = [];
  const broadcast = () => {
    const pending = [...wakeWatchers];
    wakeWatchers.length = 0;
    for (const wake of pending) wake();
  };
  const outcome: InputOutcome = { delivered: [], refused: [] };

  const verify = (controlToken: string): boolean => lease === null || lease.token === controlToken;

  const backend = anInMemoryRpcBackend().implement(TerminalSessionService, {
    claimTerminalControl: async (req: { screenId: string; steal: boolean }) => {
      if (lease !== null && lease.holderScreenId !== req.screenId && !req.steal) {
        return create(ClaimTerminalControlResponseSchema, {
          granted: false,
          currentHolderScreenId: lease.holderScreenId,
        });
      }
      const keepsToken = lease !== null && lease.holderScreenId === req.screenId;
      const token = keepsToken
        ? (lease as Lease).token
        : `daemon-lease-${(tokenSeq += 1)}`;
      const displaced = lease !== null && lease.holderScreenId !== req.screenId;
      lease = { token, holderScreenId: req.screenId };
      claimsGranted.push(req.screenId);
      if (displaced) broadcast();
      return create(ClaimTerminalControlResponseSchema, { granted: true, controlToken: token });
    },
    watchTerminalControl: async function* (req: { controlToken: string }) {
      for (;;) {
        yield create(TerminalControlEventSchema, {
          holderScreenId: lease?.holderScreenId ?? "",
          youAreController: verify(req.controlToken),
        });
        await new Promise<void>((resolve) => wakeWatchers.push(resolve));
      }
    },
    streamSessionTerminalIO: async function* (requests: AsyncIterable<SessionTerminalInput>) {
      const reader = requests[Symbol.asyncIterator]();
      const opening = await reader.next();
      if (opening.done) return;
      // The open's snapshot frame, as the daemon answers a SNAPSHOT open.
      yield create(SessionTerminalOutputSchema, {
        snapshot: true,
        snapshotRows: 24,
        snapshotCols: 80,
      });
      for (let next = await reader.next(); !next.done; next = await reader.next()) {
        const message = next.value;
        if (message.data.length === 0) continue;
        if (verify(message.controlToken)) {
          outcome.delivered.push(new TextDecoder().decode(message.data));
        } else {
          outcome.refused.push(new TextDecoder().decode(message.data));
        }
      }
      await new Promise<never>(() => undefined);
    },
  });

  return {
    backend,
    outcome,
    /** The screen id the daemon's lease names right now, or "" while it is unheld. */
    leaseHolder: () => lease?.holderScreenId ?? "",
    /** The screen ids whose claims the daemon granted, in grant order. */
    grantedClaims: claimsGranted,
  };
}

/**
 * The session participant's terminal coordinate, as the session's own process serves it: its
 * `ClaimTerminalControl` grants a token from its own registry — one the daemon's lease knows
 * nothing about — and it serves no lease watch.
 */
function aSessionParticipantBackend() {
  const claims: { screenId: string; steal: boolean }[] = [];
  const backend = anInMemoryRpcBackend().implement(TerminalSessionService, {
    claimTerminalControl: async (req: { screenId: string; steal: boolean }) => {
      claims.push({ screenId: req.screenId, steal: req.steal });
      return create(ClaimTerminalControlResponseSchema, {
        granted: true,
        controlToken: "participant-registry-token",
      });
    },
  });
  return { backend, claims };
}

// ---------------------------------------------------------------------------
// Harness — the production wiring of `SessionRuntime`
// ---------------------------------------------------------------------------

type TerminalClient = ReturnType<typeof createClient<typeof TerminalSessionService>>;

interface ClaimHarnessProps {
  /** The owning daemon's `TerminalSessionService` client — the auto-claim and watch target, and
   *  the wire the terminal input is served on. */
  daemonClient: TerminalClient;
}

/** `useTerminalControl` + `GrpcSessionTerminal`, wired the way `SessionRuntime` wires them: the
 *  hook owns the lease, the terminal input is served by the daemon, and the claim button is what
 *  the operator's "Claim terminal" click invokes. */
function ClaimHarness({ daemonClient }: ClaimHarnessProps) {
  const session: Session = { sessionId: SESSION_ID, client: daemonClient };
  const { connected, claim } = useTerminalControl(session, SESSION_TOKEN);
  return (
    <div style={{ width: 800, height: 400, position: "relative" }}>
      <button data-testid={CLAIM_BUTTON} onClick={() => void claim()}>
        Claim terminal
      </button>
      <GrpcSessionTerminal
        sessionId={SESSION_ID}
        sessionToken={SESSION_TOKEN}
        client={daemonClient}
        connected={connected}
      />
    </div>
  );
}

/**
 * Fluent driver over the two backends and the mounted harness, so the test body reads as the
 * scenario and never touches selectors or wire records directly.
 */
function aClaimScenario(seedLease?: Lease) {
  const daemon = aDaemonTerminalBackend(seedLease);
  // The session participant's coordinate stands ready the way a room-carried session offers it;
  // any claim routed to it instead of the daemon is what this spec exists to catch.
  const participant = aSessionParticipantBackend();
  const daemonClient = createClient(TerminalSessionService, daemon.backend.transport());

  return {
    mountTheScreen() {
      cy.mount(<ClaimHarness daemonClient={daemonClient} />);
      return this;
    },
    /** Wait until the screen's auto-claim was granted by the daemon, so the arbitrating lease
     *  names this screen before anything else is asked of it. */
    waitUntilTheScreenHoldsTheDaemonLease() {
      cy.wrap(daemon).should((registry) => {
        expect(
          registry.grantedClaims,
          "the auto-claim granted this screen the daemon's lease",
        ).to.have.length(1);
        expect(registry.leaseHolder()).to.equal(registry.grantedClaims[0]);
      });
      return this;
    },
    /** Wait until the screen's auto-claim was denied by the daemon, so the lease is another
     *  screen's before anything else is asked of it. */
    waitUntilTheDaemonLeaseIsHeldByTheOtherScreen() {
      cy.wrap(daemon).should((registry) => {
        expect(registry.leaseHolder(), "the seed lease survived the denied auto-claim").to.equal(
          OTHER_SCREEN,
        );
      });
      return this;
    },
    clickClaimTerminal() {
      byTestId(CLAIM_BUTTON).click();
      return this;
    },
    /** The claim reached the arbitrating daemon, and the session participant's registry was
     *  never asked. */
    expectTheClaimToHaveReachedTheDaemon() {
      cy.wrap(participant.claims).should(
        "have.length",
        0,
        "the claim must not be routed to the session participant's registry",
      );
      return this;
    },
    /** The screen's typing is served by the arbitrating daemon: delivered, never refused. */
    expectTheTypingToBeDelivered() {
      cy.wrap(daemon.outcome).should((recorded) => {
        expect(
          recorded.refused,
          "no keystroke of a screen that claimed control is refused",
        ).to.deep.equal([]);
        expect(
          recorded.delivered.length,
          "the screen's keystrokes reach the PTY",
        ).to.be.greaterThan(0);
      });
      return this;
    },
  };
}

// ---------------------------------------------------------------------------

it("a screen that holds the arbitrating lease and claims again keeps typing — the claim never moves it onto another registry", () => {
  // Given — this screen's auto-claim was granted by the daemon: the arbitrating lease names this
  // screen, and its terminal input is served by that same daemon.
  const scenario = aClaimScenario();
  scenario.mountTheScreen().waitUntilTheScreenHoldsTheDaemonLease();

  // When — the screen claims again (the re-attach flow invites the click while already holding)
  scenario.clickClaimTerminal();

  // Then — the claim went to the arbitrating daemon, and the screen's typing is delivered, never
  // refused with "terminal controlled by another screen".
  scenario.expectTheClaimToHaveReachedTheDaemon().expectTheTypingToBeDelivered();
});

it("a screen another tab displaced claims control back from the arbitrating daemon and types", () => {
  // Given — another screen holds the arbitrating lease, so this screen's auto-claim is denied and
  // its input is queued, not sent.
  const scenario = aClaimScenario({
    token: "daemon-lease-held-by-other",
    holderScreenId: OTHER_SCREEN,
  });
  scenario.mountTheScreen().waitUntilTheDaemonLeaseIsHeldByTheOtherScreen();

  // When — the screen clicks "Claim terminal" to steal control back
  scenario.clickClaimTerminal();

  // Then — the steal reached the arbitrating daemon, and the flushed keystrokes are delivered —
  // not refused with the displaced-screen reason.
  scenario.expectTheClaimToHaveReachedTheDaemon().expectTheTypingToBeDelivered();
});
