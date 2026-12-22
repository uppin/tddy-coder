import { mount } from "cypress/react";
import { createElement, type ReactElement } from "react";
import { create } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend, registerUnaryBackedStream, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { SessionListEventSchema, SessionListSnapshotSchema, SessionService, StartSessionEventSchema } from "tddy-client-web/gen/session_pb";
import { GetWorkQueueRequestSchema, WorkQueueService, WorkQueueSnapshotSchema } from "tddy-client-web/gen/work_queue_pb";
import { revisionOf } from "tddy-workqueue-web";
import { MediaPortProvider, PresencePortProvider, RoomRpcPortProvider } from "tddy-client-web";
import {
  aMediaDouble,
  aPresenceDouble,
  aRoomRpcDouble,
  type MountWithClientsOverrides,
  withClients,
} from "tddy-client-web/testkit";
import { agentActivityRegistry } from "tddy-chat-web";
import { UploadProgressProvider } from "tddy-terminal-web";
import { HandedOffStartsProvider, StartPassphraseProvider } from "tddy-session-create-web";
import { sessionNotificationRegistry } from "../../src/lib/sessionNotificationRegistry";
import { SessionShellProvider } from "../../src/sessionShell";
import { SessionShellDouble } from "./sessionShellDouble";
// No stylesheet, as in tddy-web: the specs were written unstyled (a closed drawer is still "visible" to
// them). A spec that measures real layout imports `tddy-ui-web/theme.css` itself.

/** The Agent Activity and session-notification stores are app-lifetime module singletons; component
 *  tests share one JS context across cases, so clear their per-session state before each test to keep
 *  cases that reuse a `sessionId` isolated. */
beforeEach(() => {
  agentActivityRegistry.reset();
  sessionNotificationRegistry.reset();
});

/** Screens derive their selection from the URL, and component tests share one window — so a hash left
 *  behind by one spec would silently pre-select a session or inspector state in the next. Reset to the
 *  neutral root before each test; specs that need a deep link set their own hash afterwards. */
beforeEach(() => {
  window.location.hash = "/";
});

declare global {
  // eslint-disable-next-line @typescript-eslint/no-namespace
  namespace Cypress {
    interface Chainable {
      mount: typeof mount;
      mountWithClients(jsx: ReactElement, backend: InMemoryRpcBackend, overrides?: MountWithClientsOverrides): Chainable;
    }
  }
}

/** The host application's passphrase dialog is not this package's: a start under test asks for none. */
function NoPassphraseDialog(): null {
  return null;
}

/**
 * Stands the subtree where the app shell puts it: the terminal session always renders its upload
 * affordances, which need the `UploadProgressProvider` and read a daemon client through the clients
 * port even when a spec never drives an upload.
 */
function inShell(jsx: ReactElement, backend: InMemoryRpcBackend, overrides?: MountWithClientsOverrides): ReactElement {
  // The LiveKit ports, as doubles: no room, no media, nobody present until a spec says so.
  const livekit = createElement(
    PresencePortProvider,
    { port: aPresenceDouble() },
    createElement(
      RoomRpcPortProvider,
      { port: aRoomRpcDouble(backend) },
      createElement(MediaPortProvider, { port: aMediaDouble() }, jsx),
    ),
  );
  const shelled = createElement(
    SessionShellProvider,
    { shell: SessionShellDouble },
    createElement(
      HandedOffStartsProvider,
      null,
      createElement(StartPassphraseProvider, { prompt: NoPassphraseDialog }, livekit),
    ),
  );
  return withClients(createElement(UploadProgressProvider, null, shelled), backend, overrides);
}

/** `strict: false` as in tddy-web, so a dev double-mount does not discard imperative refs mid-test. */
Cypress.Commands.add("mount", (jsx, options = {}) =>
  mount(inShell(jsx as ReactElement, anInMemoryRpcBackend()), { strict: false, ...options }),
);
Cypress.Commands.add("mountWithClients", (jsx: ReactElement, backend: InMemoryRpcBackend, overrides?: MountWithClientsOverrides) =>
  mount(inShell(jsx, backend, overrides), { strict: false }),
);

/** The form always starts a session over `StreamStartSession`, whose last event is the unary answer.
 *  Specs that stub only the unary `startSession` keep working: the stream runs that handler and emits
 *  its answer as the single `result` event. A spec that implements the stream itself wins. */
registerUnaryBackedStream({
  unary: SessionService.method.startSession,
  stream: SessionService.method.streamStartSession,
  prefixEvents: (request) => [
    create(StartSessionEventSchema, {
      event: {
        case: "started",
        value: { taskId: "start-task-1", daemonInstanceId: request.daemonInstanceId ?? "" },
      },
    }),
  ],
  toEvent: (result) => create(StartSessionEventSchema, { event: { case: "result", value: result } }),
});

/** The sessions drawer follows its list over `WatchSessions`. Specs that stub only the unary
 *  `listSessions` keep working: the watch answers that stub's sessions as its first snapshot and
 *  then stays open, as the daemon's does until something changes. Like the daemon feed, it re-lists
 *  (`relistMs`) so a stub whose answer flips — in a handler, a `cy.then`, or on a timer — is pushed
 *  to the drawer without a reload. A spec that implements the watch wins. */
registerUnaryBackedStream({
  unary: SessionService.method.listSessions,
  stream: SessionService.method.watchSessions,
  toEvent: (answer) =>
    create(SessionListEventSchema, {
      event: {
        case: "snapshot",
        value: create(SessionListSnapshotSchema, { sessions: answer.sessions, unreachableHosts: [] }),
      },
    }),
  holdOpen: true,
  relistMs: 300,
});

/** The work-queue view watches its queue over `WatchWorkQueue`. Specs that stub only the unary
 *  `getWorkQueue` keep working: the watch answers that stub's queue as its first snapshot and then
 *  stays open, as the daemon's does until something changes. A spec that implements the watch wins. */
registerUnaryBackedStream({
  unary: WorkQueueService.method.getWorkQueue,
  stream: WorkQueueService.method.watchWorkQueue,
  toEvent: (answer) =>
    create(WorkQueueSnapshotSchema, {
      revision: BigInt(revisionOf(answer.workQueueJson)),
      workQueueJson: answer.workQueueJson,
      summary: answer.summary,
    }),
  holdOpen: true,
  toRequest: (watch) => create(GetWorkQueueRequestSchema, { sessionToken: watch.sessionToken, stack: watch.queue }),
});
