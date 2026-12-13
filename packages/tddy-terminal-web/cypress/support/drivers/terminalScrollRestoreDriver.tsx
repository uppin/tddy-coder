/**
 * Fluent component driver for restoring the terminal viewport across a reconnect / reload.
 *
 * Mounts one model-backed terminal (its model in a fresh store per mount, so a remount is a
 * reload: the model is gone, only `sessionStorage` survives), seeds the persisted viewport the
 * way the persistence lib writes it, and asserts on the foreground pane, the history fetcher,
 * and the page viewport's distance from its newest end.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-13-terminal-scroll-restore.md
 */

import React from "react";
import { TerminalSession } from "../../../src/TerminalSession";
import type { TerminalStream } from "tddy-client-web/connections/terminal";
import type { HistoryChunk } from "tddy-client-web";
import { UploadProgressProvider } from "../../../src/rpc/uploadProgress";
import {
  TerminalModelStore,
  TerminalModelStoreContext,
  terminalModelKey,
  useOwnedTerminalModel,
} from "../../../src/model/terminalModelStore";
import { TerminalViewSlots, TerminalViewSlotsContext } from "../../../src/model/terminalViewSlots";
import {
  persistedViewportStorageKey,
  type PersistedTerminalViewport,
} from "../../../src/lib/terminalViewportPersistence";
import { byTestId, TEST_IDS } from "../testIds";
import { aReplayFrame, type GrpcFrame } from "./terminalHistoryPagingDriver";

const SESSION_ID = "scroll-restore-session";
const TERMINAL_ID = "main";
const MODEL_KEY = terminalModelKey(SESSION_ID, TERMINAL_ID);

/** Lines the viewport sits above the tip, from a scrollbar mirror's `total,offset,len`. */
function linesAboveTip(scrollbarMirror: string): number {
  const [total, offset, len] = scrollbarMirror.split(",").map(Number);
  return total - len - offset;
}

interface FetcherDouble {
  fetch: (fromOffset: bigint, untilOffset: bigint) => Promise<HistoryChunk | null>;
  calls: Array<{ from: bigint; until: bigint }>;
  resolveChunk: (chunk: HistoryChunk) => void;
  rejectFetch: (err: unknown) => void;
  hasPending: () => boolean;
}

function aFetcherDouble(): FetcherDouble {
  const calls: Array<{ from: bigint; until: bigint }> = [];
  let pending: ((chunk: HistoryChunk | null) => void) | null = null;
  let pendingReject: ((err: unknown) => void) | null = null;
  const clear = () => {
    pending = null;
    pendingReject = null;
  };
  return {
    calls,
    fetch(fromOffset, untilOffset) {
      calls.push({ from: fromOffset, until: untilOffset });
      return new Promise<HistoryChunk | null>((resolve, reject) => {
        pending = resolve;
        pendingReject = reject;
      });
    },
    resolveChunk(chunk) {
      if (!pending) throw new Error("no pending history fetch to resolve");
      const resolve = pending;
      clear();
      resolve(chunk);
    },
    rejectFetch(err) {
      if (!pendingReject) throw new Error("no pending history fetch to reject");
      const reject = pendingReject;
      clear();
      reject(err);
    },
    hasPending: () => pending !== null,
  };
}

function OwnedScrollRestoreTerminal({ feed }: { feed: { stream: TerminalStream; history: FetcherDouble["fetch"] } }) {
  useOwnedTerminalModel(MODEL_KEY, feed);
  return (
    <TerminalSession
      feed={feed}
      modelKey={MODEL_KEY}
      sessionToken="scroll-restore-token"
      sessionId={SESSION_ID}
    />
  );
}

export function aTerminalWithScrollRestore() {
  const outputListeners: Array<(frame: GrpcFrame) => void> = [];
  const fetcher = aFetcherDouble();
  // History calls before the current mount (an earlier lifetime's restore in a remount flow) do
  // not count against "no fetch started": each mount snapshots the count it inherits.
  let fetchCallsAtMount = 0;
  const stream: TerminalStream = {
    send() {},
    onMessage(fn: (frame: GrpcFrame) => void) {
      outputListeners.push(fn);
    },
    close() {},
  };
  const feed = { stream, history: fetcher.fetch };

  const waitForListener = () =>
    cy.wrap(null, { timeout: 10000 }).should(() => {
      expect(outputListeners.length, "TerminalStream onMessage listener registered").to.be.greaterThan(0);
    });

  const driver = {
    /** Seed the viewport a previous page lifetime persisted for this terminal. */
    withPersistedViewport(viewport: PersistedTerminalViewport) {
      cy.window().then((win) => {
        win.sessionStorage.setItem(
          persistedViewportStorageKey(SESSION_ID, TERMINAL_ID),
          JSON.stringify(viewport),
        );
      });
      return driver;
    },

    /** Mount fresh: a new model store, as after a page reload. */
    mount() {
      // Queued, not immediate: the baseline must read the call count after every earlier command
      // (an earlier lifetime's resolve, a click) has run.
      cy.then(() => {
        fetchCallsAtMount = fetcher.calls.length;
      });
      const store = new TerminalModelStore();
      const slots = new TerminalViewSlots();
      cy.mount(
        <div style={{ height: 400, width: 800, position: "relative" }}>
          <UploadProgressProvider>
            <TerminalModelStoreContext.Provider value={store}>
              <TerminalViewSlotsContext.Provider value={slots}>
                <OwnedScrollRestoreTerminal feed={feed} />
              </TerminalViewSlotsContext.Provider>
            </TerminalModelStoreContext.Provider>
          </UploadProgressProvider>
        </div>,
      );
      return driver;
    },

    expectReady() {
      byTestId(TEST_IDS.terminal, { timeout: 10000 }).should("have.attr", "data-terminal-ready", "true");
      return driver;
    },

    /** Push the snapshot/replay frame that opens the (re)opened stream. */
    pushFrame(frame: GrpcFrame) {
      waitForListener().then(() => {
        outputListeners.forEach((fn) => fn(frame));
      });
      return driver;
    },

    expectHistoryFetchPending() {
      cy.wrap(fetcher, { timeout: 10000 }).should((f: FetcherDouble) => {
        expect(f.hasPending(), "history fetch pending").to.be.true;
      });
      return driver;
    },

    expectNoHistoryFetchStarted() {
      cy.wrap(fetcher.calls, { timeout: 1000 }).should((calls: FetcherDouble["calls"]) => {
        expect(calls.length, "no history fetch started").to.equal(fetchCallsAtMount);
      });
      return driver;
    },

    resolveHistoryChunk(chunk: HistoryChunk) {
      cy.then(() => fetcher.resolveChunk(chunk));
      return driver;
    },

    rejectHistoryFetch(err: unknown) {
      cy.then(() => fetcher.rejectFetch(err));
      return driver;
    },

    expectPageForeground() {
      byTestId(TEST_IDS.terminalPagePane).should("have.attr", "data-foreground", "true");
      byTestId(TEST_IDS.terminalLivePane).should("have.attr", "data-foreground", "false");
      return driver;
    },

    expectLiveForeground() {
      byTestId(TEST_IDS.terminalLivePane).should("have.attr", "data-foreground", "true");
      byTestId(TEST_IDS.terminalPagePane).should("have.attr", "data-foreground", "false");
      return driver;
    },

    /** The page viewport sits `expected` lines above its newest end. */
    expectPageLinesAboveEnd(expected: number) {
      byTestId(TEST_IDS.terminalPageScrollbar).should(($el) => {
        expect(linesAboveTip($el[0].textContent ?? ""), "page lines above its newest end").to.equal(expected);
      });
      return driver;
    },

    expectAffordanceVisible() {
      byTestId(TEST_IDS.loadEarlierHistory).should("exist").and("be.visible");
      return driver;
    },

    /** "Back to live": the page pane's affordance swaps back to the live terminal. */
    backToLive() {
      byTestId(TEST_IDS.backToLive).click();
      return driver;
    },

    /** Mount again: another fresh model store, as after a second page reload. */
    remount() {
      return driver.mount();
    },
  };
  return driver;
}

export { aReplayFrame };
