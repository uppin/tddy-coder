/**
 * Acceptance: the dashboard learns that GitHub stopped accepting the token by polling
 * `GetAuthStatus` — every 60 s while signed in, and when the tab regains focus.
 *
 * The incident: GitHub answered 401 "Bad credentials" to every call made with the operator's
 * token, and the dashboard kept showing a healthy session until the operator asked.
 *
 * Changeset: docs/dev/1-WIP/2026-11-30-expired-github-login-indicator.md (D6)
 * PRD: docs/ft/web/expired-github-login-indicator.md
 */

import React, { useEffect, useState } from "react";
import { anInMemoryRpcBackend, type InMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { AuthService, GitHubCredentialState } from "tddy-client-web/gen/auth_pb";
import { AuthProvider, useAuthContext } from "../../src/app/auth/authProvider";
import { mountWithRpc } from "../support/rpc/inMemory";
import { aGitHubUser } from "../support/rpc/responses";
import {
  CURRENT_ACCESS_TOKEN,
  VALID_REFRESH_TOKEN,
  ACCESS_TOKEN_KEY,
  REFRESH_TOKEN_KEY,
} from "../support/rpc/authRefreshBackend";

const BAD_CREDENTIALS =
  "GitHub API GET https://api.github.com/repos/o/r/pulls/1 returned HTTP 401: Bad credentials";

/**
 * Renders the auth state's view of the GitHub credential.
 *
 * "signed-in" is state of the probe's own, set in an effect. React runs every effect of a commit
 * before it renders again, so when the text shows, the provider has installed its 60 s poll and its
 * focus listener, which it does in an effect of the commit that signed in.
 */
function CredentialProbe() {
  const { isAuthenticated, githubCredentialProblem } = useAuthContext();
  const [signedIn, setSignedIn] = useState(false);
  useEffect(() => setSignedIn(isAuthenticated), [isAuthenticated]);
  return (
    <>
      <div data-testid="credential-probe-auth">
        {signedIn ? "signed-in" : "signed-out"}
      </div>
      <div data-testid="credential-probe-problem">{githubCredentialProblem}</div>
    </>
  );
}

const credentialProbe = {
  /** Waits until the operator is signed in, and so the polling has started. */
  expectSignedIn: () =>
    cy.get("[data-testid='credential-probe-auth']", { timeout: 5000 }).should("have.text", "signed-in"),
  problem: () => cy.get("[data-testid='credential-probe-problem']", { timeout: 5000 }),
};

/** A `GetAuthStatus` answer: healthy, or rejected with GitHub's answer. */
function statusAnswer(rejected: boolean) {
  return {
    authenticated: true,
    user: aGitHubUser(),
    githubCredentialState: rejected
      ? GitHubCredentialState.GITHUB_CREDENTIAL_STATE_REJECTED
      : GitHubCredentialState.GITHUB_CREDENTIAL_STATE_OK,
    githubCredentialProblem: rejected ? BAD_CREDENTIALS : "",
  };
}

/** Backend whose `GetAuthStatus` answers follow `script` — the last answer repeats. */
function aCredentialScriptBackend(script: boolean[]): InMemoryRpcBackend {
  let calls = 0;
  const next = () => script[Math.min(calls++, script.length - 1)];
  return anInMemoryRpcBackend().implement(AuthService, {
    getAuthStatus: async () => statusAnswer(next()),
  });
}

function givenStoredTokens(win: Window) {
  win.localStorage.setItem(ACCESS_TOKEN_KEY, CURRENT_ACCESS_TOKEN);
  win.localStorage.setItem(REFRESH_TOKEN_KEY, VALID_REFRESH_TOKEN);
}

function mountTheProbe(backend: InMemoryRpcBackend) {
  mountWithRpc(
    <AuthProvider>
      <CredentialProbe />
    </AuthProvider>,
    backend,
  );
}

describe("AuthProvider — GitHub credential polling", () => {
  beforeEach(() => {
    cy.clearLocalStorage();
  });

  it("reports the rejection GetAuthStatus already carries at sign-in", () => {
    // Given a signed-in operator whose token GitHub has rejected
    cy.window().then(givenStoredTokens);
    mountTheProbe(aCredentialScriptBackend([true]));

    // When the session is established
    // Then the rejection is reported, with GitHub's answer
    cy.get("[data-testid='credential-probe-auth']").should("have.text", "signed-in");
    credentialProbe.problem().should("have.text", BAD_CREDENTIALS);
  });

  it("picks up a rejection on its 60 s poll", () => {
    // Given a healthy session whose next status answer reports a rejection
    cy.window().then(givenStoredTokens);
    cy.clock();
    mountTheProbe(aCredentialScriptBackend([false, true]));

    // When the 60 s poll fires
    credentialProbe.expectSignedIn();
    credentialProbe.problem().should("have.text", "");
    cy.tick(60_000);

    // Then the rejection is reported, with GitHub's answer
    credentialProbe.problem().should("have.text", BAD_CREDENTIALS);
  });

  it("re-checks when the tab regains focus", () => {
    // Given a healthy session whose next status answer reports a rejection
    cy.window().then(givenStoredTokens);
    const backend = aCredentialScriptBackend([false, true]);
    mountTheProbe(backend);
    credentialProbe.expectSignedIn();
    credentialProbe.problem().should("have.text", "");

    // When the tab regains focus
    cy.window().then((win) => win.dispatchEvent(new Event("focus"))).as("focused");

    // Then the status was re-read and the rejection is reported
    credentialProbe.problem().should("have.text", BAD_CREDENTIALS);
    cy.get("@focused").should(() => {
      expect(backend.callsTo(AuthService.method.getAuthStatus)).to.have.length(2);
    });
  });
});
