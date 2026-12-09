/**
 * Acceptance: a project whose main is set up offers **Replace main** in its settings pane
 * (`#orchestrators` 11/11 — it moved off the pinned entry there), which opens the setup form in
 * replace mode saying the current main is stopped; starting from it sends
 * `EnsureProjectHomeSession` with a start spec and selects the new main. A recorded main the
 * daemon no longer has (`NOT_FOUND`) opens the setup form.
 *
 * Feature doc: docs/ft/web/session-drawer.md § Pinned main entry.
 * PRD: docs/ft/web/session-drawer.md
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { Code, ConnectError } from "@connectrpc/connect";
import type { ProjectEntry } from "tddy-client-web/gen/project_pb";
import {
  EnsureProjectHomeSessionResponseSchema,
  SessionEntrySchema,
  SessionService,
  type EnsureProjectHomeSessionEvent,
  type EnsureProjectHomeSessionResponse,
} from "tddy-client-web/gen/session_pb";
import { SessionsDrawerScreen } from "../../src/SessionsDrawerScreen";
import { DEFAULT_TEST_DAEMON, withSelectedDaemon } from "../support/rpc/withSelectedDaemon";
import { aSessionServiceBackend } from "../support/rpc/daemonSessionHostBackend";
import { mountWithRecordingLiveKitRpc } from "../support/rpc/recordingLiveKitRpc";
import { projectHomeSetupPage as setup } from "../support/pages/projectHomeSetupPage";
import { projectSettingsPage as settings } from "../support/pages/projectSettingsPage";

const ALPHA = "proj-alpha";
const MAIN_SESSION_ID = "home-alpha-0000-0000-0000-000000000000";
const NEW_MAIN_SESSION_ID = "home-alpha-1111-1111-1111-111111111111";

/** A project whose main is set up and listed, on the selected host. */
const ALPHA_WITH_MAIN: Partial<ProjectEntry> = {
  projectId: ALPHA,
  name: "alpha",
  mainBranchRef: "origin/main",
  homeSessionId: MAIN_SESSION_ID,
  daemonInstanceId: DEFAULT_TEST_DAEMON.instanceId,
};

/** The same project registered on another host, which has no main set up for it. */
const ALPHA_ON_ANOTHER_HOST_WITHOUT_MAIN: Partial<ProjectEntry> = {
  ...ALPHA_WITH_MAIN,
  homeSessionId: "",
  daemonInstanceId: "another-host",
};

/**
 * The Sessions screen over a daemon listing `projects`, answering a start-spec ensure with
 * `replacesMain` and streaming the plain ensure with `streamedEnsure` when one is given.
 */
function theSessionsScreen(
  streamedEnsure?: (projectId: string) => AsyncIterable<EnsureProjectHomeSessionEvent>,
  projects: Partial<ProjectEntry>[] = [ALPHA_WITH_MAIN],
) {
  const backend = aSessionServiceBackend({
    sessions: [
      {
        sessionId: MAIN_SESSION_ID,
        projectId: ALPHA,
        sessionRole: "project-home",
        managedCodebase: true,
        model: "opus",
      },
    ],
    projectsOverride: projects,
    streamEnsureProjectHomeSession: streamedEnsure,
  }).onUnary(SessionService.method.ensureProjectHomeSession, replacesMain);
  mountWithRecordingLiveKitRpc(withSelectedDaemon(<SessionsDrawerScreen />), backend);
  return backend;
}

/** A daemon that answers every ensure with a newly started (replacing) main. */
const replacesMain = (): EnsureProjectHomeSessionResponse =>
  create(EnsureProjectHomeSessionResponseSchema, {
    session: create(SessionEntrySchema, {
      sessionId: NEW_MAIN_SESSION_ID,
      projectId: ALPHA,
      sessionRole: "project-home",
    }),
    outcome: "replaced",
  });

/** A streamed ensure the daemon refuses: the recorded main is no longer there. */
const hasNoMain = async function* (): AsyncGenerator<EnsureProjectHomeSessionEvent> {
  throw new ConnectError(`project ${ALPHA} has no main session: set one up`, Code.NotFound);
};

beforeEach(() => {
  cy.viewport(1280, 800);
  cy.clearLocalStorage();
  cy.clearAllSessionStorage();
  window.localStorage.setItem("tddy_session_token", "fake-token");
  window.location.hash = "#/sessions";
});

it("Replace main opens the setup form saying the current main will be stopped", () => {
  // Given
  theSessionsScreen();

  // When the operator goes through the settings pane (Replace main is no longer on the entry)
  settings.openSettingsFor(ALPHA);
  settings.clickReplaceMain(ALPHA);

  // Then
  settings.assertAtSettingsFor(ALPHA);
  setup.pane(ALPHA).should("contain", "Replace main for alpha");
  setup.replacingNotice(ALPHA).should("exist");
  setup.form(ALPHA).should("exist");
});

it("starting from the replace form ensures main with a start spec and selects the new main", () => {
  // Given
  const backend = theSessionsScreen();
  settings.openSettingsFor(ALPHA);
  settings.clickReplaceMain(ALPHA);

  // When
  setup.startMain();

  // Then
  setup.assertEnsuredOnce(backend, { projectId: ALPHA, start: { sessionType: "claude-cli" } });
  setup.assertSessionSelected(NEW_MAIN_SESSION_ID);
});

it("a main the daemon no longer has opens the setup form", () => {
  // Given the plain ensure is streamed now (`#live-truth` 5/5), and this daemon refuses it
  const backend = theSessionsScreen(hasNoMain);

  // When
  setup.clickMain(ALPHA);

  // Then the daemon was asked for main, and its answer sent the operator to set main up
  setup.assertStreamedEnsureOnce(backend, { projectId: ALPHA, withStart: false });
  setup.assertAtSetupFor(ALPHA);
  setup.pane(ALPHA).should("contain", "Set up main for alpha");
});

it("the pinned entry stands for the selected host's main, not the first-listed host's", () => {
  // When the project is listed first on a host with no main for it, then on the selected host
  theSessionsScreen(undefined, [ALPHA_ON_ANOTHER_HOST_WITHOUT_MAIN, ALPHA_WITH_MAIN]);

  // Then the pinned entry stands for the selected host's main, and offers no Replace main of
  // its own — that lives in the settings pane (`#orchestrators` 11/11)
  setup.mainEntry(ALPHA).should("exist");
  setup.replaceAction(ALPHA).should("not.exist");
});
