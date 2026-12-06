/**
 * Attach this dashboard window to its own daemon, so sessions the operator switched on can reach it
 * (`#app-debug` n1). The page attaches with the operator's own token over its daemon transport —
 * HTTP in a browser, the IPC bridge in Tddy Desktop — and the daemon, not the page, decides which
 * target the window is.
 *
 * The window shows a banner while the daemon reports the tools effectively on, and nothing else.
 *
 * PRD: docs/ft/coder/app-debug-tools.md (§ The windows).
 */

import type { Client } from "@connectrpc/connect";
import type {
  AnswerRequestRequest,
  AppDebugService,
  WindowRequest,
  WindowTarget,
} from "../gen/app_debug_pb";

/** Where this window stands with its daemon. */
export type WindowAttachment =
  | { readonly kind: "detached" }
  | {
      readonly kind: "attached";
      readonly windowId: string;
      readonly target: WindowTarget;
      /** True while the daemon reports the debug tools effectively on. */
      readonly on: boolean;
    };

export interface AttachThisWindowOptions {
  readonly client: Client<typeof AppDebugService>;
  readonly sessionToken: string;
  readonly userAgent: string;
  readonly pagePath: string;
  readonly capabilities: readonly string[];
  /** Called with every change, starting with `detached`. */
  readonly onChange: (attachment: WindowAttachment) => void;
  /**
   * `#app-debug` n2: answers a `WindowRequest` that arrived on the attach stream; the attach
   * client sends the result back with `AnswerRequest`. Without it, requests are left unanswered.
   */
  readonly answer?: (request: WindowRequest) => Promise<AnswerRequestRequest["answer"]>;
}

export interface AttachedWindowHandle {
  /** End the attach stream; reports `detached`. */
  detach(): void;
}

/** Attach this window. A daemon that refuses the attach (no eligible project, tools off) leaves it
 *  detached; nothing is retried until the next call. */
export function attachThisWindow(options: AttachThisWindowOptions): AttachedWindowHandle {
  const { client, sessionToken, userAgent, pagePath, capabilities, onChange } = options;
  const controller = new AbortController();
  /** Whether the window currently reports itself attached — a `detached` report is a transition. */
  let attached = false;
  let ended = false;

  const reportDetached = () => {
    if (!attached) return;
    attached = false;
    onChange({ kind: "detached" });
  };

  // The window starts detached and learns it is attached only from the daemon's first frame.
  onChange({ kind: "detached" });

  void (async () => {
    try {
      for await (const frame of client.attachWindow(
        { sessionToken, userAgent, pagePath, capabilities: [...capabilities] },
        { signal: controller.signal },
      )) {
        if (frame.frame.case !== "availability") continue;
        const { windowId, target, on } = frame.frame.value;
        attached = true;
        onChange({ kind: "attached", windowId, target, on });
      }
      // The daemon closed the stream: the window is no longer attached.
      reportDetached();
    } catch {
      // A refused attach (no eligible project, tools off) or a dropped stream leaves the window
      // detached — which it already reports when it never got attached — and nothing is retried.
      reportDetached();
    }
  })();

  return {
    detach() {
      if (ended) return;
      ended = true;
      controller.abort();
      reportDetached();
    },
  };
}
