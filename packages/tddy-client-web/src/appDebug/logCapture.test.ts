/**
 * Acceptance tests: the page's log capture and its log mask for the app debug tools
 * (`#app-debug` n2).
 *
 * The capture hooks a fake console and a fake `debug` log function, so what it records is asserted
 * without touching the test runner's own console.
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-logs.md.
 */

import { describe, it, expect } from "bun:test";
import { createLogCapture, type CaptureTargets } from "./logCapture";
import { createMaskControl } from "./maskControl";

const A_DAEMON_TOKEN = "v2.eyJsb2dpbiI6Im9wZXJhdG9yIn0.c2lnbmF0dXJl";

/** A page's console and `debug` log function, recording nothing themselves. */
function aPage(): CaptureTargets & { tick: () => void } {
  let clock = 1_000;
  const silent = () => {};
  return {
    console: { debug: silent, log: silent, info: silent, warn: silent, error: silent },
    debug: { log: silent },
    now: () => clock,
    tick: () => {
      clock += 1;
    },
  };
}

describe("the page's log capture", () => {
  it("redacts a daemon token in a console line before storing it", () => {
    // Given a capture started on a page
    const page = aPage();
    const capture = createLogCapture(page);
    capture.start();

    // When the page logs a line carrying a daemon session token and a bearer header
    page.console.warn(`[tddy][rpc] retrying with ${A_DAEMON_TOKEN} and Authorization: Bearer abc.def`);

    // Then the stored line keeps its text but neither secret
    const [line] = capture.read(0, 10).lines;
    expect(line.level).toBe("warn");
    expect(line.namespace).toBe("console");
    expect(line.text).toBe("[tddy][rpc] retrying with <redacted> and Authorization: Bearer <redacted>");
  });

  it("keeps the newest 2000 lines with a monotonic cursor", () => {
    // Given a capture started on a page
    const page = aPage();
    const capture = createLogCapture(page);
    capture.start();

    // When the page logs 2005 lines
    for (let i = 0; i < 2005; i += 1) {
      page.console.log(`line ${i}`);
      page.tick();
    }

    // Then the oldest five are gone, the cursor keeps counting, and reading on returns nothing new
    const all = capture.read(0, 5000);
    expect(all.lines.length).toBe(2000);
    expect(all.lines[0].seq).toBe(5);
    expect(all.lines[0].text).toBe("line 5");
    expect(all.lines[1999].seq).toBe(2004);
    expect(all.nextCursor).toBe(2005);
    expect(capture.read(all.nextCursor, 10).lines).toEqual([]);
  });

  it("does not persist a mask a tool set across a reload", () => {
    // Given a window loaded with the configured mask, and a browser store standing in for
    // localStorage
    const store = new Map<string, string>([["debug", "tddy:term:*"]]);
    const applied: string[] = [];
    const aLoad = () =>
      createMaskControl({
        configured: () => store.get("debug") ?? "",
        apply: (mask) => applied.push(mask),
      });
    const beforeReload = aLoad();

    // When a tool sets a tddy mask, and the page then reloads
    beforeReload.set("tddy:rpc:*");
    const running = beforeReload.current();
    const afterReload = aLoad();

    // Then the mask ran until the reload, the store was never written, and the reload restored the
    // configured mask
    expect(running).toBe("tddy:rpc:*");
    expect(applied).toEqual(["tddy:rpc:*"]);
    expect(store.get("debug")).toBe("tddy:term:*");
    expect(afterReload.current()).toBe("tddy:term:*");
  });
});

describe("the page's log capture (unit)", () => {
  it("records debug namespaces it has seen, and nothing before start or after stop", () => {
    // Given a capture on a page
    const page = aPage();
    const capture = createLogCapture(page);

    // When the page logs before start, during, and after stop
    page.debug.log("tddy:rpc:transport ignored before start");
    capture.start();
    page.debug.log("tddy:rpc:transport connected");
    page.debug.log("tddy:term:replay replayed");
    const seen = capture.namespacesSeen();
    capture.stop();
    page.console.log("after stop");

    // Then only the started span was captured, and stopping cleared the buffer
    expect(seen).toEqual(["tddy:rpc:transport", "tddy:term:replay"]);
    expect(capture.read(0, 10).lines).toEqual([]);
  });

  it("leaves a line without secrets unchanged", () => {
    // Given a capture started on a page
    const page = aPage();
    const capture = createLogCapture(page);
    capture.start();

    // When the page logs an ordinary line
    page.console.info("[tddy][hosts] 3 hosts online");

    // Then it is stored verbatim
    expect(capture.read(0, 1).lines[0].text).toBe("[tddy][hosts] 3 hosts online");
  });
});
