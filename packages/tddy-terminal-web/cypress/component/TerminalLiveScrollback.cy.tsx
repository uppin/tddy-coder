import { LIVE_SCROLLBACK } from "../../src/TerminalSession";
import { aLiveTerminal } from "../support/drivers/liveTerminalDriver";

/**
 * The live terminal keeps a bounded scrollback of normal-screen output, so the wheel scrolls it the
 * way a desktop terminal does; a scrolled-up viewport stays put while output keeps arriving, with a
 * "Jump to live" pill back to the bottom. A full-screen program keeps none and owns the wheel.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-11-terminal-live-scrollback.md
 */

const aScrollingProgram = () => aLiveTerminal({ mode: "scroll" });

describe("The live terminal's scrollback", () => {
  it("keeps normal-screen output that scrolled off the screen as scrollback", () => {
    // Given
    const terminal = aScrollingProgram().mount();

    // When — 200 lines arrive, far more than the screen shows
    terminal.produce(200);

    // Then — every line above the screen is kept
    terminal.expectScrollbackHoldsAllButTheScreen(200);
  });

  it("keeps at most ten thousand lines of scrollback", () => {
    // Given — a terminal that does not mirror its whole buffer, as in production
    const terminal = aLiveTerminal({ mode: "scroll", mirrorsBufferText: false }).mount();

    // When — more lines than the scrollback and the screen together can hold
    terminal.produce(LIVE_SCROLLBACK + 200);

    // Then — the scrollback is full and no longer
    terminal.expectScrollbackLines(LIVE_SCROLLBACK);
  });

  it("scrolls the live terminal into its scrollback when the operator scrolls back over the normal screen", () => {
    // Given
    const terminal = aScrollingProgram().mount().produce(200);

    // When
    terminal.scrollBack();

    // Then — the viewport moved up, nothing reached the program, and the live pane stayed in front
    terminal.expectScrolledUp().expectNoInputSent().expectLiveInForeground();
  });

  it("keeps a scrolled-up viewport where it is while output keeps arriving", () => {
    // Given — scrolled up into the scrollback
    const terminal = aScrollingProgram().mount().produce(200).scrollBack().expectScrolledUp().rememberViewport();

    // When — 50 more lines arrive
    terminal.produce(50);

    // Then
    terminal.expectViewportUnchanged();
  });

  it("shows Jump to live while scrolled up and hides it at the bottom", () => {
    // Given — at the bottom, no pill
    const terminal = aScrollingProgram().mount().produce(200).expectJumpToLiveHidden();

    // When
    terminal.scrollBack();

    // Then
    terminal.expectJumpToLiveShown();
  });

  it("returns to the bottom when Jump to live is clicked", () => {
    // Given — scrolled up while output kept arriving
    const terminal = aScrollingProgram().mount().produce(200).scrollBack().produce(20).expectJumpToLiveShown();

    // When
    terminal.clickJumpToLive();

    // Then
    terminal.expectViewportAtBottom().expectJumpToLiveHidden();
  });

  it("returns to the bottom when the operator types", () => {
    // Given
    const terminal = aScrollingProgram().mount().produce(200).scrollBack().expectScrolledUp();

    // When
    terminal.typeKeys("ls");

    // Then
    terminal.expectViewportAtBottom().expectJumpToLiveHidden();
  });

  it("keeps no scrollback on the alternate screen and reports the wheel to a mouse-tracking program", () => {
    // Given — a full-screen program that has repainted 50 times
    const terminal = aLiveTerminal({ mode: "fullscreen" }).mount().produce(50).expectScrollbackLines(0);

    // When
    terminal.wheelUp();

    // Then — the program got the wheel, and the terminal still keeps no scrollback
    terminal.expectProgramReceivedWheel({ up: 1, down: 0 }).expectScrollbackLines(0);
  });

  it("still offers Load earlier output on the normal screen when the feed serves history", () => {
    // Given / When
    const terminal = aLiveTerminal({ mode: "scroll", servesHistory: true }).mount().produce(200);

    // Then
    terminal.expectScrollbackAtLeast(1).expectLoadEarlierOffered();
  });
});
