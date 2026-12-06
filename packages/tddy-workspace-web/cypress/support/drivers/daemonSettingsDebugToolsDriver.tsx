/**
 * Fluent driver for the **Debug tools** section of the daemon settings screen (`#app-debug` n1).
 *
 * The section's test ids are part of n1's contract: the screen renders them.
 */

import React from "react";
import { createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { DaemonConfigService } from "tddy-client-web/gen/daemon_config_pb";
import { DaemonSettingsScreen } from "../../../src/settings/DaemonSettingsScreen";
import { aDaemonConfiguration, SESSION_TOKEN } from "./daemonSettingsDriver";

export const DEBUG_TOOLS_TEST_IDS = {
  section: "daemon-settings-debug-tools",
  enabled: "daemon-settings-debug-tools-enabled",
  urlList: "daemon-settings-debug-tools-url-list",
  url: "daemon-settings-debug-tools-url",
  newUrl: "daemon-settings-debug-tools-new-url",
  addUrl: "daemon-settings-debug-tools-add-url",
  eligibleProjects: "daemon-settings-debug-tools-eligible-projects",
  save: "daemon-settings-save",
} as const;

export const CANONICAL_REMOTES = ["github.com/uppin/tddy-coder", "github.com/wix-private/tddy-coder"];

function byTestId(id: string) {
  return cy.get(`[data-testid="${id}"]`);
}

/** The daemon's settings, with the tools stored `enabled` and the daemon `eligible` or not. */
export function aDaemonWithDebugTools(fields: { enabled: boolean; eligible: boolean }) {
  const configuration = aDaemonConfiguration();
  return anInMemoryRpcBackend()
    .onUnary(DaemonConfigService.method.getConfig, () => ({
      ...configuration,
      settings: {
        ...configuration.settings,
        appDebugTools: { enabled: fields.enabled, projectUrls: CANONICAL_REMOTES },
      },
      appDebugTools: {
        eligible: fields.eligible,
        effective: fields.enabled && fields.eligible,
        eligibleProjects: fields.eligible
          ? [{ projectId: "tddy-coder", name: "tddy-coder", gitUrl: "git@github.com:uppin/tddy-coder.git" }]
          : [],
      },
    }))
    .onUnary(DaemonConfigService.method.updateConfig, () => ({ restartRequired: [] }));
}

type Backend = ReturnType<typeof aDaemonWithDebugTools>;

export function theDebugToolsSection(backend: Backend) {
  const driver = {
    mount() {
      cy.mount(
        <DaemonSettingsScreen
          client={createClient(DaemonConfigService, backend.transport())}
          sessionToken={SESSION_TOKEN}
        />,
      );
      return driver;
    },
    switchOn() {
      byTestId(DEBUG_TOOLS_TEST_IDS.enabled).check();
      return driver;
    },
    switchOff() {
      byTestId(DEBUG_TOOLS_TEST_IDS.enabled).uncheck();
      return driver;
    },
    addUrl(url: string) {
      byTestId(DEBUG_TOOLS_TEST_IDS.newUrl).type(url);
      byTestId(DEBUG_TOOLS_TEST_IDS.addUrl).click();
      return driver;
    },
    save() {
      byTestId(DEBUG_TOOLS_TEST_IDS.save).click();
      return driver;
    },
    expectRendered() {
      byTestId(DEBUG_TOOLS_TEST_IDS.section).should("be.visible");
      return driver;
    },
    expectNotRendered() {
      byTestId(DEBUG_TOOLS_TEST_IDS.section).should("not.exist");
      return driver;
    },
    expectNamesEligibleProject(name: string) {
      byTestId(DEBUG_TOOLS_TEST_IDS.eligibleProjects).should("contain.text", name);
      return driver;
    },
    expectUrlList(urls: string[]) {
      byTestId(DEBUG_TOOLS_TEST_IDS.urlList)
        .find(`[data-testid="${DEBUG_TOOLS_TEST_IDS.url}"]`)
        .should(($items) => {
          expect($items.toArray().map((item) => item.textContent?.trim())).to.deep.equal(urls);
        });
      return driver;
    },
    expectUrlListHidden() {
      byTestId(DEBUG_TOOLS_TEST_IDS.urlList).should("not.exist");
      return driver;
    },
    expectLastUpdate(expected: { enabled: boolean; projectUrls: string[] }) {
      cy.wrap(null).should(() => {
        const calls = backend.callsTo(DaemonConfigService.method.updateConfig);
        expect(calls).to.have.length.greaterThan(0);
        const section = calls[calls.length - 1].settings?.appDebugTools;
        expect({ enabled: section?.enabled, projectUrls: section?.projectUrls }).to.deep.equal(expected);
      });
      return driver;
    },
  };
  return driver;
}
