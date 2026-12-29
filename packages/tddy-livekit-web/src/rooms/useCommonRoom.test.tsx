import { afterEach, describe, expect, test } from "bun:test";
import { create } from "@bufbuild/protobuf";
import { act, cleanup, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { ConnectionState, RoomEvent, type Room } from "livekit-client";
import { ClientsProvider, type ClientsPort } from "tddy-client-web";
import { GenerateTokenResponseSchema, RefreshTokenResponseSchema, TokenService } from "tddy-client-web/gen/token_pb";
import { aClientsPortDouble } from "tddy-client-web/testkit";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { useCommonRoom, useObservedCommonRoomStatus } from "./useCommonRoom";

/**
 * Regression tests for the mobile-wake disconnect: a phone that sleeps kills the room's
 * WebSocket/ICE, LiveKit emits a terminal `Disconnected`, and the page used to sit on
 * "Not connected" until a manual reload re-ran the one-shot join.
 */

afterEach(cleanup);

type Handler = (...args: never[]) => void;

/** A `Room` double with real event subscription, so a test can drop and rejoin it. */
class FakeRoom {
  state = ConnectionState.Disconnected;
  remoteParticipants = new Map();
  name = "tddy-lobby";
  connectCalls = 0;
  private handlers = new Map<string, Set<Handler>>();

  on(event: string, handler: Handler): this {
    if (!this.handlers.has(event)) this.handlers.set(event, new Set());
    this.handlers.get(event)!.add(handler);
    return this;
  }

  off(event: string, handler: Handler): this {
    this.handlers.get(event)?.delete(handler);
    return this;
  }

  emit(event: string, ...args: unknown[]): void {
    for (const handler of [...(this.handlers.get(event) ?? [])]) (handler as (...a: unknown[]) => void)(...args);
  }

  async connect(): Promise<void> {
    this.connectCalls += 1;
    this.state = ConnectionState.Connected;
  }

  disconnect(): void {
    this.state = ConnectionState.Disconnected;
  }

  /** Simulate the terminal drop LiveKit reports after a mobile sleep. */
  drop(): void {
    this.state = ConnectionState.Disconnected;
    this.emit(RoomEvent.Disconnected, undefined);
  }
}

function aTokenBackend() {
  return anInMemoryRpcBackend()
    .onUnary(TokenService.method.generateToken, () =>
      create(GenerateTokenResponseSchema, { token: "common-room-jwt", ttlSeconds: 3600n }),
    )
    .onUnary(TokenService.method.refreshToken, () =>
      create(RefreshTokenResponseSchema, { token: "common-room-jwt", ttlSeconds: 3600n }),
    );
}

function inPort(port: ClientsPort) {
  return ({ children }: { children: ReactNode }) => <ClientsProvider port={port}>{children}</ClientsProvider>;
}

describe("useCommonRoom after a terminal disconnect", () => {
  test("rejoins with a fresh token when the page becomes visible again", async () => {
    // Given a joined common room
    const backend = aTokenBackend();
    const rooms: FakeRoom[] = [];
    const { result } = renderHook(
      () => useCommonRoom("ws://livekit.test:7880", "tddy-lobby", "web-alice", () => {
        const room = new FakeRoom();
        rooms.push(room);
        return room as unknown as Room;
      }),
      { wrapper: inPort(aClientsPortDouble(backend)) },
    );
    await waitFor(() => expect(result.current.status).toBe("connected"));
    expect(backend.callsTo(TokenService.method.generateToken)).toHaveLength(1);

    // When the phone sleeps and the room drops terminally, then the page wakes
    act(() => rooms[0]!.drop());
    act(() => {
      document.dispatchEvent(new Event("visibilitychange"));
    });

    // Then it rejoins on its own: a second token mint and a second room connect
    await waitFor(() => expect(result.current.status).toBe("connected"));
    expect(backend.callsTo(TokenService.method.generateToken)).toHaveLength(2);
    expect(rooms).toHaveLength(2);
    expect(rooms[1]!.connectCalls).toBe(1);
    expect(result.current.error).toBeNull();
  });

  test("rejoins when the browser reports the network is back", async () => {
    // Given a joined common room
    const backend = aTokenBackend();
    const rooms: FakeRoom[] = [];
    const { result } = renderHook(
      () => useCommonRoom("ws://livekit.test:7880", "tddy-lobby", "web-alice", () => {
        const room = new FakeRoom();
        rooms.push(room);
        return room as unknown as Room;
      }),
      { wrapper: inPort(aClientsPortDouble(backend)) },
    );
    await waitFor(() => expect(result.current.status).toBe("connected"));

    // When the room drops and connectivity returns
    act(() => rooms[0]!.drop());
    act(() => {
      window.dispatchEvent(new Event("online"));
    });

    // Then it rejoins without a reload
    await waitFor(() => expect(result.current.status).toBe("connected"));
    expect(backend.callsTo(TokenService.method.generateToken)).toHaveLength(2);
  });
});

describe("useObservedCommonRoomStatus", () => {
  test("clears the disconnect error once the room reconnects", () => {
    // Given a joined room that drops
    const room = new FakeRoom();
    room.state = ConnectionState.Connected;
    const { result } = renderHook(() => useObservedCommonRoomStatus(room as unknown as Room));
    act(() => room.drop());
    expect(result.current.status).toBe("error");
    expect(result.current.error).toContain("LiveKit disconnected");

    // When LiveKit reconnects it
    act(() => {
      room.state = ConnectionState.Connected;
      room.emit(RoomEvent.ConnectionStateChanged, ConnectionState.Connected);
      room.emit(RoomEvent.Reconnected);
    });

    // Then the failure is gone, not just the status
    expect(result.current.status).toBe("connected");
    expect(result.current.error).toBeNull();
  });
});
