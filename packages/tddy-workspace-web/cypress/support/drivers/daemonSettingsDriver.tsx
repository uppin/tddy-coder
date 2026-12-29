/**
 * Fluent driver for the daemon settings screen: mounting, editing and asserting, so the tests
 * stay free of selectors and RPC wiring.
 */

import React from "react";
import { create } from "@bufbuild/protobuf";
import { Code, ConnectError, createClient } from "@connectrpc/connect";
import { anInMemoryRpcBackend } from "tddy-connectrpc-testkit";
import { DaemonSettingsScreen } from "../../../src/settings/DaemonSettingsScreen";
import {
  DaemonConfigService,
  GetConfigResponseSchema,
  GetIntegrationStatusResponseSchema,
  UpdateConfigResponseSchema,
  type IntegrationState,
} from "tddy-client-web/gen/daemon_config_pb";
import { TEST_IDS, byTestId } from "../testIds";

export const SESSION_TOKEN = "tok";

/** The configuration the daemon under test is running with. */
export function aDaemonConfiguration() {
  return {
    settings: {
      livekit: {
        url: "ws://127.0.0.1:7880",
        publicUrl: "ws://127.0.0.1:7880",
        apiKey: "devkey",
        commonRoom: "tddy-lobby",
        apiSecretSet: true,
        enabled: true,
      },
      listen: { webPort: 8899, webHost: "127.0.0.1" },
    },
    configPath: "/etc/tddy/daemon.yaml",
  };
}

/** The same daemon with the operator's LiveKit switch off — every credential still in place. */
export function aDaemonWithLiveKitSwitchedOff() {
  const configuration = aDaemonConfiguration();
  return {
    ...configuration,
    settings: {
      ...configuration.settings,
      livekit: { ...configuration.settings.livekit, enabled: false },
    },
  };
}

/** Serves `aDaemonConfiguration()`; how it answers an update is each factory's business. */
function aDaemonServing() {
  return anInMemoryRpcBackend().onUnary(
    DaemonConfigService.method.getConfig,
    () => create(GetConfigResponseSchema, aDaemonConfiguration()),
  );
}

/** What a daemon answers `UpdateConfig` with: the fields it can only apply after a restart. */
export function anUpdateAnswer(restartRequired: string[] = []) {
  return create(UpdateConfigResponseSchema, { restartRequired });
}

/** A daemon that applies every update to itself immediately. */
export function aDaemonConfigBackend() {
  return aDaemonServing().onUnary(DaemonConfigService.method.updateConfig, () => anUpdateAnswer());
}

/** A daemon whose LiveKit is switched off and which applies every update immediately. */
export function aDaemonConfigBackendWithLiveKitSwitchedOff() {
  return anInMemoryRpcBackend()
    .onUnary(DaemonConfigService.method.getConfig, () =>
      create(GetConfigResponseSchema, aDaemonWithLiveKitSwitchedOff()),
    )
    .onUnary(DaemonConfigService.method.updateConfig, () => anUpdateAnswer());
}

/** A daemon that persists an update but cannot apply `fields` while running. */
export function aDaemonThatCannotApply(fields: string[]) {
  return aDaemonServing().onUnary(DaemonConfigService.method.updateConfig, () => anUpdateAnswer(fields));
}

/** A daemon that refuses updates with `message`. */
export function aDaemonRefusingUpdates(code: Code, message: string) {
  return aDaemonServing().failWith(DaemonConfigService.method.updateConfig, code, message);
}

/**
 * What `GetIntegrationStatus` answers with: LiveKit in `state`, entered `secondsAgo` before the
 * daemon answers. The timestamp is minted at answer time, so a slow mount cannot age the line.
 */
export function aLiveKitIntegration(fields: {
  state: IntegrationState;
  secondsAgo: number;
  error?: string;
  missingFields?: string[];
}) {
  return {
    id: "livekit",
    label: "LiveKit",
    state: fields.state,
    error: fields.error ?? "",
    missingFields: fields.missingFields ?? [],
    secondsAgo: fields.secondsAgo,
  };
}

/** A daemon that also reports its integrations, answering each status read with the next entry. */
export function aDaemonReportingIntegrations(
  ...answers: ReturnType<typeof aLiveKitIntegration>[]
) {
  let read = 0;
  return aDaemonConfigBackend().onUnary(DaemonConfigService.method.getIntegrationStatus, () => {
    const answer = answers[Math.min(read, answers.length - 1)];
    read += 1;
    return anIntegrationStatusAnswer([answer]);
  });
}

/** Telegram's entry, as `GetIntegrationStatus` reports it. */
export function aTelegramIntegration(fields: {
  state: IntegrationState;
  secondsAgo: number;
  error?: string;
  missingFields?: string[];
}) {
  return { ...aLiveKitIntegration(fields), id: "telegram", label: "Telegram" };
}

/** The `GetIntegrationStatus` answer carrying `integrations`, timestamped at answer time. */
function anIntegrationStatusAnswer(integrations: ReturnType<typeof aLiveKitIntegration>[]) {
  return create(GetIntegrationStatusResponseSchema, {
    integrations: integrations.map(({ secondsAgo, ...entry }) => ({
      ...entry,
      sinceUnixMs: BigInt(Date.now() - secondsAgo * 1000),
    })),
  });
}

/** A daemon that reports every one of `integrations` on each status read. */
export function aDaemonReportingAllOf(...integrations: ReturnType<typeof aLiveKitIntegration>[]) {
  return aDaemonConfigBackend().onUnary(DaemonConfigService.method.getIntegrationStatus, () =>
    anIntegrationStatusAnswer(integrations),
  );
}

/**
 * A daemon that reports `integrations` on its first status read and fails every later one with
 * `code` — the daemon restarting under an open settings screen.
 */
export function aDaemonReportingOnceThenFailing(
  code: Code,
  message: string,
  ...integrations: ReturnType<typeof aLiveKitIntegration>[]
) {
  let read = 0;
  return aDaemonConfigBackend().onUnary(DaemonConfigService.method.getIntegrationStatus, () => {
    read += 1;
    if (read > 1) throw new ConnectError(message, code);
    return anIntegrationStatusAnswer(integrations);
  });
}

/** A daemon too old to answer `GetIntegrationStatus`. */
export function aDaemonWithoutIntegrationStatus() {
  return aDaemonConfigBackend().failWith(
    DaemonConfigService.method.getIntegrationStatus,
    Code.Unimplemented,
    "unknown method GetIntegrationStatus",
  );
}

/** A daemon whose status call fails with something other than `Unimplemented`. */
export function aDaemonFailingIntegrationStatus(code: Code, message: string) {
  return aDaemonConfigBackend().failWith(DaemonConfigService.method.getIntegrationStatus, code, message);
}

type Backend = ReturnType<typeof aDaemonConfigBackend>;

export function aDaemonSettingsScreen(backend: Backend) {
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
    typeLiveKitUrl(url: string) {
      byTestId(TEST_IDS.daemonSettingsLivekitUrl).clear().type(url);
      return driver;
    },
    switchLiveKitOff() {
      byTestId(TEST_IDS.daemonSettingsLivekitEnabled).uncheck();
      return driver;
    },
    switchLiveKitOn() {
      byTestId(TEST_IDS.daemonSettingsLivekitEnabled).check();
      return driver;
    },
    save() {
      byTestId(TEST_IDS.daemonSettingsSave).click();
      return driver;
    },
    expectLiveKitUrl(url: string) {
      byTestId(TEST_IDS.daemonSettingsLivekitUrl).should("have.value", url);
      return driver;
    },
    expectLiveKitSwitchedOn() {
      byTestId(TEST_IDS.daemonSettingsLivekitEnabled).should("be.checked");
      return driver;
    },
    expectLiveKitSwitchedOff() {
      byTestId(TEST_IDS.daemonSettingsLivekitEnabled).should("not.be.checked");
      return driver;
    },
    expectLiveKitApiKey(apiKey: string) {
      byTestId(TEST_IDS.daemonSettingsLivekitApiKey).should("have.value", apiKey);
      return driver;
    },
    expectSecretHeldButNotShown(secret: string) {
      byTestId(TEST_IDS.daemonSettingsLivekitSecretState)
        .should("be.visible")
        .and("not.contain.text", secret);
      return driver;
    },
    expectRestartRequired(field: string) {
      byTestId(TEST_IDS.daemonSettingsRestartRequired).should("contain.text", field);
      return driver;
    },
    expectLiveKitStatus(text: string) {
      byTestId(TEST_IDS.daemonSettingsLivekitStatus).should("have.text", text);
      return driver;
    },
    expectNoLiveKitStatus() {
      byTestId(TEST_IDS.daemonSettingsLivekitStatus).should("not.exist");
      return driver;
    },
    expectTelegramStatus(text: string) {
      byTestId(TEST_IDS.daemonSettingsTelegramStatus).should("have.text", text);
      return driver;
    },
    expectNoTelegramStatus() {
      byTestId(TEST_IDS.daemonSettingsTelegramStatus).should("not.exist");
      return driver;
    },
    expectNoError() {
      byTestId(TEST_IDS.daemonSettingsError).should("not.exist");
      return driver;
    },
    expectError(fragment: string) {
      byTestId(TEST_IDS.daemonSettingsError).should("contain.text", fragment);
      return driver;
    },
  };
  return driver;
}
