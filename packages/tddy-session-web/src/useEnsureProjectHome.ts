import { useCallback } from "react";
import { Code, ConnectError, type Client } from "@connectrpc/connect";
import type {
  EnsureProjectHomeSessionResponse,
  SessionService,
} from "tddy-client-web/gen/session_pb";
import type { StartSessionRequestInit } from "tddy-session-create-web";
import { unservedService } from "tddy-client-web";
import type { ResumeProgressListener } from "./resumeProgress";

/** What the screen does with the outcomes of an ensure beyond selecting the session it returns. */
export interface EnsureProjectHomeHandlers {
  /**
   * The session a start spec set main up with (or replaced it with), in place of `onEnsured`: a
   * newly started session is selected and attached the way a created one is.
   */
  onStarted?: (sessionId: string) => void;
  /**
   * The daemon has no main for the project (`NOT_FOUND`): none is recorded, or the recorded one no
   * longer exists and the daemon cleared it. The screen re-reads the registry and opens the setup
   * pane; the ensure then resolves, since the operator was sent somewhere to act on it.
   */
  onNoMain?: (projectId: string) => void;
}

/**
 * Ensures a project's main. `ensure` streams `StreamEnsureProjectHomeSession` (`#live-truth` 2/5):
 * each event the daemon reports goes to `onProgress` as it arrives, so the reactivation's toast can
 * list the ensure's steps while it runs (`#live-truth` 5/5). Selecting the main it brings back is
 * the caller's act — the pinned entry selects it before the ensure streams, and the result changes
 * nothing about that selection. `start` sets main up — or replaces it — from the New-session form's
 * start spec, still answered in one reply. A refusal rejects with the daemon's reason, which the
 * reactivation's toast or the setup form shows (`#project-home` 4/7).
 *
 * PRD: docs/ft/web/session-drawer.md
 */
export function useEnsureProjectHome(
  client: Client<typeof SessionService> | null,
  sessionToken: string,
  onEnsured: (sessionId: string) => void,
  { onStarted, onNoMain }: EnsureProjectHomeHandlers = {},
): {
  ensure: (
    projectId: string,
    daemonInstanceId: string,
    opts?: { onProgress?: ResumeProgressListener; signal?: AbortSignal },
  ) => Promise<void>;
  start: (projectId: string, daemonInstanceId: string, spec: StartSessionRequestInit) => Promise<void>;
} {
  const ensureSession = useCallback(
    async (projectId: string, daemonInstanceId: string, start?: StartSessionRequestInit) => {
      if (!client) throw new Error("not connected to a daemon");
      const response = await client.ensureProjectHomeSession({
        sessionToken,
        projectId,
        daemonInstanceId,
        start,
      });
      if (!response.session) throw new Error("the daemon returned no home session");
      return response.session.sessionId;
    },
    [client, sessionToken],
  );

  const ensure = useCallback(
    async (
      projectId: string,
      daemonInstanceId: string,
      opts: { onProgress?: ResumeProgressListener; signal?: AbortSignal } = {},
    ): Promise<void> => {
      if (!client) throw new Error("not connected to a daemon");
      try {
        let response: EnsureProjectHomeSessionResponse | null = null;
        for await (const event of client.streamEnsureProjectHomeSession(
          { sessionToken, projectId, daemonInstanceId },
          opts.signal === undefined ? undefined : { signal: opts.signal },
        )) {
          if (event.event.case === "result") {
            response = event.event.value;
          } else {
            opts.onProgress?.(event);
          }
        }
        if (response === null) {
          throw new Error("the daemon ended the ensure stream without a result");
        }
      } catch (e: unknown) {
        if (onNoMain && isNoMain(e)) {
          onNoMain(projectId);
          return;
        }
        throw e;
      }
    },
    [client, sessionToken, onNoMain],
  );

  const start = useCallback(
    async (projectId: string, daemonInstanceId: string, spec: StartSessionRequestInit) => {
      const sessionId = await ensureSession(projectId, daemonInstanceId, spec);
      (onStarted ?? onEnsured)(sessionId);
    },
    [ensureSession, onStarted, onEnsured],
  );

  return { ensure, start };
}

/** The daemon's "this project has no main" — not a daemon that does not serve the RPC at all. */
export function isNoMain(error: unknown): boolean {
  return ConnectError.from(error).code === Code.NotFound && unservedService(error) === null;
}
