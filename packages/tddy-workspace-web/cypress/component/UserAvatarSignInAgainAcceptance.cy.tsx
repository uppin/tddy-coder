/**
 * Acceptance: when GitHub stops accepting the signed-in person's GitHub token, the profile icon
 * shows "!" and a closeable tooltip asks them to sign in again.
 *
 * The incident: `uppin`'s token answered 401 "Bad credentials" to every GitHub call and nothing in
 * the UI said so.
 *
 * Changeset: docs/dev/1-WIP/2026-11-30-expired-github-login-indicator.md (D6, D7)
 * PRD: docs/ft/web/expired-github-login-indicator.md
 */

import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import type { GitHubUser } from "tddy-client-web/gen/auth_pb";
import { anAuthDouble } from "tddy-client-web/testkit";
import { create } from "@bufbuild/protobuf";
import { GitHubUserSchema } from "tddy-client-web/gen/auth_pb";
import { UserAvatar } from "../../src/signin/UserAvatar";
import { userAvatarPage } from "../support/pages/userAvatarPage";

const BAD_CREDENTIALS =
  "GitHub API GET https://api.github.com/repos/o/r/pulls/1 returned HTTP 401: Bad credentials";

function theOperator(): GitHubUser {
  return create(GitHubUserSchema, {
    id: 7n,
    login: "uppin",
    avatarUrl: "data:image/gif;base64,R0lGODlhAQABAAAAACw=",
    name: "Operator",
  });
}

function mountTheAvatar(githubCredentialProblem: string) {
  const onLogout = cy.stub().as("logout");
  cy.mountWithClients(
    <div style={{ display: "flex", justifyContent: "flex-end", padding: 16 }}>
      <UserAvatar user={theOperator()} onLogout={onLogout} />
    </div>,
    anInMemoryRpcBackend(),
    { auth: anAuthDouble({ user: theOperator(), githubCredentialProblem }) },
  );
}

describe("The profile icon asks to sign in again when GitHub rejects the token", () => {
  it("shows no warning while GitHub accepts the token", () => {
    // Given a signed-in operator whose token GitHub accepts
    mountTheAvatar("");

    // Then the profile icon carries no "!" and no tooltip
    userAvatarPage.trigger().should("be.visible");
    userAvatarPage.attentionBadge().should("not.exist");
    userAvatarPage.signInAgainTooltip().should("not.exist");
  });

  it("shows '!' on the profile icon and a tooltip naming GitHub's answer", () => {
    // Given GitHub answered 401 to the operator's token
    mountTheAvatar(BAD_CREDENTIALS);

    // Then the icon carries "!" and the tooltip asks them to sign in again, naming the 401
    userAvatarPage.attentionBadge().should("be.visible").and("have.text", "!");
    userAvatarPage
      .trigger()
      .should("have.attr", "aria-label")
      .and("match", /sign in again/i);
    userAvatarPage
      .signInAgainTooltip()
      .should("be.visible")
      .and("have.attr", "role", "alert")
      .and("contain.text", "Sign in again")
      .and("contain.text", "HTTP 401: Bad credentials");
  });

  it("closing the tooltip hides it but keeps the '!'", () => {
    // Given the warning is showing
    mountTheAvatar(BAD_CREDENTIALS);

    // When the operator closes the tooltip
    userAvatarPage.dismissTooltip().click();

    // Then the tooltip is gone and the "!" stays until they sign in again
    userAvatarPage.signInAgainTooltip().should("not.exist");
    userAvatarPage.attentionBadge().should("be.visible");
  });

  it("after closing, the profile menu still explains the problem", () => {
    // Given the tooltip was closed
    mountTheAvatar(BAD_CREDENTIALS);
    userAvatarPage.dismissTooltip().click();

    // When the operator opens the profile menu
    userAvatarPage.openMenu();

    // Then the menu says why, and offers signing in again
    userAvatarPage.menuProblem().should("be.visible").and("contain.text", "HTTP 401: Bad credentials");
  });

  it("'Sign in again' signs the operator out so they can sign in afresh", () => {
    // Given the warning is showing
    mountTheAvatar(BAD_CREDENTIALS);

    // When the operator chooses to sign in again
    userAvatarPage.signInAgainAction().click();

    // Then they are signed out, which leads to the sign-in screen
    cy.get("@logout").should("have.been.calledOnce");
  });
});
