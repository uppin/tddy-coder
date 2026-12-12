import { aTabStripOfTerminals } from "../support/drivers/terminalViewCapDriver";

/**
 * A terminal's state lives in memory apart from its view: at most four terminals have a rendered
 * view, least recently shown giving way first, and an evicted terminal keeps streaming and comes
 * back with everything it had.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-12-11-terminal-view-cap.md
 */

const FIVE = ["t1", "t2", "t3", "t4", "t5"];

describe("Terminal views over the cap", () => {
  it("renders only the four most recently shown terminals", () => {
    // Given
    const strip = aTabStripOfTerminals(5).mount();

    // When — all five are shown in turn
    strip.showInTurn(FIVE);

    // Then — the first one shown gave its view up
    strip.expectRenderedViews(4).expectNoView("t1");
  });

  it("keeps streaming into a terminal whose view was evicted", () => {
    // Given — t1 shown, then evicted by four others
    const strip = aTabStripOfTerminals(5).mount().show("t1").produce("t1", 3).showInTurn(FIVE.slice(1)).expectNoView("t1");

    // When — its program keeps writing while it has no view, then it is shown again
    strip.produce("t1", 47).show("t1");

    // Then — what it wrote meanwhile is on its screen
    strip.expectShowing("t1", "line 00050");
  });

  it("restores a terminal's scrollback and scroll position after eviction", () => {
    // Given — t1 scrolled back into 200 lines of output
    const strip = aTabStripOfTerminals(5).mount().show("t1").produce("t1", 200).expectShowing("t1", "line 00200");
    strip.scrollBack("t1").rememberViewportOf("t1");

    // When — evicted, then shown again
    strip.showInTurn(FIVE.slice(1)).expectNoView("t1").show("t1");

    // Then — the same scrollback, the same place in it
    strip.expectScrollbackAtLeast("t1", 150).expectViewportRestored("t1");
  });

  it("restores a view without reopening its stream", () => {
    // Given — t1 evicted
    const strip = aTabStripOfTerminals(5).mount().show("t1").showInTurn(FIVE.slice(1)).expectNoView("t1");

    // When
    strip.show("t1");

    // Then
    strip.expectStreamOpenedOnce("t1");
  });

  it("closes the stream and drops the model when the owner releases it, even without a view", () => {
    // Given — five terminals, t1 evicted
    const strip = aTabStripOfTerminals(5).mount().showInTurn(FIVE).expectNoView("t1").expectModelsHeld(5);

    // When — t1's owner goes away (its tab is closed)
    strip.close("t1");

    // Then
    strip.expectStreamClosed("t1").expectModelsHeld(4);
  });
});
