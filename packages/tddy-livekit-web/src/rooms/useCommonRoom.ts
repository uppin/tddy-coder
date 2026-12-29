import { useEffect, useRef, useState } from "react";
import { ConnectionState, Room, RoomEvent } from "livekit-client";
import { TokenService } from "tddy-client-web/gen/token_pb";
import { tddyDebug } from "tddy-client-web";
import { useHttpClient } from "tddy-client-web";

const dbg = tddyDebug("tddy:presenter:room");
const roomDbg = tddyDebug("tddy:rpc:livekit-room");

import type { CommonRoomStatus, RoomState } from "tddy-client-web";
import { asHandle } from "../roomHandle";
export type { CommonRoomStatus };

/** {@link useCommonRoom}, with the room as the opaque handle the rest of the app holds. */
export function useCommonRoomHandle(
  url: string | undefined,
  roomName: string | undefined,
  identity: string | undefined,
): RoomState {
  const { room, status, error } = useCommonRoom(url, roomName, identity);
  return { room: asHandle(room), status, error };
}

/**
 * Joins a shared LiveKit room (presence / participant list). Disconnects on unmount or when inputs change.
 *
 * `roomFactory` is a test-injection seam (mirrors `RpcTransportProviderProps.liveKitFactory`) for
 * substituting the `Room` object itself — the only way a test can drive the *join* through this
 * hook's real code path, including the case where it fails. No production caller passes it.
 */
export function useCommonRoom(
  url: string | undefined,
  roomName: string | undefined,
  identity: string | undefined,
  roomFactory: () => Room = () => new Room(),
): { room: Room | null; status: CommonRoomStatus; error: string | null } {
  const [room, setRoom] = useState<Room | null>(null);
  const [status, setStatus] = useState<CommonRoomStatus>("idle");
  const [error, setError] = useState<string | null>(null);
  const tokenClient = useHttpClient(TokenService);
  const refreshTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const roomRef = useRef<Room | null>(null);

  // Read the factory through a ref rather than depending on it: what to (re)join is decided by the
  // room's coordinates (url/name/identity), never by the identity of the function that constructs
  // the object. A caller passing an inline arrow — including this hook's own default — would
  // otherwise disconnect and rejoin the room on every single render.
  const roomFactoryRef = useRef(roomFactory);
  roomFactoryRef.current = roomFactory;

  useEffect(() => {
    const u = url?.trim();
    const rn = roomName?.trim();
    const id = identity?.trim();
    if (!u || !rn || !id) {
      setStatus("idle");
      setError(null);
      setRoom(null);
      return;
    }

    let cancelled = false;
    let joining = false;
    let retryTimer: ReturnType<typeof setTimeout> | null = null;
    let retryDelayMs = 1_000;

    const clearRefresh = () => {
      if (refreshTimerRef.current) {
        clearTimeout(refreshTimerRef.current);
        refreshTimerRef.current = null;
      }
    };

    const clearRetry = () => {
      if (retryTimer) {
        clearTimeout(retryTimer);
        retryTimer = null;
      }
    };

    // A `Disconnected` room is terminal: LiveKit will not resume it, so the only recovery is a
    // fresh join (new token, new `Room`). Retry with backoff while the page stays open, and let
    // a wake/`online` event cut the wait short — see `onResume`.
    const scheduleRetry = () => {
      if (cancelled || joining || retryTimer) return;
      retryTimer = setTimeout(() => {
        retryTimer = null;
        void run();
      }, retryDelayMs);
      retryDelayMs = Math.min(retryDelayMs * 2, 30_000);
    };

    const run = async () => {
      if (cancelled || joining) return;
      joining = true;
      clearRetry();
      clearRefresh();
      setStatus("connecting");
      setError(null);
      setRoom(null);
      roomRef.current?.disconnect();
      roomRef.current = null;

      try {
        // No `sessionToken` is passed here on purpose: `token.TokenService` carries the field, so
        // `createAuthGateInterceptor` fills it with a request-time-fresh access token on the way
        // out (see `src/rpc/authGateInterceptor.ts`). Reading one from auth state here would send
        // a staler credential than the gate's, and would couple this hook to an `AuthProvider`.
        // The daemon's registration of the mint refuses an unauthenticated caller.
        const res = await tokenClient.generateToken({ room: rn, identity: id });
        if (cancelled) return;

        const ttlMs = Number(res.ttlSeconds) * 1000;
        const refreshInMs = Math.max(0, ttlMs - 60 * 1000);
        const scheduleRefresh = (delayMs: number) => {
          clearRefresh();
          refreshTimerRef.current = setTimeout(async () => {
            try {
              const next = await tokenClient.refreshToken({ room: rn, identity: id });
              const nextTtlMs = Number(next.ttlSeconds) * 1000;
              scheduleRefresh(Math.max(0, nextTtlMs - 60 * 1000));
            } catch {
              // Token refresh failure does not tear down the room; LiveKit may reconnect with existing session.
            }
          }, delayMs);
        };
        scheduleRefresh(refreshInMs);

        const liveRoom = roomFactoryRef.current();
        roomRef.current = liveRoom;

        // Diagnostic: log participant churn in this presenter room. Duplicate/departing
        // participants (multiple browser-* identities, or a `daemon-dev` coder alongside the
        // per-session `daemon-dev-<id>`) can silently break the presenter stream, whose transport
        // filters inbound frames by the target participant identity.
        const logParticipants = (label: string) => {
          const remotes = Array.from(liveRoom.remoteParticipants.values()).map((p) => p.identity);
          dbg("%s room=%o self=%o remotes(%d)=%o", label, rn, id, remotes.length, remotes);
        };
        liveRoom.on(RoomEvent.ParticipantConnected, (p) => {
          dbg("participant JOINED identity=%o", p.identity);
          logParticipants("after-join");
        });
        liveRoom.on(RoomEvent.ParticipantDisconnected, (p) => {
          dbg("participant LEFT identity=%o", p.identity);
          logParticipants("after-leave");
        });
        liveRoom.on(RoomEvent.Disconnected, (reason) => {
          dbg("room DISCONNECTED reason=%o", reason);
          // Terminal drop (mobile sleep kills the socket/ICE and exhausts the SDK's own
          // reconnect budget): this room will never resume, so queue a fresh join. Guarded
          // so the disconnect `run` itself performs on the previous room cannot queue one.
          if (!cancelled && !joining && roomRef.current === liveRoom) scheduleRetry();
        });
        liveRoom.on(RoomEvent.Reconnecting, () => dbg("room RECONNECTING"));
        liveRoom.on(RoomEvent.Reconnected, () => {
          dbg("room RECONNECTED");
          logParticipants("after-reconnect");
        });

        await liveRoom.connect(u, res.token);
        if (cancelled) {
          liveRoom.disconnect();
          roomRef.current = null;
          return;
        }
        logParticipants("after-connect");
        retryDelayMs = 1_000;
        setRoom(liveRoom);
        setStatus("connected");
      } catch (e) {
        if (cancelled) return;
        clearRefresh();
        setError(e instanceof Error ? e.message : String(e));
        setStatus("error");
        setRoom(null);
        roomRef.current?.disconnect();
        roomRef.current = null;
        joining = false;
        scheduleRetry();
        return;
      }
      joining = false;
    };

    // Mobile wake: the OS freezes timers and sockets while the page is hidden, so the backoff
    // above may not have run — rejoin immediately on return to foreground / network, unless
    // the SDK is already connected or reconnecting on its own.
    const onResume = () => {
      if (typeof document !== "undefined" && document.visibilityState === "hidden") return;
      const state = roomRef.current?.state;
      if (state === ConnectionState.Connected || state === ConnectionState.Connecting || state === ConnectionState.Reconnecting) return;
      clearRetry();
      retryDelayMs = 1_000;
      void run();
    };
    document.addEventListener("visibilitychange", onResume);
    window.addEventListener("pageshow", onResume);
    window.addEventListener("online", onResume);

    void run();

    return () => {
      cancelled = true;
      clearRefresh();
      clearRetry();
      document.removeEventListener("visibilitychange", onResume);
      window.removeEventListener("pageshow", onResume);
      window.removeEventListener("online", onResume);
      roomRef.current?.disconnect();
      roomRef.current = null;
      setRoom(null);
    };
  }, [url, roomName, identity, tokenClient]);

  return { room, status, error };
}

function commonRoomStatusFromConnectionState(state: ConnectionState): CommonRoomStatus {
  switch (state) {
    case ConnectionState.Connected:
      return "connected";
    case ConnectionState.Connecting:
    case ConnectionState.Reconnecting:
    case ConnectionState.Disconnected:
      return "connecting";
    default:
      return "connecting";
  }
}

/**
 * Observes an existing common-room LiveKit connection (e.g. from `SelectedDaemonProvider`)
 * without opening a second join to the lobby.
 */
export function useObservedCommonRoomStatus(room: Room | null): {
  status: CommonRoomStatus;
  error: string | null;
} {
  const [status, setStatus] = useState<CommonRoomStatus>(() =>
    room ? commonRoomStatusFromConnectionState(room.state) : "idle",
  );
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!room) {
      setStatus("idle");
      setError(null);
      return;
    }

    const syncStatus = () => {
      const state = room.state;
      roomDbg("connection state room=%o state=%o", room.name, state);
      if (state === ConnectionState.Connected) setError(null);
      setStatus(commonRoomStatusFromConnectionState(state));
    };
    const onDisconnected = (reason?: unknown) => {
      roomDbg("disconnected room=%o reason=%o", room.name, reason ?? "unknown");
      setStatus("error");
      setError(`LiveKit disconnected (reason=${String(reason ?? "unknown")}).`);
    };
    const onReconnecting = () => roomDbg("reconnecting room=%o", room.name);
    const onReconnected = () => {
      roomDbg("reconnected room=%o", room.name);
      setError(null);
      syncStatus();
    };

    syncStatus();
    room.on(RoomEvent.ConnectionStateChanged, syncStatus);
    room.on(RoomEvent.Disconnected, onDisconnected);
    room.on(RoomEvent.Reconnecting, onReconnecting);
    room.on(RoomEvent.Reconnected, onReconnected);

    return () => {
      room.off(RoomEvent.ConnectionStateChanged, syncStatus);
      room.off(RoomEvent.Disconnected, onDisconnected);
      room.off(RoomEvent.Reconnecting, onReconnecting);
      room.off(RoomEvent.Reconnected, onReconnected);
    };
  }, [room]);

  return { status, error };
}
