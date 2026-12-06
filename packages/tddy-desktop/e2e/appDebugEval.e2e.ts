/**
 * End-to-end: in the real Tddy Desktop window, under its release CSP, an approved app debug eval
 * runs through the native evaluation and its awaited value settles (`#app-debug` n5, decision D10).
 *
 * The page cannot compile code itself (`script-src 'self'`, no `unsafe-eval`), so this proves the
 * native path is the one that works. It drives the page's own hook as the native wrapper does.
 *
 * TODO(eval-desktop): extend to the full daemon path — a signed-in operator, a granted session, an
 * agent's `AppDebugEval` and the Run click — once the e2e fixture can sign in; today the harness
 * reaches only the start of GitHub sign-in (`signIn.e2e.ts`).
 */

import { aDashboard } from "./support/dashboard.js";

describe("Tddy Desktop app debug eval", () => {
  it("blocks in-page evaluation under the release CSP", async () => {
    // Given the loaded application window
    const dashboard = aDashboard();
    await dashboard.attachToDashboard();
    await dashboard.waitUntilLoaded();

    // When the page itself tries to compile code
    const compiled = await browser.execute(() => {
      try {
        // eslint-disable-next-line no-new-func
        return String(new Function("return 1")());
      } catch (error) {
        return `blocked: ${String(error)}`;
      }
    });

    // Then the CSP refuses it — the reason the native path exists
    expect(compiled).toMatch(/^blocked: /);
  });

  it("exposes the hook the native wrapper calls, which settles an awaiting function", async () => {
    // Given the loaded window with its debug hook installed
    const dashboard = aDashboard();
    await dashboard.attachToDashboard();
    await dashboard.waitUntilLoaded();
    await browser.waitUntil(
      async () => browser.execute(() => "__tddyAppDebug" in window),
      { timeout: 20_000, timeoutMsg: "the app debug hook was never installed" },
    );

    // When an approved run is started through the hook with an awaiting function
    const settled = await browser.executeAsync((done: (value: unknown) => void) => {
      const hook = (window as unknown as { __tddyAppDebug: { runApproved(id: string, fn: () => unknown): Promise<unknown> } })
        .__tddyAppDebug;
      hook
        .runApproved("e2e-run", async () => {
          await new Promise((resolve) => setTimeout(resolve, 10));
          return document.title;
        })
        .then(done, (error) => done(`rejected: ${String(error)}`));
    });

    // Then the hook settled without the page compiling anything
    expect(settled).not.toMatch(/^rejected: /);
  });
});
