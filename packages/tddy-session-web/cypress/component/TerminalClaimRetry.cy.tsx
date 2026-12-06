/**
 * The auto-claim keeps trying until the terminal is this screen's, and says why while it cannot.
 *
 * Work item n59: a screen attaching to a session used to make exactly one `steal:false` claim,
 * swallow its failure, and leave the operator a watcher — the toast then read "Controlled by
 * another screen" against an empty id, because the overlay could not tell "held by someone"
 * from "my claim failed". A claim the daemon never answered hung forever, and a lease feed that
 * ended left the control state stale until a reload.
 *
 * State B: while nobody holds the lease the screen keeps claiming (`steal:false`) on a capped
 * exponential back-off with jitter, shows the real failure instead of a phantom holder, bounds
 * every claim RPC with a timeout, and re-subscribes the lease feed with the same back-off when
 * it ends. It stops once a holder is named — the "Claim terminal" steal-claim is that path —
 * and starts again when the session changes, the connection is replaced, or the feed reports
 * the lease free.
 *
 * Feature: `docs/ft/daemon/terminal-sessions.md` (control lease);
 *          `docs/ft/web/session-drawer.md` (Claim terminal CTA).
 *
 * Timing is pinned with `cy.clock` (and `Math.random` stubbed, so the jitter contributes nothing
 * and the waits below are the bare back-off), so every wait is exact and nothing waits in real time.
 */

import React from "react";
import { createClient } from "@connectrpc/connect";
import { TerminalSessionService } from "tddy-client-web/gen/terminal_session_pb";
import { useTerminalControl, type Session } from "tddy-terminal-web";
import { TerminalControlOverlay } from "../../src/TerminalControlOverlay";
import { terminalControlPage as page } from "../support/pages/terminalControlPage";
import { TEST_IDS, byTestId } from "../support/testIds";
import {
  aTerminalClaimHost,
  expectTheScreenToHaveClaimed,
  expectTheScreenToHaveStillClaimed,
  expectTheScreenToHaveStillWatched,
  expectTheScreenToHaveWatched,
  type TerminalClaimHost,
} from "../support/rpc/terminalClaimBackend";

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

const SESSION_ID = "claim-retry-session-0000-0000-0000-000000000001";
const SESSION_TOKEN = "claim-retry-session-token";
const THE_DAEMON_IS_UNREACHABLE = "the daemon is unreachable";
const ANOTHER_SCREEN = "screen-held-by-another-4242";
const CLAIM_TIMED_OUT = "the claim timed out before the daemon answered";
const CLAIM_IN_FLIGHT = "Claiming control…";

type TerminalClient = ReturnType<typeof createClient<typeof TerminalSessionService>>;

// ---------------------------------------------------------------------------
// Harness + fluent driver
// ---------------------------------------------------------------------------

/** The real hook feeding the real toast. The reconnect control replaces the session's client in
 *  place — the way a dropped and re-established connection does — without remounting the hook. */
function ClaimHarness({ clients }: { clients: TerminalClient[] }) {
  const [reconnected, setReconnected] = React.useState(0);
  const session: Session = { sessionId: SESSION_ID, client: clients[reconnected] };
  const { controlState, claim, claimError } = useTerminalControl(session, SESSION_TOKEN);
  return (
    <>
      <TerminalControlOverlay
        isController={controlState.isController}
        holderScreenId={controlState.holderScreenId}
        claimFailure={controlState.failure}
        claimError={claimError}
        onClaim={() => void claim()}
      />
      <button
        data-testid={TEST_IDS.terminalClaimReconnect}
        onClick={() => setReconnected((n) => n + 1)}
      >
        Reconnect
      </button>
    </>
  );
}

function aClaimingScreen(...hosts: TerminalClaimHost[]) {
  const clients = hosts.map((host) =>
    createClient(TerminalSessionService, host.backend().transport()),
  );

  return {
    mount() {
      cy.mount(<ClaimHarness clients={clients} />);
      return this;
    },
    /** What the toast says while nobody holds the lease. */
    expectClaimNotice(text: string) {
      page.terminalControlClaimNotice().should("have.text", text);
      return this;
    },
    /** No holder is named in the toast — nobody holds the lease, and the screen says so. */
    expectNoHolderToBeNamed() {
      page.terminalControlHolder().should("not.exist");
      return this;
    },
    /** The toast does not pretend another screen holds the lease. */
    expectNotToSayAnotherScreenHoldsIt() {
      page.terminalControlOverlay().should("not.contain.text", "Controlled by another screen");
      return this;
    },
    expectHolder(screenId: string) {
      page.terminalControlHolder().should("have.text", screenId);
      return this;
    },
    /** The toast is gone — this screen holds the lease. */
    expectToHoldTheLease() {
      page.terminalControlOverlay().should("not.exist");
      return this;
    },
    /** Replaces the session's client in place, the way a re-established connection does. */
    reconnect() {
      byTestId(TEST_IDS.terminalClaimReconnect).click();
      return this;
    },
  };
}

beforeEach(() => {
  cy.viewport(1280, 900);
  cy.stub(Math, "random").returns(0.5);
});

// ---------------------------------------------------------------------------
// While nobody holds the lease, the toast says why the screen has none
// ---------------------------------------------------------------------------

it("says why its claim failed while nobody holds the lease", () => {
  // Given — a daemon that fails every claim with a transport failure, and no screen holding the lease
  cy.clock();
  const host = aTerminalClaimHost().answeringEachClaimWith({ fail: THE_DAEMON_IS_UNREACHABLE });
  const screen = aClaimingScreen(host);

  // When — this screen attaches and its first claim fails
  screen.mount();

  // Then — the toast names the failure, not a holder that does not exist
  screen.expectClaimNotice(THE_DAEMON_IS_UNREACHABLE);
  screen.expectNoHolderToBeNamed();
  screen.expectNotToSayAnotherScreenHoldsIt();
});

it("says a claim is in flight while the daemon has not answered the first one", () => {
  // Given — a daemon whose first claim never answers
  cy.clock();
  const host = aTerminalClaimHost().answeringEachClaimWith({ hang: true });
  const screen = aClaimingScreen(host);

  // When — this screen attaches and its claim hangs
  screen.mount();

  // Then — the toast says a claim is under way, not that another screen holds the lease
  screen.expectClaimNotice(CLAIM_IN_FLIGHT);
  screen.expectNoHolderToBeNamed();
  screen.expectNotToSayAnotherScreenHoldsIt();
});

// ---------------------------------------------------------------------------
// The claim loop: keep trying while nobody holds the lease, stop when one does
// ---------------------------------------------------------------------------

it("retries its failed claim after 1, 2 and 4 seconds and caps the wait at 30", () => {
  // Given — a daemon that fails every claim
  cy.clock();
  const host = aTerminalClaimHost().answeringEachClaimWith({ fail: THE_DAEMON_IS_UNREACHABLE });
  const screen = aClaimingScreen(host);
  screen.mount();
  expectTheScreenToHaveClaimed(host, 1);

  // Then — the next attempt lands 1 s after the first, then 2 s, 4 s, 8 s, 16 s, and the wait
  // never grows past 30 s
  cy.tick(999);
  expectTheScreenToHaveStillClaimed(host, 1);
  cy.tick(1);
  expectTheScreenToHaveClaimed(host, 2);
  cy.tick(1_999);
  expectTheScreenToHaveStillClaimed(host, 2);
  cy.tick(1);
  expectTheScreenToHaveClaimed(host, 3);
  cy.tick(3_999);
  expectTheScreenToHaveStillClaimed(host, 3);
  cy.tick(1);
  expectTheScreenToHaveClaimed(host, 4);
  cy.tick(7_999);
  expectTheScreenToHaveStillClaimed(host, 4);
  cy.tick(1);
  expectTheScreenToHaveClaimed(host, 5);
  cy.tick(15_999);
  expectTheScreenToHaveStillClaimed(host, 5);
  cy.tick(1);
  expectTheScreenToHaveClaimed(host, 6);
  // The next wait would be 32 s uncapped; the cap keeps it at 30
  cy.tick(29_999);
  expectTheScreenToHaveStillClaimed(host, 6);
  cy.tick(1);
  expectTheScreenToHaveClaimed(host, 7);
});

it("stops retrying once the daemon names another screen as the holder", () => {
  // Given — a daemon that denies the claim because another screen holds the lease
  cy.clock();
  const host = aTerminalClaimHost().answeringEachClaimWith({ deny: ANOTHER_SCREEN });
  const screen = aClaimingScreen(host);
  screen.mount();
  expectTheScreenToHaveClaimed(host, 1);
  screen.expectHolder(ANOTHER_SCREEN);

  // When — a minute passes: a steal:false claim cannot win against a holder, so there is no retry
  cy.tick(60_000);

  // Then — the screen claimed exactly once
  expectTheScreenToHaveStillClaimed(host, 1);
});

it("stops retrying when the lease is taken while its retries wait", () => {
  // Given — a screen retrying a claim against a daemon that keeps failing
  cy.clock();
  const host = aTerminalClaimHost().answeringEachClaimWith({ fail: THE_DAEMON_IS_UNREACHABLE });
  const screen = aClaimingScreen(host);
  screen.mount();
  expectTheScreenToHaveClaimed(host, 1);

  // When — another screen claims the lease while the retry back-off runs
  cy.then(() => host.theLeaseIsTakenBy(ANOTHER_SCREEN));

  // Then — the feed names the holder and no further claim is made
  screen.expectHolder(ANOTHER_SCREEN);
  cy.tick(60_000);
  expectTheScreenToHaveStillClaimed(host, 1);
});

it("claims again when the holder leaves the lease free", () => {
  // Given — a screen whose claim was denied by a holder, so its claim loop has stopped
  cy.clock();
  const host = aTerminalClaimHost().answeringEachClaimWith({ deny: ANOTHER_SCREEN });
  const screen = aClaimingScreen(host);
  screen.mount();
  expectTheScreenToHaveClaimed(host, 1);
  screen.expectHolder(ANOTHER_SCREEN);

  // When — the holder releases the lease, which the feed reports
  cy.then(() => host.theHolderLeaves());

  // Then — the claim loop starts again (and the repeating denial names the holder once more)
  expectTheScreenToHaveClaimed(host, 2);
  screen.expectHolder(ANOTHER_SCREEN);
  cy.tick(60_000);
  expectTheScreenToHaveStillClaimed(host, 2);
});

it("restarts its claim when the connection is replaced", () => {
  // Given — a screen whose claim keeps failing against its connection
  cy.clock();
  const failedHost = aTerminalClaimHost().answeringEachClaimWith({ fail: THE_DAEMON_IS_UNREACHABLE });
  const recoveredHost = aTerminalClaimHost().answeringEachClaimWith({
    grant: "lease-after-reconnect",
  });
  const screen = aClaimingScreen(failedHost, recoveredHost);
  screen.mount();
  screen.expectClaimNotice(THE_DAEMON_IS_UNREACHABLE);
  expectTheScreenToHaveClaimed(failedHost, 1);

  // When — the connection is re-established: a new client for the same session
  screen.reconnect();

  // Then — the new connection's daemon is asked, and its grant is taken
  expectTheScreenToHaveClaimed(recoveredHost, 1);
  screen.expectToHoldTheLease();
});

// ---------------------------------------------------------------------------
// Claim timeouts
// ---------------------------------------------------------------------------

it("times out a claim the daemon never answers and claims again once it answers", () => {
  // Given — a daemon that fails the first claim and hangs the second
  cy.clock();
  const host = aTerminalClaimHost().answeringEachClaimWith(
    { fail: THE_DAEMON_IS_UNREACHABLE },
    { hang: true },
    { grant: "lease-claimed-after-the-daemon-recovered" },
  );
  const screen = aClaimingScreen(host);
  screen.mount();
  screen.expectClaimNotice(THE_DAEMON_IS_UNREACHABLE);

  // When — the retry starts and hangs, and the claim's timeout passes
  cy.tick(1_000);
  expectTheScreenToHaveClaimed(host, 2);
  cy.tick(10_000);
  screen.expectClaimNotice(CLAIM_TIMED_OUT);

  // Then — the timed-out attempt is retried, and the grant lands
  cy.tick(1_000);
  expectTheScreenToHaveClaimed(host, 3);
  screen.expectToHoldTheLease();
});

// ---------------------------------------------------------------------------
// The lease feed re-subscribes when it ends
// ---------------------------------------------------------------------------

it("watches the lease again after 1, 2 and 4 seconds once its feed ends", () => {
  // Given — a screen watching the lease of a session another screen holds, on a feed that ends
  // after each snapshot (the daemon dropping the feed)
  cy.clock();
  const host = aTerminalClaimHost()
    .answeringEachClaimWith({ deny: ANOTHER_SCREEN })
    .endingEveryWatch();
  const screen = aClaimingScreen(host);
  screen.mount();
  expectTheScreenToHaveClaimed(host, 1);
  expectTheScreenToHaveWatched(host, 1);

  // Then — each ended feed is followed by the next after a wait twice the last
  cy.tick(999);
  expectTheScreenToHaveStillWatched(host, 1);
  cy.tick(1);
  expectTheScreenToHaveWatched(host, 2);
  cy.tick(1_999);
  expectTheScreenToHaveStillWatched(host, 2);
  cy.tick(1);
  expectTheScreenToHaveWatched(host, 3);
  cy.tick(3_999);
  expectTheScreenToHaveStillWatched(host, 3);
  cy.tick(1);
  expectTheScreenToHaveWatched(host, 4);
});

it("watches the lease again after a watch the host refuses", () => {
  // Given — a host that refuses every lease watch
  cy.clock();
  const host = aTerminalClaimHost()
    .answeringEachClaimWith({ deny: ANOTHER_SCREEN })
    .refusingEveryWatch("the lease feed is not yours");
  const screen = aClaimingScreen(host);
  screen.mount();
  expectTheScreenToHaveWatched(host, 1);

  // When — two seconds pass
  cy.tick(999);
  expectTheScreenToHaveStillWatched(host, 1);
  cy.tick(1_001);

  // Then — the watch was asked again
  expectTheScreenToHaveWatched(host, 2);
});
