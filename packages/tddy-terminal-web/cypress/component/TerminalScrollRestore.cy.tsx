/**
 * Acceptance tests: the terminal viewport is restored across a reconnect and a reload.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-13-terminal-scroll-restore.md
 *
 * A viewer who scrolled up to read earlier output loses their place today: every open is a
 * SNAPSHOT that lands at the live tip, and a reload loses the in-memory model. The viewport —
 * foreground pane plus distance in lines from that pane's newest end — is persisted in
 * sessionStorage; a fresh mount restores a scrolled-up position by filling history and landing
 * in the history page at the remembered distance. At the tip, nothing is fetched.
 */

import { aTerminalWithScrollRestore, aReplayFrame } from "../support/drivers/terminalScrollRestoreDriver";
import type { HistoryChunk } from "tddy-client-web";

const ANCHOR = 1000n;
const enc = (s: string): Uint8Array => new TextEncoder().encode(s);

/** The frame that opens a (re)opened stream: current screen, tagged with its anchor. */
const REOPEN_FRAME = aReplayFrame(enc("LIVE\r\n"), ANCHOR, /* atOldest */ false);

/** A 60-line history chunk delivered in one atEnd chunk — real scrollback to land within. */
const HISTORY_DEEP: HistoryChunk = {
  data: enc(Array.from({ length: 60 }, (_, i) => `older-line-${i}\n`).join("")),
  startOffset: 0n,
  endOffset: ANCHOR,
  atOldest: true,
  atEnd: true,
};

describe("Terminal scroll restore — viewport across reconnect and reload", () => {
  it("restores a scrolled-up live position into the history page at the remembered distance after a reload", () => {
    // Given — a previous lifetime left the viewer 5 lines above the live end
    const terminal = aTerminalWithScrollRestore().withPersistedViewport({ pane: "live", linesFromEnd: 5 });

    // When — the terminal mounts fresh and the reopened stream's first frame arrives
    terminal.mount().expectReady().pushFrame(REOPEN_FRAME);

    // Then — history is fetched without any affordance click, and resolving it lands the
    // viewer in the history page exactly 5 lines above its newest end
    terminal.expectHistoryFetchPending().resolveHistoryChunk(HISTORY_DEEP);
    terminal.expectPageForeground().expectPageLinesAboveEnd(5);
  });

  it("restores a history page position at the remembered distance after a reload", () => {
    // Given — a previous lifetime left the viewer reading history 20 lines above its end
    const terminal = aTerminalWithScrollRestore().withPersistedViewport({ pane: "page", linesFromEnd: 20 });

    // When — the terminal mounts fresh and the reopened stream's first frame arrives
    terminal.mount().expectReady().pushFrame(REOPEN_FRAME);

    // Then — the fill runs on its own and lands at the remembered page position
    terminal.expectHistoryFetchPending().resolveHistoryChunk(HISTORY_DEEP);
    terminal.expectPageForeground().expectPageLinesAboveEnd(20);
  });

  it("restores a history view at its bottom into the history page, not the live pane", () => {
    // Given — a previous lifetime left the viewer in history, following its newest end
    const terminal = aTerminalWithScrollRestore().withPersistedViewport({ pane: "page", linesFromEnd: 0 });

    // When — the terminal mounts fresh and the reopened stream's first frame arrives
    terminal.mount().expectReady().pushFrame(REOPEN_FRAME);

    // Then — the fill runs and the viewer is back in history at its bottom
    terminal.expectHistoryFetchPending().resolveHistoryChunk(HISTORY_DEEP);
    terminal.expectPageForeground().expectPageLinesAboveEnd(0);
  });

  it("lands at the live tip with no history fetch when the viewer was following the tip", () => {
    // Given — a previous lifetime left the viewer on live, following the tip
    const terminal = aTerminalWithScrollRestore().withPersistedViewport({ pane: "live", linesFromEnd: 0 });

    // When — the terminal mounts fresh and the reopened stream's first frame arrives
    terminal.mount().expectReady().pushFrame(REOPEN_FRAME);

    // Then — no fill is started and the live pane is foreground
    terminal.expectNoHistoryFetchStarted().expectLiveForeground();
  });

  it("stays on the live pane when the restore fill fails — never a blank page", () => {
    // Given — a previous lifetime left the viewer scrolled up, but history cannot be fetched
    const terminal = aTerminalWithScrollRestore().withPersistedViewport({ pane: "page", linesFromEnd: 20 });

    // When — the terminal mounts, the restore fill starts, and the fetch rejects
    terminal.mount().expectReady().pushFrame(REOPEN_FRAME);
    terminal.expectHistoryFetchPending().rejectHistoryFetch(new Error("not found: terminal not found"));

    // Then — the live pane stays foreground and the affordance remains for a later retry
    terminal.expectLiveForeground().expectAffordanceVisible();
  });

  it("restores the live tip after the viewer went back to live, with no fetch on the next reload", () => {
    // Given — a previous lifetime left the viewer reading history 20 lines above its end
    const terminal = aTerminalWithScrollRestore().withPersistedViewport({ pane: "page", linesFromEnd: 20 });

    // When — the terminal restores into history, and the viewer chooses Back to live
    terminal.mount().expectReady().pushFrame(REOPEN_FRAME);
    terminal.expectHistoryFetchPending().resolveHistoryChunk(HISTORY_DEEP);
    terminal.expectPageForeground().expectPageLinesAboveEnd(20);
    terminal.backToLive().expectLiveForeground();

    // Then — the next reload finds a tip follower: live foreground, no history fetch
    terminal.remount().expectReady().pushFrame(REOPEN_FRAME);
    terminal.expectNoHistoryFetchStarted().expectLiveForeground();
  });
});
