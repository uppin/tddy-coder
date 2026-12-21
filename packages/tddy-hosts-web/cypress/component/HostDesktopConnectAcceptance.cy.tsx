/**
 * Acceptance tests: opening a host's desktop from its row.
 *
 * The gating tests are the substance. This action cannot work without the `media` capability — a
 * frame pipe carries no video — so following `InspectorTabs` the control is **absent**, not
 * disabled. Asserting "not.exist" rather than "be.disabled" is the difference between a UI that is
 * honest about what a transport can do and one that offers something it cannot deliver.
 *
 * PRD: docs/ft/web/1-WIP/PRD-2026-09-06-desktop-connect.md
 */

import { create, fromBinary } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import {
  HostPromptKind,
  HostRemoteDesktopSchema,
  HostService,
  ProbeOutcome,
} from "tddy-client-web/gen/host_pb";
import { HostKeyStanding } from "tddy-client-web/gen/operator_prompts_pb";
import {
  DesktopAuthMethod,
  DesktopCredentialAnswerSchema,
  ScreenSharingService,
  type DesktopCredentialAnswer,
} from "tddy-client-web/gen/screen_sharing_pb";
import { anOperatorPromptStore, type OperatorPromptStoreDouble } from "tddy-client-web/testkit";
import { useAuth } from "tddy-client-web";
import { HostRowRemoteDesktop } from "../../src/HostRowRemoteDesktop";
import { HostRowTooling } from "../../src/HostRowTooling";
import { aHostConnection, aRegistryServing } from "../support/rpc/hostConnections";
import type { HostsMountOverrides } from "../support/mountWithHosts";
import { useOperatorPrompts } from "../../src/operatorPrompts";
import { anAuthDouble } from "tddy-client-web/testkit";
import { hostDesktopPage, hostDesktopSignInPage } from "../support/pages/hostsScreenPage";

const HOST = "workstation-1";
/** The directory lists the host its row is about — a row exists only for a listed host. */
const HOST_LISTED = [{ instanceId: HOST, label: HOST }];
const VNC = 1;

function aReachableVnc() {
  return create(HostRemoteDesktopSchema, {
    outcome: ProbeOutcome.OK,
    protocol: VNC,
    canBridge: true,
    desktopReachable: true,
    port: 5900,
  });
}

/** Mounts the row section with a daemon list that carries media (the LiveKit path). */
function mountWithMedia(
  readings = [aReachableVnc()],
  backend: InMemoryRpcBackend = anInMemoryRpcBackend(),
  overrides: HostsMountOverrides = {},
) {
  cy.mountWithClients(<HostRowRemoteDesktop instanceId={HOST} readings={readings} />, backend, { daemons: HOST_LISTED, ...overrides });
}

/**
 * Mounts the row over a wire the test **states**, rather than one a fixture implies.
 *
 * `withSelectedDaemon` hands the tree a `Room`, and a room makes the LiveKit provider claim every
 * host with all three capabilities — so it cannot express the `{"rpc"}`-only half of a gating
 * scenario at all. `room={null}` plus a registry built from `aHostConnection` makes this
 * connection the only answer, which is the difference between asserting the gate and constructing
 * it. See `cypress/support/rpc/hostConnections.ts`.
 */
function mountOnWire(carriesMedia: boolean) {
  const backend = anInMemoryRpcBackend();
  const host = carriesMedia
    ? aHostConnection(HOST).reachedOverLiveKit().servingOver(backend.transport()).build()
    : aHostConnection(HOST).servingOver(backend.transport()).build();
  cy.mountWithClients(<HostRowRemoteDesktop instanceId={HOST} readings={[aReachableVnc()]} />, backend, {
    registry: aRegistryServing(host),
    daemons: [{ instanceId: HOST, label: HOST }],
    selectedInstanceId: HOST,
  });
}

describe("Host desktop connect", () => {
  it("offers a connect action for a reachable host on a media carrying connection", () => {
    // Given a host whose desktop is reachable and which tddy can bridge
    mountWithMedia();

    // When the row is rendered
    // Then it offers a way in
    hostDesktopPage.connect(HOST).should("exist");
  });

  it("offers connect for a reachable desktop but not for an unreachable one", () => {
    // Given a reachable desktop
    mountWithMedia();

    // Then the action is offered
    hostDesktopPage.connect(HOST).should("exist");

    // When the same host reports no desktop serving
    mountWithMedia([
      create(HostRemoteDesktopSchema, {
        outcome: ProbeOutcome.OK,
        protocol: VNC,
        canBridge: true,
        desktopReachable: false,
        port: 5900,
      }),
    ]);

    // Then it is withdrawn — asserted against the positive case, so an action that never renders
    // at all cannot satisfy this test.
    hostDesktopPage.connect(HOST).should("not.exist");
  });

  it("offers connect when tddy can bridge but not when the bridge is missing", () => {
    // Given a host that can bridge a reachable desktop
    mountWithMedia();
    hostDesktopPage.connect(HOST).should("exist");

    // When the same desktop is reachable but this daemon has no bridge binary
    mountWithMedia([
      create(HostRemoteDesktopSchema, {
        outcome: ProbeOutcome.OK,
        protocol: VNC,
        canBridge: false,
        desktopReachable: true,
        port: 5900,
      }),
    ]);

    // Then connecting is not offered: a reachable desktop tddy cannot stream is still not connectable
    hostDesktopPage.connect(HOST).should("not.exist");
  });

  it("offers connect over a media carrying connection but not over one without media", () => {
    // Given the same reachable desktop reached over a wire that carries media
    mountOnWire(true);
    hostDesktopPage.connect(HOST).should("exist");

    // When the only wire reaching that host is a frame pipe, which carries rpc and nothing else
    mountOnWire(false);

    // Then the action is absent rather than disabled — a video track genuinely cannot arrive over a
    // frame pipe, and offering a control that cannot work is worse than not offering one.
    hostDesktopPage.connect(HOST).should("not.exist");
  });

  it("opens the overlay for the selected host", () => {
    // Given a connectable host
    mountWithMedia();

    // When the operator connects
    hostDesktopPage.connect(HOST).click();

    // Then that host's desktop opens in the existing overlay
    hostDesktopPage.overlay(HOST).should("exist");
  });
});


// ---------------------------------------------------------------------------
// AC-7 — the desktop password, prompted and never kept
// ---------------------------------------------------------------------------

/**
 * The password of a host desktop is never stored anywhere, so opening one has to **ask**.
 *
 * The question arrives through the serving daemon's prompt store (`#vault-prompt` 4/5), and the
 * answer leaves the browser in plaintext over the local link — the encoded `DesktopCredentialAnswer`
 * the store takes, which encrypts it for the peer under the key it pinned for that peer.
 *
 * The load-bearing assertion is the one about what went where. A test that only checked "a dialog
 * appeared and the operator typed" would pass just as well against a component that answered the
 * host directly — which is why the search covers the host's own answer call, and asserts the store
 * took exactly the credential the operator typed.
 */

const A_PROMPT = "prompt-desktop-1";
const THE_DESKTOP = "Desktop on workstation-1:5900";
const THE_DESKTOP_PASSWORD = "correct horse battery staple";
const HOST_KEY_FINGERPRINT = "SHA256:ZLBiCcwTvIcQUyRnvSHhpsdgWLLLZtWbBAPtgWNBpAg";
const A_HOST_TARGET = "target-1";

/** The other question this operator's feed carries — an add-key passphrase, and not this surface's. */
const AN_SSH_KEY_PROMPT = "prompt-ssh-key-1";
const A_KEY_ON_THAT_HOST = "/home/ada/.ssh/id_ed25519";

/** How long the overlay has to open the store's feed — an in-memory stream opens in milliseconds. */
const STORE_SUBSCRIPTION_TIMEOUT_MS = 1500;

/** The desktop's own question, as the serving daemon's store shows it. */
function theDesktopPasswordQuestion() {
  return {
    promptId: A_PROMPT,
    daemonInstanceId: HOST,
    kind: HostPromptKind.DESKTOP_CREDENTIALS,
    subject: THE_DESKTOP,
    standing: HostKeyStanding.MATCHES,
    hostKeyFingerprint: HOST_KEY_FINGERPRINT,
  };
}

/** A key passphrase question, for the same host — and not this surface's. */
function aKeyPassphraseQuestion() {
  return {
    promptId: AN_SSH_KEY_PROMPT,
    daemonInstanceId: HOST,
    kind: HostPromptKind.SSH_KEY_PASSPHRASE,
    subject: A_KEY_ON_THAT_HOST,
  };
}

/** What the desktop advertises: a VNC password, the case a prompted password is about. */
const A_DESKTOP_WITH_A_PASSWORD = {
  offered: [DesktopAuthMethod.VNC_PASSWORD],
  unsupportedVncTypes: [] as number[],
  remembered: false,
};

/** What a desktop that needs no sign in advertises. */
const A_DESKTOP_WITHOUT_A_PASSWORD = {
  offered: [DesktopAuthMethod.NONE],
  unsupportedVncTypes: [] as number[],
  remembered: false,
};

function screenSharingHandlers(advertising: typeof A_DESKTOP_WITH_A_PASSWORD) {
  return {
    listHostTargets: async () => ({ targets: [] }),
    addHostTarget: async () => ({ targetId: A_HOST_TARGET }),
    inspectHostDesktop: async () => advertising,
    stopHostStream: async () => ({ ok: true }),
  };
}

/**
 * The serving daemon: the screen-sharing calls the overlay makes, and the prompt store its
 * questions arrive through.
 */
function aDaemonAwaitingADesktopPassword(store: OperatorPromptStoreDouble): InMemoryRpcBackend {
  return anInMemoryRpcBackend()
    .implement(ScreenSharingService, {
      ...screenSharingHandlers(A_DESKTOP_WITH_A_PASSWORD),
      // Never settles: the host has raised its question and is waiting on the answer, which is the
      // whole point of prompting rather than storing.
      startHostStream: () => new Promise(() => undefined),
    })
    .implement(store.service, store.handlers);
}

/** Everything this browser sent the screen-sharing service, as one string to search in. */
function everythingSentToSharing(backend: InMemoryRpcBackend): string {
  const sent = [
    ...backend.callsTo(ScreenSharingService.method.startHostStream),
    ...backend.callsTo(ScreenSharingService.method.addHostTarget),
  ];
  return JSON.stringify(sent, (_key, value) =>
    value instanceof Uint8Array ? new TextDecoder().decode(value) : value,
  );
}

/**
 * What the store took out of the single answer the browser sent it.
 *
 * Yields the decoded `DesktopCredentialAnswer`, so a spec asserts the credential that was typed
 * rather than the size of a block it came in.
 */
function theAnswerTheStoreTook(store: OperatorPromptStoreDouble): Cypress.Chainable<DesktopCredentialAnswer> {
  return cy
    .wrap(null)
    .should(() =>
      expect(
        store.answers(),
        "exactly one answer must reach the serving daemon's store",
      ).to.have.length(1),
    )
    .then(() => fromBinary(DesktopCredentialAnswerSchema, store.answers()[0].answerBytes));
}

/** Open the desktop and arrive at the moment the store has been asked and is waiting. */
function connectAndBeAskedFor(store: OperatorPromptStoreDouble, backend: InMemoryRpcBackend) {
  mountWithMedia([aReachableVnc()], backend);
  hostDesktopPage.connect(HOST).click();
  // …with the overlay reading the store's feed, or the daemon is asking nobody
  cy.wrap(null, { timeout: STORE_SUBSCRIPTION_TIMEOUT_MS }).should(() =>
    expect(store.subscriptionCount(), "the overlay reads the serving daemon's prompt store").to.be.at.least(1),
  );
}

describe("Host desktop password", () => {
  beforeEach(() => {
    cy.clearLocalStorage();
  });

  it("prompts for a desktop password without persisting it", () => {
    // Given an open host desktop whose daemon is blocked on the password
    const store = anOperatorPromptStore();
    const backend = aDaemonAwaitingADesktopPassword(store);
    connectAndBeAskedFor(store, backend);

    // When the store shows that desktop's credentials question
    cy.then(() => {
      store.raise(theDesktopPasswordQuestion());
    });

    // Then the operator is asked, for the desktop the prompt named
    hostDesktopSignInPage
      .root(HOST)
      .should("contain.text", THE_DESKTOP);

    // When they answer
    hostDesktopSignInPage.password().type(THE_DESKTOP_PASSWORD);
    hostDesktopSignInPage.submit().click();

    // Then exactly one answer went to the store, for the prompt that asked. Asserted before
    // anything about absence: an answer that never left trivially answers nothing, and an
    // assertion that holds for the wrong reason reports the property as verified for ever.
    cy.wrap(null).should(() => {
      const answers = store.answers();
      expect(answers, "the answer must reach the serving daemon's store").to.have.length(1);
      expect(answers[0].daemonInstanceId).to.equal(HOST);
      expect(answers[0].promptId).to.equal(A_PROMPT);
    });

    // …and what that answer says, read back out of it, is the password the operator typed. A
    // dialog that sent a constant, or the empty string, fails only here.
    theAnswerTheStoreTook(store)
      .its("password")
      .should("equal", THE_DESKTOP_PASSWORD);

    // …and the host itself heard nothing: the browser answers the store, never a host directly.
    cy.wrap(backend).should((b: InMemoryRpcBackend) => {
      expect(
        b.callsTo(HostService.method.answerHostPrompt),
        "the browser answers no host directly",
      ).to.have.length(0);
      expect(
        everythingSentToSharing(b),
        "the desktop password must never leave the browser outside the store's answer",
      ).to.not.contain(THE_DESKTOP_PASSWORD);
    });

    // …and nothing kept it: not persisted is the whole reason this node prompts rather than
    // reusing the per-session vault.
    cy.window().should((win) => {
      const read = (storage: Storage) =>
        Object.keys(storage)
          .map((key) => `${key}=${storage.getItem(key) ?? ""}`)
          .join("\n");
      expect(
        `${read(win.localStorage)}\n${read(win.sessionStorage)}`,
        "a prompted password is used once and dropped",
      ).to.not.contain(THE_DESKTOP_PASSWORD);
    });

    // …and it is not left on screen either.
    hostDesktopSignInPage.password().should("have.value", "");
  });
});

// ---------------------------------------------------------------------------
// AC-2 — the desktop that has no password at all
// ---------------------------------------------------------------------------

/**
 * Plenty of desktops have no password, and the host asks anyway.
 *
 * The prompt is raised on **every** start because the host cannot know in advance whether the
 * desktop it is about to open wants a password. So an operator whose desktop has none is asked a
 * question whose only truthful answer is nothing at all. Since `#host-desktops 8/8` the overlay
 * inspects the desktop first, and one that advertises no authentication is answered without a form.
 */

const A_LIVEKIT_ROOM = "host-desktop-workstation-1";
const A_LIVEKIT_URL = "wss://livekit.example.test";
const THE_BRIDGE = "bridge-workstation-1";
const THE_TRACK = "desktop";

/**
 * A daemon whose start is released by the store's answer, and by nothing else.
 *
 * That ordering is the whole fixture: `StartHostStream` settles only once the store took an
 * answer, exactly as a live host's does — the prompt blocks the spawn. It is what makes a desktop
 * on screen evidence that the empty answer got through, rather than evidence that a stub resolved
 * on its own.
 */
function aDesktopReleasedByTheStoreAnswer(
  store: OperatorPromptStoreDouble,
  advertising: typeof A_DESKTOP_WITH_A_PASSWORD = A_DESKTOP_WITH_A_PASSWORD,
): InMemoryRpcBackend {
  let answerArrived: () => void = () => undefined;
  const answered = new Promise<void>((resolve) => {
    answerArrived = resolve;
  });
  const storeHandlers = store.handlers as unknown as {
    answerOperatorPrompt: (request: {
      sessionToken: string;
      daemonInstanceId: string;
      promptId: string;
      answer: Uint8Array;
    }) => Promise<{ accepted: boolean; rejectionReason: string }>;
  };
  return anInMemoryRpcBackend()
    .implement(store.service, {
      ...store.handlers,
      answerOperatorPrompt: async (request: {
        sessionToken: string;
        daemonInstanceId: string;
        promptId: string;
        answer: Uint8Array;
      }) => {
        const result = await storeHandlers.answerOperatorPrompt(request);
        answerArrived();
        return result;
      },
    })
    .implement(ScreenSharingService, {
      ...screenSharingHandlers(advertising),
      startHostStream: async () => {
        await answered;
        return {
          livekitRoom: A_LIVEKIT_ROOM,
          livekitUrl: A_LIVEKIT_URL,
          bridgeIdentity: THE_BRIDGE,
          trackName: THE_TRACK,
          width: 1920,
          height: 1080,
        };
      },
    });
}

describe("Host desktop without a password", () => {
  beforeEach(() => {
    cy.clearLocalStorage();
  });

  it("opens a desktop that has no password without asking the operator", () => {
    // Given a desktop that advertises no authentication, whose host asks its question anyway
    const store = anOperatorPromptStore();
    const backend = aDesktopReleasedByTheStoreAnswer(store, A_DESKTOP_WITHOUT_A_PASSWORD);
    connectAndBeAskedFor(store, backend);
    cy.then(() => {
      store.raise(theDesktopPasswordQuestion());
    });

    // Then the answer that reached the store was sent without a form: an operator is not asked for
    // what the desktop does not want. What the store reads out of it says no authentication.
    theAnswerTheStoreTook(store).its("method").should("equal", DesktopAuthMethod.NONE);
    cy.wrap(null).should(() => {
      expect(store.answers()[0].promptId).to.equal(A_PROMPT);
    });
    hostDesktopSignInPage.root(HOST).should("not.exist");

    // …and the desktop the question was blocking opened. The start settles on the answer and on
    // nothing else, so a stream on screen is that answer accepted end to end.
    hostDesktopPage.stream().should("exist");
  });
});

// ---------------------------------------------------------------------------
// The session every host-scoped call is gated on
// ---------------------------------------------------------------------------

/**
 * A daemon refuses any host-scoped call that arrives without the operator's session token.
 *
 * The browser's auth gate (`authGatedTransport`, in `tddy-web`) rewrites `sessionToken` on the way
 * out — but only on a request that **already carries the field**, since it tests
 * `"sessionToken" in message`. A call built without it is therefore not repaired in transit: it
 * arrives unauthenticated and is rejected. None of that shows up on the local HTTP path, where the
 * daemon serving the page answers anyway, which is how a desktop that cannot open a single *remote*
 * host passes a screenful of green row tests.
 *
 * So this is asserted on the wire, on the calls themselves, rather than on anything visible. The
 * package reads the session from the auth port; the gate itself is `tddy-web`'s.
 */
const CURRENT_ACCESS_TOKEN = "current-access";

describe("Host desktop calls the daemon authenticates", () => {
  it("carries the operators session on every call it makes to the host", () => {
    // Given a signed-in operator and a connectable host
    const store = anOperatorPromptStore();
    const backend = aDaemonAwaitingADesktopPassword(store);
    mountWithMedia([aReachableVnc()], backend, { auth: anAuthDouble({ sessionToken: CURRENT_ACCESS_TOKEN }) });

    // When they open that host's desktop
    hostDesktopPage.connect(HOST).click();

    // Then every call the overlay made on the way — reading this host's targets, adding the one for
    // the probed endpoint, and starting the stream on it — reached the host on that session, rather
    // than with the empty default a request omitting the field arrives with.
    cy.wrap(backend).should((b: InMemoryRpcBackend) => {
      const [listed] = b.callsTo(ScreenSharingService.method.listHostTargets);
      expect(listed, "the host's targets are read on the operator's session").to.not.be.undefined;
      expect(listed.sessionToken).to.equal(CURRENT_ACCESS_TOKEN);

      const [added] = b.callsTo(ScreenSharingService.method.addHostTarget);
      expect(added, "the probed endpoint is added on the operator's session").to.not.be.undefined;
      expect(added.sessionToken).to.equal(CURRENT_ACCESS_TOKEN);

      const [started] = b.callsTo(ScreenSharingService.method.startHostStream);
      expect(started, "the stream is started on the operator's session").to.not.be.undefined;
      expect(started.sessionToken).to.equal(CURRENT_ACCESS_TOKEN);
    });
  });
});

// ---------------------------------------------------------------------------
// AC-4 — closing the desktop releases the host's bridge
// ---------------------------------------------------------------------------

/**
 * A bridge is a process spawned on someone else's machine, so closing the overlay has to *say so*.
 *
 * The daemon side of AC-4 — that a `StopHostStream` releases the bridge — is proven in Rust. What
 * only a browser test can prove is that the browser ever asks: an overlay that unmounts silently
 * leaves one bridge process per desktop an operator ever looked at, and the daemon has nothing to
 * reconcile it against.
 */
describe("Closing a host desktop", () => {
  beforeEach(() => {
    cy.clearLocalStorage();
  });

  it("asks the host to release the bridge the overlay started", () => {
    // Given a desktop the operator opened, with the start issued against a target on that host
    const store = anOperatorPromptStore();
    const backend = aDaemonAwaitingADesktopPassword(store);
    mountWithMedia([aReachableVnc()], backend);
    hostDesktopPage.connect(HOST).click();
    cy.wrap(backend).should((b: InMemoryRpcBackend) =>
      expect(
        b.callsTo(ScreenSharingService.method.startHostStream),
        "there is nothing to release until a start has been issued",
      ).to.have.length(1),
    );

    // When they close it
    hostDesktopPage.close(HOST).click();

    // Then the browser asks that host to stop, naming the target the start actually used
    cy.wrap(backend).should((b: InMemoryRpcBackend) => {
      const stops = b.callsTo(ScreenSharingService.method.stopHostStream);
      expect(stops, "closing the overlay must release the bridge").to.have.length(1);
      expect(stops[0].daemonInstanceId).to.equal(HOST);
      expect(stops[0].targetId).to.equal(A_HOST_TARGET);
    });

    // …and the desktop is gone from the screen, so the two cannot drift apart.
    hostDesktopPage.overlay(HOST).should("not.exist");
  });
});

// ---------------------------------------------------------------------------
// One feed, two kinds of question
// ---------------------------------------------------------------------------

/**
 * The store's feed carries **every** prompt waiting on the operator, and this overlay answers only
 * the desktop's own credentials question.
 *
 * So two things have to hold, and each is pinned below: this surface must never treat a key
 * passphrase as its own question, and a key passphrase arriving must never take the desktop's
 * question away from the operator answering it.
 */

const A_QUESTION_ARRIVED = "a-question-arrived-probe";

/**
 * A bystander reading the operator's store feed, rendering whatever question arrives on it last.
 *
 * It exists to make **delivery observable**. Raising a prompt is an update handed to subscribers,
 * and the browser has not necessarily rendered anything by the time the next assertion runs — so
 * "the desktop dialog did not open" asserted straight after a raise can pass simply because nothing
 * has happened yet. That is exactly how a missing filter reads as a working one. The probe consumes
 * the same feed as the overlay, so a question rendered here has been through the same commit as the
 * one the overlay decided not to ask about.
 */
function AQuestionArrivedProbe() {
  const { sessionToken } = useAuth();
  const prompts = useOperatorPrompts(sessionToken ?? "");
  const latest = prompts.length > 0 ? prompts[prompts.length - 1] : null;
  return <span data-testid={A_QUESTION_ARRIVED}>{latest?.subject ?? ""}</span>;
}

/** What the bystander has last seen this operator asked for. */
const aQuestionArrived = () => cy.get(`[data-testid="${A_QUESTION_ARRIVED}"]`);

/** Open the host's desktop with a bystander watching the same feed. */
function connectWithABystanderOn(store: OperatorPromptStoreDouble, backend: InMemoryRpcBackend) {
  cy.mountWithClients(<>
        <HostRowRemoteDesktop instanceId={HOST} readings={[aReachableVnc()]} />
        <AQuestionArrivedProbe />
      </>, backend, { daemons: HOST_LISTED });
  hostDesktopPage.connect(HOST).click();
  cy.wrap(null, { timeout: STORE_SUBSCRIPTION_TIMEOUT_MS }).should(() =>
    expect(
      store.subscriptionCount(),
      "the overlay and the bystander both read the operator's feed",
    ).to.equal(2),
  );
}

describe("Host desktop password among the hosts other questions", () => {
  beforeEach(() => {
    cy.clearLocalStorage();
  });

  it("asks the desktops own question and not a key passphrase on the same feed", () => {
    // Given an open host desktop whose daemon is blocked on the password
    const store = anOperatorPromptStore();
    connectWithABystanderOn(store, aDaemonAwaitingADesktopPassword(store));

    // When the store shows that desktop's credentials question
    cy.then(() => {
      store.raise(theDesktopPasswordQuestion());
    });

    // Then the operator is asked. Stated first, so the absence below is this overlay declining a
    // question rather than an overlay that never asks anything at all.
    hostDesktopSignInPage.root(HOST).should("contain.text", THE_DESKTOP);

    // When the feed instead carries the other question it holds — a key passphrase
    const later = anOperatorPromptStore();
    connectWithABystanderOn(later, aDaemonAwaitingADesktopPassword(later));
    cy.then(() => {
      later.raise(aKeyPassphraseQuestion());
    });

    // …and it has reached this browser and been rendered
    aQuestionArrived().should("have.text", A_KEY_ON_THAT_HOST);

    // Then the operator is not asked it here. A desktop password typed into a key passphrase prompt
    // is sent as the answer to it: a secret handed to a question nobody on this surface asked.
    hostDesktopSignInPage.root(HOST).should("not.exist");
  });

  it("keeps the desktop question answerable when another prompt lands mid answer", () => {
    // Given an operator part-way through answering the desktop's password question
    const store = anOperatorPromptStore();
    const backend = aDaemonAwaitingADesktopPassword(store);
    connectWithABystanderOn(store, backend);
    cy.then(() => {
      store.raise(theDesktopPasswordQuestion());
    });
    hostDesktopSignInPage.root(HOST).should("contain.text", THE_DESKTOP);
    hostDesktopSignInPage.password().type(THE_DESKTOP_PASSWORD);

    // When an add-key passphrase question for the same host lands on the same feed
    cy.then(() => {
      store.raise(aKeyPassphraseQuestion());
    });

    // …and has reached this browser and been rendered
    aQuestionArrived().should("have.text", A_KEY_ON_THAT_HOST);

    // Then the desktop's question is still in front of them, with what they typed still in it — a
    // dialog that unmounted here loses the typing and leaves the host's start blocked until the
    // prompt expires, with nothing left on screen to answer it.
    hostDesktopSignInPage.root(HOST).should("contain.text", THE_DESKTOP);
    hostDesktopSignInPage.password().should("have.value", THE_DESKTOP_PASSWORD);

    // …and it is still answerable, against the credential the desktop is blocked on.
    hostDesktopSignInPage.submit().click();
    cy.wrap(null).should(() => {
      expect(store.answers(), "the desktop question must still be answerable").to.have.length(1);
      expect(store.answers()[0].promptId).to.equal(A_PROMPT);
    });
    theAnswerTheStoreTook(store)
      .its("password")
      .should("equal", THE_DESKTOP_PASSWORD);
  });
});

// ---------------------------------------------------------------------------
// Where the overlay is rendered
// ---------------------------------------------------------------------------

/**
 * The overlay is opened from inside the row, and must not be rendered there.
 *
 * `HostRowTooling` wraps the whole tooling section — including the remote-desktop block the connect
 * action lives in — in a `<span>`. A `<div>` is not permitted inside one: an HTML parser hoists it
 * out on any SSR or hydration path, so the tree the browser builds is not the tree React described,
 * and even client-side a block element dropped into the row's inline flex flow shifts the row for
 * as long as the desktop is open.
 *
 * This is the one test that mounts the section the way the screen mounts it. Mounted bare, as every
 * other test here mounts it, the overlay has no parent to be wrong about.
 */
describe("Host desktop overlay placement", () => {
  it("renders the overlay outside the rows inline flow", () => {
    // Given the row's tooling section, with a connectable desktop in it
    cy.mountWithClients(<HostRowTooling
          instanceId={HOST}
          git={undefined}
          githubCli={undefined}
          remoteDesktop={[aReachableVnc()]}
        />, anInMemoryRpcBackend(), { daemons: HOST_LISTED });

    // When the operator opens the desktop
    hostDesktopPage.connect(HOST).click();

    // Then it is on screen
    hostDesktopPage.overlay(HOST).should("exist");

    // …and no inline element contains it.
    hostDesktopPage.inlineAncestorsOfOverlay(HOST).should("have.length", 0);
  });
});
