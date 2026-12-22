import { useState } from "react";
import type { Client } from "@connectrpc/connect";
import { hostNotConnectedText, rpcFailureText } from "tddy-client-web";
import type { SessionService } from "tddy-client-web/gen/session_pb";
import type { TerminalSessionService } from "tddy-client-web/gen/terminal_session_pb";
import type { StartSessionRequestInit } from "./hooks/useSessionAttachments";
import type { StartTerminalSessionRequestInit } from "./newSessionModalRequest";
import { useHandOffStart, type HandedOff } from "./handedOffStarts";

/** The modal's start: stream `StartSession` and hand it off, then — for a Shell start — open its terminal tab. */
export type StartTheSession = (
  request: StartSessionRequestInit,
  tabFor?: (sessionId: string) => StartTerminalSessionRequestInit,
  label?: string,
) => Promise<boolean>;

/** What the modal's start does, and what it shows while and after it does it. */
export interface NewSessionModalStart {
  /**
   * Streams `StartSession` with `request` and hands the start off the moment the host names its
   * task: `onHandedOff` adds its row and opens its Progress tab. When `tabFor` is given — a Shell
   * start's follow-up — the session's terminal tab opens once the start succeeds; a tab that fails
   * leaves the session started and calls `onNotice` with why. A refusal before the task never
   * rejects: it lands in `error`, and the modal keeps its values. Resolves `true` once the start
   * has its task, `false` when it was refused before that.
   */
  start: StartTheSession;
  /** A start is in flight: the start control is disabled until it settles. */
  starting: boolean;
  /** The daemon's reason for the last refused start; `null` before one and after a success. */
  error: string | null;
}

/**
 * Starts the session the modal describes over `client` — the selected daemon's `SessionService`;
 * the request's `daemon_instance_id` names the host it runs on. The start is streamed and handed
 * off to the screen's store (`#start-tab` 7/8), which keeps reading it after the modal closes; a
 * Shell start's tab goes over the same daemon's `TerminalSessionService` once its session is
 * ready. `null` until a daemon is reachable: a start then fails with the host's absence as its
 * reason.
 */
export function useNewSessionModalStart(
  client: Client<typeof SessionService> | null,
  terminalClient: Client<typeof TerminalSessionService> | null,
  onHandedOff: (handedOff: HandedOff) => void,
  onNotice: (notice: string) => void,
): NewSessionModalStart {
  const handOff = useHandOffStart();
  const [starting, setStarting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const start = async (
    request: StartSessionRequestInit,
    tabFor?: (sessionId: string) => StartTerminalSessionRequestInit,
    label?: string,
  ): Promise<boolean> => {
    if (!client) {
      setError(hostNotConnectedText(null));
      return false;
    }
    setStarting(true);
    setError(null);
    try {
      await handOff({
        startStream: (streamed) => client.streamStartSession(streamed),
        request,
        label: label ?? request.sessionType ?? "",
        projectId: request.projectId ?? "",
        onStarted: (handedOff) => onHandedOff(handedOff),
        onSucceeded:
          tabFor === undefined
            ? undefined
            : async (sessionId: string): Promise<void> => {
                if (terminalClient === null) {
                  // The session exists either way: a tab that fails to open hands it over with a
                  // notice, never deletes it — the operator can open one from the tab menu.
                  onNotice(`The terminal tab did not open: ${hostNotConnectedText(null)}`);
                  return;
                }
                try {
                  await terminalClient.startTerminalSession(tabFor(sessionId));
                } catch (err) {
                  onNotice(`The terminal tab did not open: ${rpcFailureText(err)}`);
                }
              },
      });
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
