/**
 * Unit tests: this window attaches to its daemon for the app debug tools (`#app-debug` n1).
 *
 * The daemon is an in-memory `AppDebugService`; what the window reports is asserted through the
 * `onChange` it was given.
 *
 * PRD: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-tools.md (§ The windows).
 */

import { describe, it, expect } from "bun:test";
import { Code, createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { AppDebugService, WindowTarget } from "../gen/app_debug_pb";
import { attachThisWindow, type WindowAttachment } from "./attach";

const OPERATOR_TOKEN = "operator-token";

/** A daemon that answers an attach with `on`, then holds the stream open until the page leaves. */
function aDaemonReportingTheTools(on: boolean): { backend: InMemoryRpcBackend; ended: Promise<void> } {
  let markEnded: () => void = () => {};
  const ended = new Promise<void>((resolve) => {
    markEnded = resolve;
  });
  const backend = anInMemoryRpcBackend().implement(AppDebugService, {
    async *attachWindow(_request, context) {
      yield {
        frame: {
          case: "availability",
          value: { windowId: "window-1", target: WindowTarget.BROWSER, on },
        },
      };
      await new Promise<void>((resolve) => context.signal.addEventListener("abort", () => resolve()));
      markEnded();
    },
  });
  return { backend, ended };
}

/** Attach through `backend`, collecting every reported change. */
function attachThrough(backend: InMemoryRpcBackend) {
  const changes: WindowAttachment[] = [];
  // The page's own `onChange` is the signal the async work is done — no timer guesses when.
  let awaken: () => void = () => {};
  /**
   * Resolves once the page has reported `count` times. The deadline only bounds failure: the
   * resolution is the report itself, and 1s is far above what an in-memory transport needs.
   */
  const reported = (count: number): Promise<void> =>
    changes.length >= count
      ? Promise.resolve()
      : new Promise<void>((resolve, reject) => {
          awaken = () => {
            if (changes.length >= count) resolve();
          };
          setTimeout(
            () => reject(new Error(`the page reported ${changes.length} times, expected ${count}`)),
            1_000,
          );
        });

  const handle = attachThisWindow({
    client: createClient(AppDebugService, backend.transport()),
    sessionToken: OPERATOR_TOKEN,
    userAgent: "a browser",
    pagePath: "/",
    capabilities: ["list"],
    onChange: (attachment) => {
      changes.push(attachment);
      awaken();
    },
  });
  return { handle, changes, reported };
}

describe("attaching this window for the app debug tools", () => {
  it("reports the window attached and on only once the daemon says the tools are on", async () => {
    // Given a daemon whose tools are effectively on
    const { backend } = aDaemonReportingTheTools(true);

    // When this window attaches
    const { changes, reported } = attachThrough(backend);
    await reported(2);

    // Then it went from detached to attached-and-on, with the daemon's window id and target
    expect(changes).toEqual([
      { kind: "detached" },
      { kind: "attached", windowId: "window-1", target: WindowTarget.BROWSER, on: true },
    ]);
  });

  it("stays attached but off while the daemon reports the tools off", async () => {
    // Given a daemon whose tools are switched off
    const { backend } = aDaemonReportingTheTools(false);

    // When this window attaches
    const { changes, reported } = attachThrough(backend);
    await reported(2);

    // Then the window knows it is attached, and that nothing may be captured or shown
    expect(changes.at(-1)).toEqual({
      kind: "attached",
      windowId: "window-1",
      target: WindowTarget.BROWSER,
      on: false,
    });
  });

  it("detaching ends the stream and reports the window detached", async () => {
    // Given an attached window
    const { backend, ended } = aDaemonReportingTheTools(true);
    const { handle, changes, reported } = attachThrough(backend);
    await reported(2);

    // When the operator detaches it
    handle.detach();
    await ended;

    // Then the daemon saw the stream end, and the window reports itself detached
    expect(changes.at(-1)).toEqual({ kind: "detached" });
  });

  it("a daemon refusing the attach leaves the window detached without throwing", async () => {
    // Given a daemon with no eligible project
    const backend = anInMemoryRpcBackend().failWith(
      AppDebugService.method.attachWindow,
      Code.FailedPrecondition,
      "no project of this daemon matches the app debug URL list",
    );

    // When this window attaches
    const { changes, reported } = attachThrough(backend);
    await reported(1);

    // Then it never left `detached`
    expect(changes).toEqual([{ kind: "detached" }]);
  });
});
