import React from "react";
import { ConnectError, Code } from "@connectrpc/connect";
import { TransportTestHarness } from "../support/TransportTestHarness";

/** Deduplicate logs (e.g. from React Strict Mode double-mount) while preserving order. */
function dedupeLogs(logs: string[]): string[] {
  const seen = new Set<string>();
  return logs.filter((l) => {
    if (seen.has(l)) return false;
    seen.add(l);
    return true;
  });
}

describe("LiveKitTransport", () => {
  let serverUrl: string;
  let clientToken: string;
  let serverIdentity: string;

  before(() => {
    return cy
      .task("startEchoServer")
      .then((result: { url: string; clientToken: string; serverIdentity: string }) => {
        serverUrl = result.url;
        clientToken = result.clientToken;
        serverIdentity = result.serverIdentity;
      });
  });

  after(() => {
    cy.task("stopEchoServer");
  });

  it("handles server streaming", () => {
    cy.mount(
      <TransportTestHarness
        url={serverUrl}
        token={clientToken}
        serverIdentity={serverIdentity}
        action="server-stream"
        message="streaming"
      />
    );
    cy.get('[data-test="status"]').should("contain", "done");
    cy.window().then((win) => {
      const logs = dedupeLogs((win as unknown as { cypressLogs?: string[] }).cypressLogs ?? []);
      const streamLogs = logs.filter((l) => l.includes("[TEST] stream message"));
      expect(streamLogs).to.have.length(3);
      expect(streamLogs[0]).to.include("streaming #1");
      expect(streamLogs[1]).to.include("streaming #2");
      expect(streamLogs[2]).to.include("streaming #3");
    });
  });

  it("handles unary echo", () => {
    cy.mount(
      <TransportTestHarness
        url={serverUrl}
        token={clientToken}
        serverIdentity={serverIdentity}
        action="unary"
        message="hello world"
      />
    );
    cy.get('[data-test="status"]').should("contain", "done");
    cy.window().then((win) => {
      const logs = dedupeLogs((win as unknown as { cypressLogs?: string[] }).cypressLogs ?? []);
      const resultLog = logs.find((l) => l.includes("[TEST] echo result:"));
      expect(resultLog).to.include("hello world");
    });
  });

  it("handles client streaming", () => {
    cy.mount(
      <TransportTestHarness
        url={serverUrl}
        token={clientToken}
        serverIdentity={serverIdentity}
        action="client-stream"
        message="hello world"
      />
    );
    cy.get('[data-test="status"]').should("contain", "done");
    cy.window().then((win) => {
      const logs = dedupeLogs((win as unknown as { cypressLogs?: string[] }).cypressLogs ?? []);
      const resultLog = logs.find((l) => l.includes("[TEST] echo result:"));
      expect(resultLog).to.include("hello | world");
    });
  });

  it("handles bidi streaming", () => {
    cy.mount(
      <TransportTestHarness
        url={serverUrl}
        token={clientToken}
        serverIdentity={serverIdentity}
        action="bidi-stream"
        message="a b c"
      />
    );
    cy.get('[data-test="status"]').should("contain", "done");
    cy.window().then((win) => {
      const logs = dedupeLogs((win as unknown as { cypressLogs?: string[] }).cypressLogs ?? []);
      const streamLogs = logs.filter((l) => l.includes("[TEST] stream message"));
      expect(streamLogs).to.have.length(3);
      expect(streamLogs[0]).to.include("a");
      expect(streamLogs[1]).to.include("b");
      expect(streamLogs[2]).to.include("c");
    });
  });

  it("handles error (unknown method)", () => {
    cy.mount(
      <TransportTestHarness
        url={serverUrl}
        token={clientToken}
        serverIdentity={serverIdentity}
        action="error"
        message=""
      />
    );
    cy.get('[data-test="status"]').should("contain", "error");
    cy.window().then((win) => {
      const logs = dedupeLogs((win as unknown as { cypressLogs?: string[] }).cypressLogs ?? []);
      const errorLog = logs.find((l) => l.includes("[TEST] error:"));
      expect(errorLog).to.exist;

      const err = (win as unknown as { cypressLastError?: unknown }).cypressLastError;
      expect(err).to.exist;
      expect(err).to.be.instanceOf(ConnectError);
      expect((err as ConnectError).code).to.equal(Code.NotFound);
    });
  });

  it("handles AbortSignal cancellation", () => {
    cy.mount(
      <TransportTestHarness
        url={serverUrl}
        token={clientToken}
        serverIdentity={serverIdentity}
        action="abort"
        message="abort-me"
      />
    );
    cy.get('[data-test="status"]').should("contain", "error");
    cy.window().then((win) => {
      const logs = dedupeLogs((win as unknown as { cypressLogs?: string[] }).cypressLogs ?? []);
      // This asserted on a "[LiveKitTransport]" log line as well, but no
      // production code emits that prefix — src/transport.ts logs through the
      // `debug` package as "tddy:rpc:livekit-transport". What the test is for
      // is that cancellation reaches the caller, which the assertions below
      // prove. See docs/dev/TODO.md for the contract decision still open on
      // whether the transport should emit a stable capturable marker.
      const testError = logs.find((l) => l.includes("[TEST] error:"));
      expect(testError).to.exist;
      expect(testError).to.include("cancelled");
    });
  });
});
