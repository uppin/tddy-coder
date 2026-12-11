/**
 * Fluent component driver: a real `TerminalSession` rendering the live terminal simulator's feed.
 *
 * The simulator advances only when the test says so (`produce`), so nothing here waits on a clock:
 * every assertion retries against the terminal's own probes until it holds.
 */

import React from "react";
import { TerminalSession } from "../../../src/TerminalSession";
import { UploadProgressProvider } from "../../../src/rpc/uploadProgress";
import {
  LiveTerminalSimulator,
  type LiveTerminalMode,
} from "../../../scripts/live-terminal-sim/liveTerminalSimulator";
import { byTestId, TEST_IDS } from "../testIds";

export interface LiveTerminalOptions {
  readonly mode: LiveTerminalMode;
  /** Whether the feed serves older history (`feed.history`), so the history page is offered. */
  readonly servesHistory?: boolean;
  /**
   * Whether the terminal mirrors its whole buffer into the hidden text probe (`showBufferTextForTest`),
   * which `produce` waits on. Off for a test that fills the full scrollback: serializing ten thousand
   * lines every poll is what the probe must never do in production, and the test waits on the
   * scrollback-length probe instead. Default on.
   */
  readonly mirrorsBufferText?: boolean;
}

const JUMP_TO_LIVE = "jump-to-live";
const GRID = { cols: 80, rows: 24 } as const;

interface LiveScrollbar {
  readonly total: number;
  readonly offset: number;
  readonly len: number;
}

/** `total,offset,len` of the live terminal's scrollbar probe, read from the page as it is now. */
function liveScrollbarNow(): LiveScrollbar {
  const text = Cypress.$(`[data-testid='${TEST_IDS.terminalLiveScrollbar}']`).text();
  expect(text, "live scrollbar probe").to.match(/^\d+,\d+,\d+$/);
  const [total, offset, len] = text.split(",").map(Number);
  return { total, offset, len };
}

/** Retry `check` against a fresh read of the live scrollbar probe until it holds. */
function untilLiveScrollbar(check: (scrollbar: LiveScrollbar) => void): Cypress.Chainable<LiveScrollbar> {
  return cy.wrap(null, { timeout: 10000 }).should(() => check(liveScrollbarNow())).then(() => liveScrollbarNow());
}

export function aLiveTerminal(options: LiveTerminalOptions) {
  let simulator: LiveTerminalSimulator;
  const mirrorsBufferText = options.mirrorsBufferText ?? true;
  let rememberedOffset: number | null = null;

  const driver = {
    /** Mount the terminal on a fresh simulator; the pane is sized for an 80 × 24 grid. */
    mount() {
      cy.then(() => {
        simulator = new LiveTerminalSimulator({
          mode: options.mode,
          cols: GRID.cols,
          rows: GRID.rows,
          ...(options.servesHistory ? { history: async () => null } : {}),
        });
        cy.mount(
          <div style={{ height: 24 * 17 + 8, width: 80 * 9 + 16, position: "relative" }}>
            <UploadProgressProvider>
              <TerminalSession
                feed={simulator.feed}
                sessionToken="live-terminal-token"
                sessionId="live-terminal-session"
                showBufferTextForTest={mirrorsBufferText}
              />
            </UploadProgressProvider>
          </div>,
        );
      });
      byTestId(TEST_IDS.terminal, { timeout: 10000 }).should("exist");
      return driver;
    },

    /**
     * The program takes `steps` steps; waits until the last one is on the live screen (when the
     * buffer text is mirrored — otherwise the next assertion is what waits).
     */
    produce(steps: number) {
      cy.then(() => simulator.tick(steps));
      if (!mirrorsBufferText) return driver;
      const last = () =>
        options.mode === "scroll"
          ? `line ${String(simulator.ticks).padStart(5, "0")}`
          : `frame ${simulator.ticks}`;
      byTestId(TEST_IDS.terminalBufferText, { timeout: 10000 }).should(($el) => {
        expect($el.text()).to.contain(last());
      });
      return driver;
    },

    /** `notches` wheel steps up over the live pane, as the browser reports them. */
    wheelUp(notches = 1) {
      for (let i = 0; i < notches; i += 1) {
        byTestId(TEST_IDS.terminalLivePane)
          .find(".xterm-screen")
          .trigger("wheel", { deltaY: -120, deltaMode: 0, clientX: 100, clientY: 50 });
      }
      return driver;
    },

    /**
     * Pull earlier output into view: a one-finger drag down over the live terminal, the gesture whose
     * normal-screen route scrolls the terminal's own scrollback. (A synthetic desktop `wheel` event
     * does not move xterm.js 6's viewport under Cypress — probed 2026-12-12 on four targets with both
     * event constructors — so the viewport is driven through the drag; the desktop wheel takes the
     * same viewport route inside xterm.js.)
     */
    scrollBack() {
      byTestId(TEST_IDS.terminal).then(($el) => {
        const el = $el[0];
        const rect = el.getBoundingClientRect();
        const cx = rect.left + rect.width / 2;
        const startY = rect.top + rect.height * 0.2;
        const touchAt = (y: number) =>
          new Touch({ identifier: 1, target: el, clientX: cx, clientY: y, radiusX: 0, radiusY: 0, rotationAngle: 0, force: 1 });
        const fire = (type: string, touch: Touch, active: Touch[]) =>
          el.dispatchEvent(
            new TouchEvent(type, { touches: active, targetTouches: active, changedTouches: [touch], cancelable: true, bubbles: true }),
          );
        const start = touchAt(startY);
        fire("touchstart", start, [start]);
        for (let step = 1; step <= 6; step += 1) {
          const moved = touchAt(startY + step * 20);
          fire("touchmove", moved, [moved]);
        }
        const end = touchAt(startY + 120);
        fire("touchend", end, []);
      });
      return driver;
    },

    /** The operator types into the live terminal. */
    typeKeys(text: string) {
      byTestId(TEST_IDS.terminalLivePane).find("textarea").first().type(text, { force: true });
      return driver;
    },

    clickJumpToLive() {
      byTestId(JUMP_TO_LIVE).click();
      return driver;
    },

    /** Remember where the live viewport is, for `expectViewportUnchanged`. */
    rememberViewport() {
      untilLiveScrollbar(() => {}).then(({ offset }) => {
        rememberedOffset = offset;
      });
      return driver;
    },

    expectScrollbackLines(lines: number) {
      byTestId(TEST_IDS.terminalLiveScrollbackLength, { timeout: 10000 }).should("have.text", String(lines));
      return driver;
    },

    /** Every line written but the ones on the screen is held as scrollback. */
    expectScrollbackHoldsAllButTheScreen(linesWritten: number) {
      untilLiveScrollbar(() => {}).then(({ len }) => {
        byTestId(TEST_IDS.terminalLiveScrollbackLength, { timeout: 10000 }).should(
          "have.text",
          String(linesWritten - len),
        );
      });
      return driver;
    },

    expectScrollbackAtLeast(lines: number) {
      byTestId(TEST_IDS.terminalLiveScrollbackLength, { timeout: 10000 }).should(($el) => {
        expect(Number($el.text())).to.be.at.least(lines);
      });
      return driver;
    },

    expectScrolledUp() {
      untilLiveScrollbar(({ total, offset, len }) => {
        expect(offset, "viewport top").to.be.lessThan(total - len);
      });
      return driver;
    },

    expectViewportAtBottom() {
      untilLiveScrollbar(({ total, offset, len }) => {
        expect(offset, "viewport top").to.equal(total - len);
      });
      return driver;
    },

    expectViewportUnchanged() {
      untilLiveScrollbar(({ offset }) => {
        expect(offset, "viewport top").to.equal(rememberedOffset);
      });
      return driver;
    },

    expectJumpToLiveShown() {
      byTestId(JUMP_TO_LIVE, { timeout: 10000 }).should("be.visible");
      return driver;
    },

    expectJumpToLiveHidden() {
      byTestId(JUMP_TO_LIVE).should("not.exist");
      return driver;
    },

    /** Nothing reached the program's input. */
    expectNoInputSent() {
      cy.then(() => {
        expect(simulator.inputReceived).to.equal("");
      });
      return driver;
    },

    expectProgramReceivedWheel(expected: { up: number; down: number }) {
      cy.wrap(null, { timeout: 4000 }).should(() => {
        expect(simulator.wheelReports).to.deep.equal(expected);
      });
      return driver;
    },

    expectLiveInForeground() {
      byTestId(TEST_IDS.terminalLivePane).should("have.attr", "data-foreground", "true");
      return driver;
    },

    expectLoadEarlierOffered() {
      byTestId(TEST_IDS.loadEarlierHistory, { timeout: 10000 }).should("be.visible");
      return driver;
    },
  };
  return driver;
}
