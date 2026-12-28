/**
 * The `TerminalEngine` contract's detach/attach and lifecycle behaviour, as a reusable Cypress
 * suite run by `terminalEngineContract.ts` — engines render into a real DOM, so the suite needs a
 * browser. Every scroll position asserted here counts from the top of the buffer.
 */

import type { TerminalEngineFactory, TerminalEngineOptions } from "../../src/engine/TerminalEngine";
import { DEFAULT_OPTIONS, OpenEngine, anOpenEngine, eventually, numberedLines } from "./terminalEngineContractHarness";

/**
 * The detach/attach half of the contract: an engine is taken off the page without losing anything,
 * keeps parsing while it is off, and is put back — into any container.
 */
export function describeTerminalEngineAttach(name: string, makeEngine: TerminalEngineFactory): void {
  describe(`${name} — TerminalEngine contract`, () => {
    let current: OpenEngine | null = null;
    const opened = (overrides: Partial<TerminalEngineOptions> = {}) =>
      anOpenEngine(makeEngine, overrides).then((open) => {
        current = open;
        return open;
      });

    afterEach(() => {
      current?.dispose();
      current = null;
    });

    describe("detach and attach", () => {
      it("keeps parsing output while detached and shows it when attached again", () => {
        // Given — an engine with output, taken off the page
        opened().then((open) => {
          open.writeNumberedLines(30);
          cy.then(() => open.engine.detach());

          // When — more output arrives while it has no view, then it is put back
          open.write(numberedLines(5).replaceAll("line", "later"));
          cy.then(() => open.engine.attach(open.container));

          // Then — everything is there, and it is on the page again
          eventually(open, (o) => {
            expect(o.lineTexts()).to.include("later 4");
            expect(o.lineTexts()).to.include("line 0");
            expect(o.engine.attached).to.equal(true);
          });
        });
      });

      it("parses output written before it is first opened", () => {
        // Given — an engine created but never opened
        cy.document().then((doc) => {
          const engine = makeEngine(DEFAULT_OPTIONS);
          engine.write("written while unopened\r\n");
          const container = doc.createElement("div");
          container.style.width = "800px";
          container.style.height = "240px";
          doc.body.appendChild(container);

          // When
          cy.wrap(engine.open(container), { log: false }).then(() => {
            current = new OpenEngine(engine, container);

            // Then
            eventually(current, (o) => expect(o.lineTexts()).to.include("written while unopened"));
          });
        });
      });

      it("holds a renderer only while attached, and attaches into a new container", () => {
        // Given
        opened().then((open) => {
          const renderers = (root: ParentNode) => root.querySelectorAll("[data-terminal-renderer]").length;
          expect(renderers(open.container), "while open").to.equal(1);

          // When — detached
          cy.then(() => open.engine.detach());

          // Then — off the page, nothing left in its old container
          cy.then(() => {
            expect(renderers(open.container), "while detached").to.equal(0);
            expect(open.engine.attached).to.equal(false);
          });

          // When — attached into another container
          cy.document().then((doc) => {
            const elsewhere = doc.createElement("div");
            elsewhere.style.width = "800px";
            elsewhere.style.height = "240px";
            doc.body.appendChild(elsewhere);
            open.engine.attach(elsewhere);

            // Then
            expect(renderers(elsewhere), "in the new container").to.equal(1);
            elsewhere.remove();
          });
        });
      });
    });

    describe("lifecycle", () => {
      it("dispose detaches the engine's screen and leaves its container in place", () => {
        // Given
        opened().then((open) => {
          const screen = open.engine.screenElement;

          // When
          cy.then(() => {
            open.engine.dispose();
            current = null;
          });

          // Then
          cy.then(() => {
            expect(screen?.isConnected ?? false, "screen still attached").to.equal(false);
            expect(open.container.isConnected, "the caller's container stays in the document").to.equal(true);
            open.container.remove();
          });
        });
      });
    });
  });
}
