/**
 * Fluent driver for the **Debug tools** section of the daemon settings screen (`#app-debug` n1).
 *
 * The section's test ids are part of n1's contract: the screen renders them.
 */

import React from "react";
import { createClient } from "@connectrpc/connect";
import { create } from "@bufbuild/protobuf";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { ClientsProvider } from "tddy-client-web";
import { aClientsPortDouble } from "tddy-client-web/testkit";
import { AppDebugService, AuditEntrySchema, ListAuditEntriesResponseSchema } from "tddy-client-web/gen/app_debug_pb";
import { DaemonConfigService, GetConfigResponseSchema } from "tddy-client-web/gen/daemon_config_pb";
import { DaemonSettingsScreen } from "../../../src/settings/DaemonSettingsScreen";
import { aDaemonConfiguration, anUpdateAnswer, SESSION_TOKEN } from "./daemonSettingsDriver";

export const DEBUG_TOOLS_TEST_IDS = {
  section: "daemon-settings-debug-tools",
  enabled: "daemon-settings-debug-tools-enabled",
  urlList: "daemon-settings-debug-tools-url-list",
  url: "daemon-settings-debug-tools-url",
  newUrl: "daemon-settings-debug-tools-new-url",
  addUrl: "daemon-settings-debug-tools-add-url",
  eligibleProjects: "daemon-settings-debug-tools-eligible-projects",
  audit: "daemon-settings-debug-tools-audit",
  auditEntry: "daemon-settings-debug-tools-audit-entry",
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
    .onUnary(DaemonConfigService.method.getConfig, () => create(GetConfigResponseSchema, {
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
    .onUnary(DaemonConfigService.method.updateConfig, () => anUpdateAnswer())
    .onUnary(AppDebugService.method.listAuditEntries, () =>
      create(ListAuditEntriesResponseSchema, { entries: THE_AUDIT_ENTRIES }));
}

/** The trail the fixture daemon answers `ListAuditEntries` with: a grant the operator made, and an
 *  attach an agent's token was refused with its reason. */
export const THE_AUDIT_ENTRIES = [
  create(AuditEntrySchema, {
    auditId: "audit-grant",
    atUnixMs: 1000n,
    phase: "grant",
    sessionId: "session-1",
    projectId: "tddy-coder",
    principal: "user",
    login: "mantas",
  }),
  create(AuditEntrySchema, {
    auditId: "audit-refused",
    atUnixMs: 2000n,
    phase: "refused",
    sessionId: "session-2",
    projectId: "tddy-coder",
    principal: "agent",
    login: "claude-cli",
    tool: "AttachWindow",
    windowId: "window-7",
    reason: "the tools are off",
  }),
];

type Backend = ReturnType<typeof aDaemonWithDebugTools>;

export function theDebugToolsSection(backend: Backend) {
  const driver = {
    mount() {
      cy.mount(
        <ClientsProvider port={aClientsPortDouble(backend)}>
          <DaemonSettingsScreen
            client={createClient(DaemonConfigService, backend.transport())}
            sessionToken={SESSION_TOKEN}
          />
        </ClientsProvider>,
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
    expectAuditRows(expected: string[]) {
      byTestId(DEBUG_TOOLS_TEST_IDS.audit)
        .find(`[data-testid="${DEBUG_TOOLS_TEST_IDS.auditEntry}"]`)
        .should(($rows) => {
          expect($rows.toArray().map((row) => row.textContent?.trim())).to.deep.equal(expected);
        });
      return driver;
    },
    /** Saves, then asserts the screen asked for the trail again — the refetch is async, so the
     *  growth is retried like every Cypress assertion. */
    saveAndExpectTheTrailReread() {
      let callsBeforeSave = 0;
      cy.wrap(null).then(() => {
        callsBeforeSave = backend.callsTo(AppDebugService.method.listAuditEntries).length;
      });
      driver.save();
      cy.wrap(null).should(() => {
        expect(backend.callsTo(AppDebugService.method.listAuditEntries).length).to.be.greaterThan(callsBeforeSave);
      });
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
