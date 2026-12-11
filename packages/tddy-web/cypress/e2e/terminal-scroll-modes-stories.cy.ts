/**
 * The terminal's scroll modes in Storybook, each on a live simulated program that keeps producing
 * output (`components/Terminal Scroll Modes`).
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-11-terminal-live-scrollback.md
 */
import { byTestId, TEST_IDS } from "../support/testIds";

const JUMP_TO_LIVE = "jump-to-live";

const visitStory = (id: string) => {
  cy.visit(`/iframe.html?id=components-terminal-scroll-modes--${id}&viewMode=story`);
  byTestId(TEST_IDS.terminal, { timeout: 10000 }).should("exist");
};

/**
 * Pull earlier output into view with a one-finger drag down over the live terminal — the gesture
 * whose normal-screen route scrolls the terminal's own scrollback. A synthetic desktop `wheel` does
 * not move xterm.js 6's viewport under Cypress, so the scroll mode is driven through the drag.
 */
const scrollBackOverTheLiveTerminal = () => {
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
};

/** One wheel notch per `notches` over the live pane — what a full-screen program receives as reports. */
const wheelUpOverTheLivePane = (notches: number) => {
  for (let i = 0; i < notches; i += 1) {
    byTestId(TEST_IDS.terminalLivePane)
      .find(".xterm-screen")
      .trigger("wheel", { deltaY: -120, deltaMode: 0, clientX: 100, clientY: 50 });
  }
};

describe("Terminal scroll modes stories", () => {
  it("ScrollMode story keeps adding lines and scrolling back shows Jump to live", () => {
    // Given — the program has printed past the first screen
    visitStory("scroll-mode");
    byTestId(TEST_IDS.terminalBufferText, { timeout: 20000 }).should("contain.text", "line 00040");

    // When
    scrollBackOverTheLiveTerminal();

    // Then — scrolled back, offered the way to live, while lines keep arriving
    byTestId(JUMP_TO_LIVE, { timeout: 10000 }).should("be.visible");
    byTestId(TEST_IDS.terminalBufferText, { timeout: 20000 }).should("contain.text", "line 00060");
  });

  it("FullScreenMode story keeps repainting and the wheel reaches the program", () => {
    // Given — the program is repainting
    visitStory("full-screen-mode");
    byTestId(TEST_IDS.terminalBufferText, { timeout: 20000 }).should("contain.text", "frame 5");

    // When
    wheelUpOverTheLivePane(1);

    // Then — the program shows the report on a later frame, and no scrollback accumulated
    byTestId(TEST_IDS.terminalBufferText, { timeout: 10000 }).should("contain.text", "wheel up: 1 down: 0");
    byTestId(TEST_IDS.terminalLiveScrollbackLength).should("have.text", "0");
  });
});
