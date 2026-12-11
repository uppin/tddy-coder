/**
 * Attaching to a session, and holding the connection that attach produced.
 *
 * The daemon's `ConnectSession` / `ResumeSession` reply is read into a transport-neutral
 * {@link SessionAttachmentHint} (`rpc/connections/sessionAttachment`), and the host connection opens
 * the session over whichever wire it reaches it by. What used to be two states here —
 * `connected-livekit`, carrying four LiveKit fields, and a degraded `connected-grpc` — is one
 * `connected` state carrying a {@link SessionConnection}, so no consumer branches on the wire.
 *
 * The hint is published alongside the state because a room-backed session still has one surface that
 * joins its room for itself: the chat presenter (`usePresenterRoom`). The terminal no longer
 * does — it reads its bytes off the connection — so what is left reads the routing from here rather
 * than re-deriving it from a reply nobody kept.
 *
 * Technical: `packages/tddy-web/docs/session-connections.md`.
 */

import { useCallback, useEffect, useRef, useState } from "react";
import type { Client } from "@connectrpc/connect";
import { ResumeMode, SessionService } from "tddy-client-web/gen/session_pb";
import type { ResumeSessionResponse } from "tddy-client-web/gen/session_pb";
import { attachmentHintFromReply } from "tddy-client-web";
import type { SessionAttachmentHint, SessionAttachmentState } from "tddy-client-web/connections/session";
import type { HostConnection } from "tddy-client-web/connections/types";
import { rpcFailureText } from "tddy-client-web";
import type { ResumeProgressListener } from "./resumeProgress";
import { restoredTabsNotice } from "./lib/restoredTabsNotice";

export type { SessionAttachmentState } from "tddy-client-web/connections/session";

type ConnectionClient = Client<typeof SessionService>;

/**
 * One attachment: what state it is in, and the routing it was opened with.
 *
 * The two travel together so that restoring an attachment — the drawer's fast-path select, which
 * re-focuses a runtime that is already mounted — restores both, rather than reconnecting a session
 * whose connection is still open just to learn its room again.
 */
export interface SessionAttachment {
  readonly state: SessionAttachmentState;
  /** How the daemon said to reach this session; `null` unless {@link state} is connected. */
  readonly hint: SessionAttachmentHint | null;
}

const NOT_ATTACHED: SessionAttachment = { state: { status: "idle" }, hint: null };

/**
 * The resume's reply, streamed (`#live-truth` 2/5): each event the daemon reports goes to
 * `onProgress` as it arrives, and the stream's one terminal result is the reply the attach reads.
 * A stream that ends without a result, or errors, is a failed resume — the error propagates to
 * the attach, which shows it. `mode` chooses how the daemon may bring the session back
 * (`#live-truth` 5/5); `signal` cancels the stream.
 */
async function theStreamedResume(
  client: ConnectionClient,
  sessionId: string,
  sessionToken: string,
  onProgress?: ResumeProgressListener,
  opts: { mode?: ResumeMode; signal?: AbortSignal } = {},
): Promise<ResumeSessionResponse> {
  let reply: ResumeSessionResponse | null = null;
  for await (const event of client.streamResumeSession(
    {
      sessionToken,
      sessionId,
      mode: opts.mode ?? ResumeMode.RESUME,
    },
    opts.signal === undefined ? undefined : { signal: opts.signal },
  )) {
    if (event.event.case === "result") {
      reply = event.event.value;
    } else {
      onProgress?.(event);
    }
  }
  if (reply === null) {
    throw new Error("the daemon ended the resume stream without a result");
  }
  return reply;
}

export interface UseSessionAttachmentResult {
  state: SessionAttachmentState;
  /** The routing behind {@link state}'s connection; `null` unless connected. */
  hint: SessionAttachmentHint | null;
  /** What the last Resume says of the tabs it did not bring back as they were; `null` otherwise. */
  resumeNotice: string | null;
  /** Resolves `true` once the attach is settled, `false` when it failed (the state is then `error`). */
  connectSession(sessionId: string, sessionToken: string, host: HostConnection): Promise<boolean>;
  /** Resolves `null` once the resume is settled; otherwise the failure's text (the state is then `error`).
   *  Each event the streamed resume reports goes to `onProgress` as it arrives (`#live-truth` 2/5). */
  resumeSession(
    sessionId: string,
    sessionToken: string,
    host: HostConnection,
    onProgress?: ResumeProgressListener,
    opts?: { mode?: ResumeMode; signal?: AbortSignal },
  ): Promise<string | null>;
  deleteSession(
    sessionId: string,
    sessionToken: string,
    client: ConnectionClient,
  ): Promise<void>;
  signalSession(
    sessionId: string,
    signal: number,
    sessionToken: string,
    client: ConnectionClient,
  ): Promise<void>;
  /** Restore an already-open attachment without an RPC round-trip — used by the screen's fast-path
   *  select (switching focus to a session whose runtime is already mounted in the registry). */
  restore(attachment: SessionAttachment): void;
  reset(): void;
}

/**
 * How long a Terminate (`signalSession`) waits for its answer: the daemon's SIGTERM grace
 * (30 s by default) plus the slack a forwarded stop allows (`#hard-stop` 1/5). A stop answers
 * only once the agent is gone, so the default unary timeout would give up on a stopped agent
 * that simply used its whole grace.
 */
export const TERMINATE_CALL_TIMEOUT_MS = 40_000;

export function useSessionAttachment(): UseSessionAttachmentResult {
  const [attachment, setAttachment] = useState<SessionAttachment>(NOT_ATTACHED);
  const [resumeNotice, setResumeNotice] = useState<string | null>(null);

  // Whether this hook's owner is still mounted. An attach is an in-flight RPC, and the connection
  // it produces is opened *after* the reply lands — which can be after the screen that asked for it
  // has gone. Nothing downstream ever sees such a connection, so nothing downstream can close one:
  // it is opened here and it has to be released here.
  const mounted = useRef(true);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);

  /**
   * Attach `sessionId` on `host` with whichever reply the caller's RPC produced.
   *
   * The reply is turned into a hint and the host opens the session over it — the one place the
   * LiveKit fields of the reply are read, and the branch (`resp.livekitRoom !== ""`) that used to
   * decide which of two statuses every consumer would then have to handle.
   *
   * The failure is shown as the `error` state *and* reported to the caller as its text: the caller
   * holds an attach claim for this session, and only it can give the claim back.
   */
  const attach = useCallback(
    async (
      sessionId: string,
      host: HostConnection,
      call: (client: ConnectionClient) => Promise<{
        livekitRoom: string;
        livekitUrl: string;
        livekitServerIdentity: string;
      }>,
      signal?: AbortSignal,
    ): Promise<string | null> => {
      setAttachment({ state: { status: "connecting", sessionId }, hint: null });
      try {
        const reply = await call(host.clientFor(SessionService));
        const hint = attachmentHintFromReply(sessionId, reply);
        const connection = host.openSession(sessionId, hint);
        if (!mounted.current) {
          // The reply outlived its screen. The connection is already open — a LiveKit one has
          // started joining a room — and the registry that would otherwise own it will never be
          // told about this one.
          connection.close();
          return null;
        }
        setAttachment({ state: { status: "connected", connection }, hint });
        return null;
      } catch (err) {
        // The daemon's own words, without the transport's `[code]` (see `rpcFailureText`).
        const failure = rpcFailureText(err);
        if (signal?.aborted) {
          // The call was cancelled, not refused: the selection has moved on and reset this
          // attachment, and a cancelled resume is not the new selection's error to show.
          return failure;
        }
        setAttachment({ state: { status: "error", error: failure }, hint: null });
        return failure;
      }
    },
    [],
  );

  const connectSession = useCallback(
    async (sessionId: string, sessionToken: string, host: HostConnection): Promise<boolean> => {
      const failure = await attach(sessionId, host, (client) =>
        client.connectSession({ sessionToken, sessionId }),
      );
      return failure === null;
    },
    [attach],
  );

  const resumeSession = useCallback(
    async (
      sessionId: string,
      sessionToken: string,
      host: HostConnection,
      onProgress?: ResumeProgressListener,
      opts?: { mode?: ResumeMode; signal?: AbortSignal },
    ) => {
      setResumeNotice(null);
      const failure = await attach(
        sessionId,
        host,
        async (client) => {
          const reply = await theStreamedResume(client, sessionId, sessionToken, onProgress, opts);
          setResumeNotice(restoredTabsNotice(reply.restoredTabs));
          return reply;
        },
        opts?.signal,
      );
      return failure;
    },
    [attach],
  );

  const deleteSession = useCallback(
    async (sessionId: string, sessionToken: string, client: ConnectionClient) => {
      try {
        await client.deleteSession({ sessionToken, sessionId });
        setAttachment(NOT_ATTACHED);
      } catch (err) {
        setAttachment({ state: { status: "error", error: rpcFailureText(err) }, hint: null });
      }
    },
    [],
  );

  const signalSession = useCallback(
    async (sessionId: string, signal: number, sessionToken: string, client: ConnectionClient) => {
      try {
        // A stop answers only once the agent is gone — up to the daemon's SIGTERM grace (30 s
        // by default) plus its answer slack — so the call waits that long instead of the
        // transport default (#hard-stop 1/5).
        await client.signalSession(
          { sessionToken, sessionId, signal },
          { timeoutMs: TERMINATE_CALL_TIMEOUT_MS },
        );
      } catch (err) {
        setAttachment({ state: { status: "error", error: rpcFailureText(err) }, hint: null });
      }
    },
    [],
  );

  const restore = useCallback((next: SessionAttachment) => {
    setAttachment(next);
  }, []);

  const reset = useCallback(() => {
    setAttachment(NOT_ATTACHED);
    setResumeNotice(null);
  }, []);

  return {
    state: attachment.state,
    hint: attachment.hint,
    resumeNotice,
    connectSession,
    resumeSession,
    deleteSession,
    signalSession,
    restore,
    reset,
  };
}
