/**
 * In-memory ConnectRPC backend for bun:test and Cypress component tests.
 *
 * Wraps `createRouterTransport` from @connectrpc/connect with a fluent builder
 * API and call recording, so tests can register service implementations and
 * assert on the requests that were received.
 *
 * Framework-agnostic: the core produces a plain `Transport` that works with
 * `createClient(Service, transport)` in any runtime.
 *
 * @example
 * ```ts
 * const backend = anInMemoryRpcBackend()
 *   .implement(TokenService, {
 *     generateToken: async (req) => ({ token: "fake-token", ttlSeconds: 3600n }),
 *   })
 *   .onUnary(AuthService.method.getAuthStatus, () => ({ isAuthenticated: true, user: null }))
 *   .failWith(ConnectionService.method.deleteSession, Code.PermissionDenied);
 *
 * const transport = backend.transport();
 * const client = createClient(TokenService, transport);
 *
 * // Assert on recorded requests:
 * const calls = backend.callsTo(TokenService.method.generateToken);
 * expect(calls[0].room).toBe("my-room");
 * ```
 */

import {
  createRouterTransport,
  ConnectError,
  Code,
  type Transport,
  type ServiceImpl,
  type MethodImpl,
  type Interceptor,
  type HandlerContext,
} from "@connectrpc/connect";
import type {
  DescService,
  DescMethod,
  DescMethodUnary,
  DescMethodServerStreaming,
  MessageShape,
} from "@bufbuild/protobuf";

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

/** A recorded unary call: the raw request message plus metadata. */
export interface RecordedUnaryCall<M extends DescMethodUnary> {
  readonly request: MessageShape<M["input"]>;
  readonly methodName: string;
  readonly serviceName: string;
}

/**
 * A test-only rule for a service that offers one operation both as a unary call and as a server
 * stream: a backend whose spec stubs the unary method but not the stream answers the stream by
 * running that stub and emitting `toEvent(answer)` as the only event. It exists so the specs written
 * against the unary stub keep serving the component that now reads the stream; it is a test fake,
 * never a runtime path from a failed stream to the unary call.
 */
export interface UnaryBackedStream<
  U extends DescMethodUnary = DescMethodUnary,
  S extends DescMethodServerStreaming = DescMethodServerStreaming,
> {
  readonly unary: U;
  readonly stream: S;
  readonly toEvent: (answer: MessageShape<U["output"]>) => MessageShape<S["output"]>;
  /**
   * Events the stream emits before its answer event, derived from the request — for a stream whose
   * real host names something first (a start naming its task). They are yielded only once the unary
   * stub has answered, so a stub that throws still fails the stream before any event. Default: none.
   */
  readonly prefixEvents?: (request: MessageShape<S["input"]>) => Array<MessageShape<S["output"]>>;
  /**
   * Keep the stream open after its one event until the client cancels it — how a **watch** behaves
   * (a snapshot, then nothing until something changes), as opposed to an operation whose stream
   * ends with its answer. Default `false`.
   */
  readonly holdOpen?: boolean;
  /**
   * Re-list while the stream is open, only on the production feed's triggers: after a unary RPC
   * through the same transport settles (its notification) and every `relistMs` (its fallback poll,
   * shortened). A fresh `toEvent` snapshot is yielded only when the re-asked answer changed.
   * Implies the stream stays open until the client cancels it. Re-asks are the fake re-reading its
   * stub, not client calls: they are never recorded, so `callsTo(unary)` keeps counting only the
   * first ask. Opt-in: streams registered without it answer once and behave exactly as before.
   */
  readonly relistMs?: number;
  /**
   * The unary request the stream's request stands for, when the two differ in shape (a watch naming
   * its queue as `queue` where the unary read names it `stack`). The unary handler receives — and
   * `callsTo(unary)` records — what this returns. Default: the stream's request as it is.
   */
  readonly toRequest?: (request: MessageShape<S["input"]>) => MessageShape<U["input"]>;
}

const unaryBackedStreams: UnaryBackedStream[] = [];

/**
 * Register a {@link UnaryBackedStream} for every backend built afterwards (process-wide). An
 * explicit implementation of the stream method on a backend always wins over the unary-backed one.
 */
export function registerUnaryBackedStream<
  U extends DescMethodUnary,
  S extends DescMethodServerStreaming,
>(stream: UnaryBackedStream<U, S>): void {
  unaryBackedStreams.push(stream as unknown as UnaryBackedStream);
}

// Internal accumulator for service/method registrations
type ServiceEntry = { service: DescService; impl: Partial<ServiceImpl<DescService>> };
type MethodEntry = { method: DescMethod; impl: MethodImpl<DescMethod> };

// ---------------------------------------------------------------------------
// Builder
// ---------------------------------------------------------------------------

/**
 * A fluent builder that accumulates ConnectRPC service implementations and
 * produces an in-memory `Transport`.
 *
 * Call `.transport()` once to materialise the transport — subsequent calls
 * return the **same** instance so it is safe to pass to multiple callers.
 */
export class InMemoryRpcBackend {
  private readonly services: ServiceEntry[] = [];
  private readonly methods: MethodEntry[] = [];
  /** requestKey → recorded request messages */
  private readonly recorded = new Map<string, unknown[]>();
  private cachedTransport: Transport | null = null;

  // ---------------------------------------------------------------------------
  // Fluent API
  // ---------------------------------------------------------------------------

  /**
   * Register a full service implementation.
   *
   * You don't have to implement every method — unregistered methods respond
   * with `Code.Unimplemented` (the router default).
   *
   * Returns `this` so calls can be chained.
   */
  implement<T extends DescService>(
    service: T,
    impl: Partial<ServiceImpl<T>>,
  ): this {
    this.services.push({ service, impl: impl as Partial<ServiceImpl<DescService>> });
    return this;
  }

  /**
   * Register a single unary method stub.
   *
   * Convenience shorthand: equivalent to calling `.implement(service, { method: fn })`.
   * The handler receives the request message and must return the response shape.
   *
   * Returns `this` so calls can be chained.
   */
  onUnary<M extends DescMethodUnary>(
    method: M,
    handler: (req: MessageShape<M["input"]>) => MessageShape<M["output"]> | Promise<MessageShape<M["output"]>>,
  ): this {
    this.methods.push({
      method,
      impl: handler as unknown as MethodImpl<DescMethod>,
    });
    return this;
  }

  /**
   * Register a method that always rejects with a `ConnectError`.
   *
   * Returns `this` so calls can be chained.
   */
  failWith(method: DescMethod, code: Code, message?: string): this {
    this.methods.push({
      method,
      impl: ((_req: unknown) => {
        throw new ConnectError(message ?? `[testkit] stubbed failure: ${method.name}`, code);
      }) as unknown as MethodImpl<DescMethod>,
    });
    return this;
  }

  // ---------------------------------------------------------------------------
  // Transport
  // ---------------------------------------------------------------------------

  /**
   * Build (or return the cached) in-memory `Transport`.
   *
   * Once called, the builder is frozen — further calls to `.implement()`,
   * `.onUnary()`, or `.failWith()` after this point will have no effect on
   * the returned transport.  Call `.transport()` after configuring all stubs.
   */
  transport(): Transport {
    if (this.cachedTransport) return this.cachedTransport;

    const recording = this.recorded;
    // Settle wake for relisting backed streams on this transport: a waiting stream is woken when a
    // unary RPC through this same transport settles — the production feed's notification trigger —
    // so a state flip made inside a handler is re-read at once rather than at the next tick.
    const unarySettledListeners = new Set<() => void>();
    const notifyUnarySettled = (): void => {
      for (const listener of [...unarySettledListeners]) listener();
    };
    const waitForRelistWake = (
      signal: HandlerContext["signal"],
      relistMs: number,
    ): Promise<void> =>
      new Promise((resolve) => {
        let done = false;
        let timer: unknown;
        const onSettle = (): void => finish();
        const onAbort = (): void => finish();
        const finish = (): void => {
          if (done) return;
          done = true;
          if (timer !== undefined) hostTimers.clearTimeout(timer);
          unarySettledListeners.delete(onSettle);
          signal.removeEventListener("abort", onAbort);
          resolve();
        };
        timer = hostTimers.setTimeout(() => finish(), relistMs);
        unarySettledListeners.add(onSettle);
        signal.addEventListener("abort", onAbort, { once: true });
        if (signal.aborted) finish();
      });

    const recordingInterceptor: Interceptor = (next) => async (req) => {
      // Record unary request messages.  Streaming messages are not captured in
      // v1 — the stream itself is passed through unchanged.
      if (req.stream) return next(req);
      const key = requestKey(req.service.typeName, req.method.name);
      const bucket = recording.get(key) ?? [];
      bucket.push(req.message);
      recording.set(key, bucket);
      try {
        return await next(req);
      } finally {
        notifyUnarySettled();
      }
    };

    const services = [...this.services];
    const methods = [...this.methods];

    const backedStreams = unaryBackedStreams.flatMap((backed) => {
      const unaryImpl = findImpl(services, methods, backed.unary);
      if (unaryImpl === undefined || findImpl(services, methods, backed.stream) !== undefined) {
        return [];
      }
      return [{ backed, unaryImpl }];
    });

    this.cachedTransport = createRouterTransport(
      (router) => {
        for (const { service, impl } of services) {
          router.service(service, impl);
        }
        for (const { method, impl } of methods) {
          router.rpc(method, impl);
        }
        for (const { backed, unaryImpl } of backedStreams) {
          router.rpc(backed.stream, async function* (req: unknown, ctx: unknown) {
            // The unary handler is called directly, so the call is recorded here as the unary
            // interceptor would have; a thrown ConnectError becomes the stream's error.
            const unaryRequest = backed.toRequest ? backed.toRequest(req as never) : req;
            const key = requestKey(backed.unary.parent.typeName, backed.unary.name);
            const bucket = recording.get(key) ?? [];
            bucket.push(unaryRequest);
            recording.set(key, bucket);
            const ask = unaryImpl as (r: unknown, c: unknown) => unknown;
            const answer = await ask(unaryRequest, ctx);
            for (const prefix of backed.prefixEvents?.(req as never) ?? []) {
              yield prefix;
            }
            yield backed.toEvent(answer as never);
            const relistMs = backed.relistMs;
            if (relistMs === undefined) {
              if (backed.holdOpen) await untilAborted((ctx as HandlerContext).signal);
              return;
            }
            // Relist only on the production feed's triggers — a unary settle through this
            // transport and the fallback tick — and push only what changed. Re-asks are not
            // client calls, so nothing is recorded past the first ask above.
            const signal = (ctx as HandlerContext).signal;
            let lastAnswer = stableStringify(answer);
            while (!signal.aborted) {
              await waitForRelistWake(signal, relistMs);
              if (signal.aborted) return;
              let nextAnswer: unknown;
              try {
                nextAnswer = await ask(unaryRequest, ctx);
              } catch {
                // A re-list that fails keeps the last snapshot and the stream; the next wake retries.
                continue;
              }
              const fingerprint = stableStringify(nextAnswer);
              if (fingerprint === lastAnswer) continue;
              lastAnswer = fingerprint;
              yield backed.toEvent(nextAnswer as never);
            }
          } as unknown as MethodImpl<DescMethod>);
        }
      },
      {
        transport: {
          interceptors: [recordingInterceptor],
        },
      },
    );

    return this.cachedTransport;
  }

  // ---------------------------------------------------------------------------
  // Assertions
  // ---------------------------------------------------------------------------

  /**
   * Return recorded unary request messages for the given method.
   *
   * Use this in assertions after exercising the component / hook under test:
   *
   * ```ts
   * const calls = backend.callsTo(TokenService.method.generateToken);
   * expect(calls).toHaveLength(1);
   * expect(calls[0].room).toBe("test-room");
   * ```
   */
  callsTo<M extends DescMethodUnary>(
    method: M,
  ): Array<MessageShape<M["input"]>> {
    const key = requestKey(method.parent.typeName, method.name);
    return (this.recorded.get(key) ?? []) as Array<MessageShape<M["input"]>>;
  }

  /**
   * Clear all recorded calls.  Useful when a test wants to reset between
   * interactions without constructing a new backend.
   */
  resetCalls(): this {
    this.recorded.clear();
    return this;
  }
}

// ---------------------------------------------------------------------------
// Factory
// ---------------------------------------------------------------------------

/**
 * Create a new in-memory ConnectRPC backend.
 *
 * @example
 * ```ts
 * const backend = anInMemoryRpcBackend()
 *   .implement(TokenService, { generateToken: async () => ({ token: "tok", ttlSeconds: 3600n }) });
 *
 * const transport = backend.transport();
 * ```
 */
export function anInMemoryRpcBackend(): InMemoryRpcBackend {
  return new InMemoryRpcBackend();
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

/** The handler registered for `method`, by `.onUnary` / `.failWith` or inside an `.implement`. */
function findImpl(
  services: ServiceEntry[],
  methods: MethodEntry[],
  method: DescMethod,
): unknown {
  const registered = methods.find((entry) => entry.method === method);
  if (registered !== undefined) return registered.impl;
  const service = services.find((entry) => entry.service === method.parent);
  return (service?.impl as Record<string, unknown> | undefined)?.[method.localName];
}

function requestKey(serviceTypeName: string, methodName: string): string {
  return `${serviceTypeName}/${methodName}`;
}

/**
 * Deterministic fingerprint of a unary answer for change detection: object keys are sorted, and
 * the shapes protobuf answers carry (bigint, bytes) get a stable spelling `JSON.stringify` lacks.
 */
function stableStringify(value: unknown): string {
  if (typeof value === "bigint") return `bigint:${value.toString()}`;
  if (value === null || typeof value !== "object") {
    return JSON.stringify(value) ?? "undefined";
  }
  if (value instanceof Date) return `date:${value.toISOString()}`;
  if (value instanceof Uint8Array) return `bytes:${Array.from(value).join(",")}`;
  if (Array.isArray(value)) return `[${value.map((item) => stableStringify(item)).join(",")}]`;
  const entries = Object.keys(value)
    .sort()
    .map((key) => `${JSON.stringify(key)}:${stableStringify((value as Record<string, unknown>)[key])}`);
  return `{${entries.join(",")}}`;
}

/** The host's timers, spelled structurally: this package's lib declares no DOM or Node globals. */
const hostTimers = globalThis as unknown as {
  setTimeout: (callback: () => void, ms: number) => unknown;
  clearTimeout: (handle: unknown) => void;
};

/** Resolves once `signal` aborts — immediately when it already has. */
function untilAborted(signal: HandlerContext["signal"]): Promise<void> {
  if (signal.aborted) return Promise.resolve();
  return new Promise((resolve) => signal.addEventListener("abort", () => resolve(), { once: true }));
}
