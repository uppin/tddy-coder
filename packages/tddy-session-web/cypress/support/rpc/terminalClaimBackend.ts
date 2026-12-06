/**
 * In-memory `TerminalSessionService` backend for the terminal-claim retry specs: the daemon's
 * terminal-control lease whose `ClaimTerminalControl` answers follow a script the spec chooses —
 * fail, hang, deny, grant — plus the lease feed (`WatchTerminalControl`) its watchers hold.
 *
 * A fake, not a mock: it behaves like the daemon's handler
 * (`CliSessionManager::claim_control` + `relay_control_events`) — one lease per session,
 * `steal:false` denied while another screen holds it, a steal evicting the holder and
 * broadcasting a change to open watches, watching free of charge.
 *
 * The scripted claim is what lets a spec make the daemon fail first, hang, then answer, without
 * real time: every wait the screen makes is a timer `cy.clock` owns.
 */

import { create } from "@bufbuild/protobuf";
import { Code, ConnectError, type ServiceImpl } from "@connectrpc/connect";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import {
  ClaimTerminalControlResponseSchema,
  TerminalControlEventSchema,
  TerminalSessionService,
  type ClaimTerminalControlResponse,
  type TerminalControlEvent,
} from "tddy-client-web/gen/terminal_session_pb";
import { EventQueue } from "./codeSessionBackend";

/** One scripted answer the Nth (0-based) `ClaimTerminalControl` gives. The last step repeats. */
export type ClaimStep =
  | { grant: string }
  | { deny: string }
  | { fail: string }
  | { hang: true };

interface HangingClaim {
  screenId: string;
  respond: (response: ClaimTerminalControlResponse) => void;
}

export class TerminalClaimHost {
  /** The session's lease — `null` while nobody holds it. */
  private lease: { token: string; holderScreenId: string } | null = null;
  private script: ClaimStep[] = [];
  private scriptIndex = 0;
  private readonly hanging: HangingClaim[] = [];
  private watchMode: "holdOpen" | "ends" = "holdOpen";
  private watchRefusal: ConnectError | null = null;
  private claimCount = 0;
  private watchCount = 0;
  private tokenSeq = 0;
  private openWatches: { queue: EventQueue<TerminalControlEvent>; controlToken: string }[] = [];
  private builtBackend: InMemoryRpcBackend | null = null;

  /** The answers the successive claims get, in order; once the script runs out, the last repeats. */
  answeringEachClaimWith(...script: ClaimStep[]): this {
    this.script = script;
    return this;
  }

  /** Every lease watch yields its snapshot and ends, as a feed the daemon drops does. */
  endingEveryWatch(): this {
    this.watchMode = "ends";
    return this;
  }

  /** Every lease watch is refused with `reason` (`PERMISSION_DENIED`). */
  refusingEveryWatch(reason: string): this {
    this.watchRefusal = new ConnectError(reason, Code.PermissionDenied);
    return this;
  }

  // -- runtime controls -------------------------------------------------------

  /** Another screen takes the lease while the spec runs, as its own claim would. */
  theLeaseIsTakenBy(screenId: string): void {
    this.takeLease(`lease-held-by-${screenId}`, screenId);
    this.broadcast();
  }

  /** The holder releases the lease: nobody holds it, and every open watch hears it. */
  theHolderLeaves(): void {
    this.lease = null;
    this.broadcast();
  }

  /** Answers the oldest hanging claim as granted to the screen that asked for it. */
  releaseTheHangingClaim(): void {
    const claim = this.hanging.shift();
    if (claim === undefined) throw new Error("no hanging claim to release");
    const token = this.grantTo(claim.screenId);
    claim.respond(create(ClaimTerminalControlResponseSchema, { granted: true, controlToken: token }));
  }

  // -- observations -----------------------------------------------------------

  /** How many claims the screen has attempted — hung and failed ones included. */
  claimsAttempted(): number {
    return this.claimCount;
  }

  /** How many lease watches the screen has opened. */
  watchesOpened(): number {
    return this.watchCount;
  }

  // -- the backend ------------------------------------------------------------

  /** The in-memory backend serving this host. Built once. */
  backend(): InMemoryRpcBackend {
    if (this.builtBackend !== null) return this.builtBackend;
    const host = this;
    this.builtBackend = anInMemoryRpcBackend().implement(TerminalSessionService, {
      claimTerminalControl: async (req: { screenId: string; steal: boolean }) => {
        host.claimCount += 1;
        const step = host.script[Math.min(host.scriptIndex, host.script.length - 1)];
        host.scriptIndex += 1;
        if ("fail" in step) throw new ConnectError(step.fail, Code.Unavailable);
        if ("hang" in step) {
          return new Promise<ClaimTerminalControlResponse>((respond) => {
            host.hanging.push({ screenId: req.screenId, respond });
          });
        }
        if ("deny" in step) {
          host.takeLease(`lease-held-by-${step.deny}`, step.deny);
          host.broadcast();
          return create(ClaimTerminalControlResponseSchema, {
            granted: false,
            currentHolderScreenId: step.deny,
          });
        }
        const token = host.grantTo(req.screenId);
        return create(ClaimTerminalControlResponseSchema, { granted: true, controlToken: token });
      },
      watchTerminalControl: async function* (req: { controlToken: string }) {
        host.watchCount += 1;
        if (host.watchRefusal !== null) throw host.watchRefusal;
        if (host.watchMode === "ends") {
          yield host.snapshotEvent(req.controlToken);
          return;
        }
        const queue = new EventQueue<TerminalControlEvent>();
        queue.push(host.snapshotEvent(req.controlToken));
        const watch = { queue, controlToken: req.controlToken };
        host.openWatches.push(watch);
        try {
          yield* queue;
        } finally {
          const at = host.openWatches.indexOf(watch);
          if (at !== -1) host.openWatches.splice(at, 1);
        }
      },
    } satisfies Partial<ServiceImpl<typeof TerminalSessionService>>);
    return this.builtBackend;
  }

  // -- internals --------------------------------------------------------------

  private takeLease(token: string, holderScreenId: string): void {
    this.lease = { token, holderScreenId };
  }

  /** Grants the lease to `screenId` under a fresh token, broadcasting only when it evicts. */
  private grantTo(screenId: string): string {
    const token = `lease-token-${(this.tokenSeq += 1)}`;
    const evicts = this.lease !== null && this.lease.holderScreenId !== screenId;
    this.takeLease(token, screenId);
    if (evicts) this.broadcast();
    return token;
  }

  /** What a watch opened with `subscriberToken` is told the lease looks like right now. */
  private snapshotEvent(subscriberToken: string): TerminalControlEvent {
    return create(
      TerminalControlEventSchema,
      this.lease === null
        ? {}
        : {
            holderScreenId: this.lease.holderScreenId,
            youAreController: this.lease.token === subscriberToken,
          },
    );
  }

  private broadcast(): void {
    for (const watch of this.openWatches) {
      watch.queue.push(this.snapshotEvent(watch.controlToken));
    }
  }
}

/** A daemon whose claim and watch behaviour the spec scripts. */
export function aTerminalClaimHost(): TerminalClaimHost {
  return new TerminalClaimHost();
}

/** Retried until `host` has seen exactly `count` claims. */
export function expectTheScreenToHaveClaimed(host: TerminalClaimHost, count: number) {
  cy.wrap(null).should(() => expect(host.claimsAttempted(), "claims attempted").to.equal(count));
}

/**
 * `host` has still seen exactly `count` claims, checked only after a real macrotask: what a
 * `cy.tick` set off runs as promise continuations, which a retried assertion can otherwise outrun.
 */
export function expectTheScreenToHaveStillClaimed(host: TerminalClaimHost, count: number) {
  cy.wait(0);
  expectTheScreenToHaveClaimed(host, count);
}

/** Retried until `host` has seen exactly `count` lease watches. */
export function expectTheScreenToHaveWatched(host: TerminalClaimHost, count: number) {
  cy.wrap(null).should(() => expect(host.watchesOpened(), "lease watches opened").to.equal(count));
}

/** {@link expectTheScreenToHaveWatched}, checked only after a real macrotask. */
export function expectTheScreenToHaveStillWatched(host: TerminalClaimHost, count: number) {
  cy.wait(0);
  expectTheScreenToHaveWatched(host, count);
}
