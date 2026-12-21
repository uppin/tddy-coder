/**
 * Acceptance tests: a host desktop's sign-in is shaped by the methods the desktop advertises.
 *
 * Opening a desktop first asks its host which sign-in methods it advertises (`InspectHostDesktop`).
 * A desktop that wants none opens without a form; one that wants something is answered through a
 * `DESKTOP_CREDENTIALS` question in the serving daemon's prompt store (`#vault-prompt` 4/5), whose
 * form asks for exactly what the chosen method needs, with the strongest method preselected and a
 * Remember box. A desktop that refuses the sign-in is asked about again, with its reason; one that
 * advertises nothing tddy supports says so.
 *
 * What goes back is asserted by decoding the `DesktopCredentialAnswer` the store took: the claim is
 * what the operator sent, not that something was sent. The browser encrypts nothing — the serving
 * daemon encrypts a peer's answer under the key it pinned for that peer.
 *
 * Feature: docs/ft/web/screen-sharing-sessions.md (AC-SS-15, AC-SS-19)
 */

// The app's stylesheet, so the overlays stack as they do in the app: the sign-in dialog must be the
// layer the operator reaches, above the "Connecting…" overlay it is opened over.
import "tddy-ui-web/theme.css";
import { create, fromBinary } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import {
  HostPromptKind,
  HostRemoteDesktopSchema,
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
import { HostRowRemoteDesktop } from "../../src/HostRowRemoteDesktop";
import { hostDesktopPage, hostDesktopSignInPage } from "../support/pages/hostsScreenPage";

const HOST = "workstation-1";
/** The directory lists the host its row is about — a row exists only for a listed host. */
const HOST_LISTED = [{ instanceId: HOST, label: HOST }];
const VNC = 1;
const A_HOST_TARGET = "target-host-desktop-1";
const THE_DESKTOP = "Desktop (127.0.0.1:5900)";
const HOST_KEY_FINGERPRINT = "SHA256:ZLBiCcwTvIcQUyRnvSHhpsdgWLLLZtWbBAPtgWNBpAg";

const THE_FIRST_QUESTION = "prompt-desktop-credentials-1";
const THE_SECOND_QUESTION = "prompt-desktop-credentials-2";

const THE_ACCOUNT = "ada";
const THE_PASSWORD = "correct horse battery staple";
/** What the desktop said when it turned the sign-in down, as the daemon passes it on. */
const THE_DESKTOPS_REASON = "the password is not right for this desktop";

/** VNC security types tddy cannot sign in with: Tight (16) and UltraVNC MS-Logon (22). */
const TIGHT = 16;
const ULTRA_MS_LOGON = 22;

/** How long the overlay has to open the store's feed — an in-memory stream opens in milliseconds. */
const STORE_SUBSCRIPTION_TIMEOUT_MS = 1500;

function aReachableVnc() {
  return create(HostRemoteDesktopSchema, {
    outcome: ProbeOutcome.OK,
    protocol: VNC,
    canBridge: true,
    desktopReachable: true,
    port: 5900,
  });
}

// ── The host ──────────────────────────────────────────────────────────────────

/** What the host's desktop advertises, as its bridge read it. */
interface TheAdvertisement {
  offered: DesktopAuthMethod[];
  unsupportedVncTypes?: number[];
}

/** How the host's `StartHostStream` behaves. */
type TheStart =
  /** Opens at once: nothing to ask. */
  | "opens"
  /** Blocks on the question it raised, for as long as the test runs. */
  | "waits for the answer"
  /** The first start refuses once the answer arrived; every later one blocks on its question. */
  | "refuses the first sign in";

const A_STREAM = {
  livekitRoom: `host-desktop-${HOST}`,
  livekitUrl: "wss://livekit.example.test",
  bridgeIdentity: "bridge-workstation-1",
  trackName: "desktop",
  width: 1280,
  height: 800,
};

/** A host whose desktop advertises `advertisement`, and whose start does what `start` says. */
function aHostWhoseDesktop(
  advertisement: TheAdvertisement,
  start: TheStart,
  store: OperatorPromptStoreDouble,
): InMemoryRpcBackend {
  let theAnswerArrived: () => void = () => undefined;
  const answered = new Promise<void>((resolve) => {
    theAnswerArrived = resolve;
  });
  let starts = 0;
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
        theAnswerArrived();
        return result;
      },
    })
    .implement(ScreenSharingService, {
      listHostTargets: async () => ({ targets: [] }),
      addHostTarget: async () => ({ targetId: A_HOST_TARGET }),
      inspectHostDesktop: async () => ({
        offered: advertisement.offered,
        unsupportedVncTypes: advertisement.unsupportedVncTypes ?? [],
        remembered: false,
      }),
      startHostStream: async () => {
        starts += 1;
        if (start === "opens") return A_STREAM;
        if (start === "refuses the first sign in" && starts === 1) {
          await answered;
          throw new ConnectError(THE_DESKTOPS_REASON, Code.Unauthenticated);
        }
        return new Promise(() => undefined);
      },
      stopHostStream: async () => ({ ok: true }),
    });
}

/** The store's `DESKTOP_CREDENTIALS` question, as it shows the host raising it. */
function theCredentialsQuestion(promptId: string) {
  return {
    promptId,
    daemonInstanceId: HOST,
    kind: HostPromptKind.DESKTOP_CREDENTIALS,
    subject: THE_DESKTOP,
    standing: HostKeyStanding.MATCHES,
    hostKeyFingerprint: HOST_KEY_FINGERPRINT,
  };
}

// ── The operator ──────────────────────────────────────────────────────────────

/** Open the host's desktop from its row. */
function openTheDesktopOn(backend: InMemoryRpcBackend) {
  cy.mountWithClients(<HostRowRemoteDesktop instanceId={HOST} readings={[aReachableVnc()]} />, backend, { daemons: HOST_LISTED });
  hostDesktopPage.connect(HOST).click();
}

/** Open the host's desktop and arrive at the moment the store shows its credentials question. */
function openAndBeAskedFor(
  advertisement: TheAdvertisement,
  start: TheStart = "waits for the answer",
): { backend: InMemoryRpcBackend; store: OperatorPromptStoreDouble } {
  const store = anOperatorPromptStore();
  const backend = aHostWhoseDesktop(advertisement, start, store);
  openTheDesktopOn(backend);
  // …with the overlay reading the store's feed, or the daemon is asking nobody
  cy.wrap(null, { timeout: STORE_SUBSCRIPTION_TIMEOUT_MS }).should(() =>
    expect(store.subscriptionCount()).to.be.at.least(1),
  );
  cy.then(() => {
    store.raise(theCredentialsQuestion(THE_FIRST_QUESTION));
  });
  hostDesktopSignInPage.root(HOST).should("be.visible");
  return { backend, store };
}

/**
 * The credential the store took out of the single answer the browser sent it.
 *
 * Decoded, so the claim is what the operator sent, not that something was sent.
 */
function theCredentialTheStoreTook(
  store: OperatorPromptStoreDouble,
): Cypress.Chainable<DesktopCredentialAnswer> {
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

/** The parts of an answer a spec states, as plain values. */
function whatItSays(answer: DesktopCredentialAnswer) {
  return {
    method: answer.method,
    username: answer.username,
    domain: answer.domain,
    password: answer.password,
    remember: answer.remember,
  };
}

// ── Tests ─────────────────────────────────────────────────────────────────────

describe("Host desktop sign-in", () => {
  beforeEach(() => {
    cy.viewport(1200, 800);
    cy.clearLocalStorage();
  });

  it("opens a desktop that needs no sign in without asking", () => {
    // Given a desktop that advertises no authentication
    const store = anOperatorPromptStore();
    const backend = aHostWhoseDesktop({ offered: [DesktopAuthMethod.NONE] }, "opens", store);

    // When the operator opens it
    openTheDesktopOn(backend);

    // Then it opens
    hostDesktopPage.stream().should("exist");
    // …having asked the host what it advertises, for the target being opened
    cy.wrap(backend).should((b: InMemoryRpcBackend) => {
      const inspections = b.callsTo(ScreenSharingService.method.inspectHostDesktop);
      expect(inspections, "the desktop is inspected before it is opened").to.have.length(1);
      expect(inspections[0].targetId).to.equal(A_HOST_TARGET);
    });
    // …and without a form, or an answer sent to anyone
    hostDesktopSignInPage.root(HOST).should("not.exist");
    cy.wrap(null).should(() =>
      expect(store.answers(), "no answer is sent for a desktop that wants none").to.have.length(0),
    );
  });

  it("asks only for a password for vnc authentication", () => {
    // When the store shows the credentials question of a VNC Authentication desktop
    openAndBeAskedFor({ offered: [DesktopAuthMethod.VNC_PASSWORD] });

    // Then the form asks for a password and nothing else
    hostDesktopSignInPage.password().should("be.visible");
    hostDesktopSignInPage.username().should("not.exist");
    hostDesktopSignInPage.domain().should("not.exist");
  });

  it("asks for a username and password for apple remote desktop", () => {
    // When the store shows the credentials question of an Apple Remote Desktop
    openAndBeAskedFor({ offered: [DesktopAuthMethod.APPLE_REMOTE_DESKTOP] });

    // Then the form asks for a username and a password, and no domain
    hostDesktopSignInPage.username().should("be.visible");
    hostDesktopSignInPage.password().should("be.visible");
    hostDesktopSignInPage.domain().should("not.exist");
  });

  it("asks for a username domain and password for nla", () => {
    // When the store shows the credentials question of an RDP desktop that requires NLA
    openAndBeAskedFor({ offered: [DesktopAuthMethod.RDP_NLA] });

    // Then the form asks for a username, a domain and a password
    hostDesktopSignInPage.username().should("be.visible");
    hostDesktopSignInPage.domain().should("be.visible");
    hostDesktopSignInPage.password().should("be.visible");
  });

  it("preselects the strongest method and lets the operator switch", () => {
    // Given a desktop advertising both VNC Authentication and Apple Remote Desktop
    const { store } = openAndBeAskedFor({
      offered: [DesktopAuthMethod.VNC_PASSWORD, DesktopAuthMethod.APPLE_REMOTE_DESKTOP],
    });

    // Then Apple Remote Desktop — the stronger of the two — is the one being asked for
    hostDesktopSignInPage
      .method()
      .should("have.value", String(DesktopAuthMethod.APPLE_REMOTE_DESKTOP));
    hostDesktopSignInPage.username().should("be.visible");

    // When the operator switches to VNC Authentication and signs in with a password
    hostDesktopSignInPage.chooseMethod(DesktopAuthMethod.VNC_PASSWORD);
    hostDesktopSignInPage.username().should("not.exist");
    hostDesktopSignInPage.password().type(THE_PASSWORD);
    hostDesktopSignInPage.submit().click();

    // Then the store took a VNC Authentication credential with that password
    theCredentialTheStoreTook(store)
      .then(whatItSays)
      .should("deep.equal", {
        method: DesktopAuthMethod.VNC_PASSWORD,
        username: "",
        domain: "",
        password: THE_PASSWORD,
        remember: false,
      });
  });

  it("sends remember with the credential when it is checked", () => {
    // Given the store showing an Apple Remote Desktop's credentials question
    const { store } = openAndBeAskedFor({
      offered: [DesktopAuthMethod.APPLE_REMOTE_DESKTOP],
    });

    // When the operator signs in with Remember ticked
    hostDesktopSignInPage.username().type(THE_ACCOUNT);
    hostDesktopSignInPage.password().type(THE_PASSWORD);
    hostDesktopSignInPage.remember().check();
    hostDesktopSignInPage.submit().click();

    // Then the store took the credential, asking to be remembered
    theCredentialTheStoreTook(store)
      .then(whatItSays)
      .should("deep.equal", {
        method: DesktopAuthMethod.APPLE_REMOTE_DESKTOP,
        username: THE_ACCOUNT,
        domain: "",
        password: THE_PASSWORD,
        remember: true,
      });
  });

  it("asks again with the desktops reason after a refused sign in", () => {
    // Given a desktop that refuses the first sign-in
    const { backend, store } = openAndBeAskedFor(
      { offered: [DesktopAuthMethod.VNC_PASSWORD] },
      "refuses the first sign in",
    );
    hostDesktopSignInPage.password().type("not the password");
    hostDesktopSignInPage.submit().click();

    // When the viewer starts the desktop again and the store shows the question again
    cy.wrap(backend).should((b: InMemoryRpcBackend) =>
      expect(
        b.callsTo(ScreenSharingService.method.startHostStream),
        "a refused sign-in is followed by another start, so the host can ask again",
      ).to.have.length(2),
    );
    cy.then(() => {
      store.raise(theCredentialsQuestion(THE_SECOND_QUESTION));
    });

    // Then the form is in front of the operator again, saying why the desktop refused
    hostDesktopSignInPage.root(HOST).should("be.visible");
    hostDesktopSignInPage.error().should("contain.text", THE_DESKTOPS_REASON);
  });

  it("says the desktop offers no sign in tddy supports", () => {
    // Given a desktop that advertises only sign-in methods tddy cannot complete
    const store = anOperatorPromptStore();
    const backend = aHostWhoseDesktop(
      { offered: [], unsupportedVncTypes: [TIGHT, ULTRA_MS_LOGON] },
      "waits for the answer",
      store,
    );

    // When the operator opens it
    openTheDesktopOn(backend);

    // Then the viewer says so, naming what the desktop did advertise
    hostDesktopPage
      .status(HOST)
      .invoke("text")
      .should("match", /sign.in/i)
      .and("contain", String(TIGHT))
      .and("contain", String(ULTRA_MS_LOGON));
    // …and offers no form, and starts nothing
    hostDesktopSignInPage.root(HOST).should("not.exist");
    cy.wrap(backend).should((b: InMemoryRpcBackend) =>
      expect(b.callsTo(ScreenSharingService.method.startHostStream)).to.have.length(0),
    );
  });
});
