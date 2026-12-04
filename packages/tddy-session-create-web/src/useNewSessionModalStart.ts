import { useState } from "react";
import type { Client } from "@connectrpc/connect";
import { hostNotConnectedText, rpcFailureText } from "tddy-client-web";
import type { SessionService } from "tddy-client-web/gen/session_pb";
import type { TerminalSessionService } from "tddy-client-web/gen/terminal_session_pb";
import type { StartSessionRequestInit } from "./hooks/useSessionAttachments";
import type { StartTerminalSessionRequestInit } from "./newSessionModalRequest";

/** The modal's start: `StartSession`, then — for a Shell start — the session's terminal tab. */
export type StartTheSession = (
  request: StartSessionRequestInit,
  tabFor?: (sessionId: string) => StartTerminalSessionRequestInit,
) => Promise<boolean>;

/** What the modal's start does, and what it shows while and after it does it. */
export interface NewSessionModalStart {
  /**
   * Sends `StartSession` with `request` and hands the started session's id to `onStarted`. When
   * `tabFor` is given — a Shell start's follow-up — it also opens that session's terminal tab; a
   * tab that fails leaves the session started and `onStarted` carries the daemon's reason as the
   * notice. A refusal never rejects: it lands in `error`, and the modal keeps its values. Resolves
   * `true` when a session started (tab or no tab), `false` when the start itself was refused.
   */
  start: StartTheSession;
  /** A start is in flight: the start control is disabled until it settles. */
  starting: boolean;
  /** The daemon's reason for the last refused start; `null` before one and after a success. */
  error: string | null;
}

/**
 * Starts the session the modal describes over `client` — the selected daemon's `SessionService`;
 * the request's `daemon_instance_id` names the host it runs on. A Shell start's tab goes over the
 * same daemon's `TerminalSessionService`. `null` until a daemon is reachable: a start then fails
 * with the host's absence as its reason.
 */
export function useNewSessionModalStart(
  client: Client<typeof SessionService> | null,
  terminalClient: Client<typeof TerminalSessionService> | null,
  onStarted: (sessionId: string, notice?: string) => void,
): NewSessionModalStart {
  const [starting, setStarting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const start = async (
    request: StartSessionRequestInit,
    tabFor?: (sessionId: string) => StartTerminalSessionRequestInit,
  ): Promise<boolean> => {
    if (!client) {
      setError(hostNotConnectedText(null));
      return false;
    }
    setStarting(true);
    setError(null);
    try {
      const res = await client.startSession(request);
      if (tabFor === undefined) {
        onStarted(res.sessionId);
      } else if (terminalClient === null) {
        // The session exists either way: a tab that fails to open hands it over with a notice,
        // never deletes it — the operator can open one from the tab menu.
        onStarted(res.sessionId, `The terminal tab did not open: ${hostNotConnectedText(null)}`);
      } else {
        try {
          await terminalClient.startTerminalSession(tabFor(res.sessionId));
          onStarted(res.sessionId);
        } catch (err) {
          onStarted(res.sessionId, `The terminal tab did not open: ${rpcFailureText(err)}`);
        }
      }
      return true;
    } catch (err) {
      setError(rpcFailureText(err));
      return false;
    } finally {
      setStarting(false);
    }
  };

  return { start, starting, error };
}
