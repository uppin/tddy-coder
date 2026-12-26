import { defineConfig } from "cypress";
import * as fs from "fs";
import * as path from "path";
import { fileURLToPath } from "url";
import { spawn } from "child_process";
import { AccessToken } from "livekit-server-sdk";
import createDebug from "debug";
import { LivekitDockerTestkit } from "./cypress/support/livekitDockerTestkit.js";

const log = createDebug("tddy:livekit-web:echo-server");

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "../..");

const DEV_API_KEY = "devkey";
const DEV_API_SECRET = "secret";
const SERVER_IDENTITY = "server";
const CLIENT_IDENTITY = "client";
const ROOM_NAME = "echo-cypress-test";

function getEchoServerPath(): string {
  // CI stages the workspace binaries into TDDY_WORKSPACE_BIN_DIR; a local run finds them in the
  // checkout's target/debug (where `scripts/bazel-bins.sh --out target/debug` stages them).
  const binDir = process.env.TDDY_WORKSPACE_BIN_DIR ?? `${repoRoot}/target/debug`;
  return path.join(binDir, "examples", "echo_server");
}

const testkit = new LivekitDockerTestkit();

export default defineConfig({
  defaultCommandTimeout: 15000,
  component: {
    devServer: {
      framework: "react",
      bundler: "vite",
    },
    specPattern: "cypress/component/**/*.cy.{ts,tsx}",
    supportFile: "cypress/support/component.ts",
    setupNodeEvents(on, config) {
      const logFile = path.join(__dirname, "cypress-debug.log");
      let echoServerProcess: ReturnType<typeof spawn> | null = null;

      const stopEchoServer = () => {
        if (echoServerProcess) {
          echoServerProcess.kill("SIGTERM");
          echoServerProcess = null;
        }
      };

      const startEchoServerImpl = async (
        withReflection: boolean
      ): Promise<{ url: string; roomName: string; clientToken: string }> => {
        log(`startEchoServer(withReflection=${withReflection}): starting the LiveKit testkit`);
        const wsUrl = await testkit.start();
        log(`testkit ready at ${wsUrl}`);

        const serverToken = new AccessToken(DEV_API_KEY, DEV_API_SECRET, {
          identity: SERVER_IDENTITY,
        });
        serverToken.addGrant({
          roomJoin: true,
          room: ROOM_NAME,
          canPublish: true,
          canSubscribe: true,
        });
        const token = await serverToken.toJwt();

        const binaryPath = getEchoServerPath();
        if (!fs.existsSync(binaryPath)) {
          throw new Error(
            `Echo server binary not found at ${binaryPath}. Run: scripts/bazel-bins.sh --profile debug --bin examples/echo_server --out target/debug`
          );
        }

        const spawnArgs = ["--url", wsUrl, "--token", token];
        if (withReflection) {
          spawnArgs.push("--reflection");
        }

        return new Promise<{ url: string; roomName: string; clientToken: string }>(
          (resolve, reject) => {
            log(`spawning ${binaryPath}`);
            echoServerProcess = spawn(binaryPath, spawnArgs, {
              stdio: ["ignore", "pipe", "pipe"],
              env: { ...process.env, RUST_LOG: "info" },
            });

            let stdout = "";
            let resolved = false;
            echoServerProcess.stdout?.on("data", (data) => {
              stdout += data.toString();
              if (stdout.includes("READY") && !resolved) {
                log("echo server printed READY");
                resolved = true;
                clearTimeout(timeout);
                const clientToken = new AccessToken(DEV_API_KEY, DEV_API_SECRET, {
                  identity: CLIENT_IDENTITY,
                });
                clientToken.addGrant({
                  roomJoin: true,
                  room: ROOM_NAME,
                  canPublish: true,
                  canSubscribe: true,
                });
                clientToken.toJwt().then((clientJwt) => {
                  resolve({
                    url: wsUrl,
                    roomName: ROOM_NAME,
                    clientToken: clientJwt,
                  });
                });
              }
            });

            echoServerProcess.stderr?.on("data", (data) => {
              const msg = data.toString();
              console.error("[echo_server]", msg);
              fs.appendFileSync(logFile, `[echo_server] ${msg}`);
            });

            echoServerProcess.on("error", reject);

            const timeout = setTimeout(() => {
              if (!resolved) {
                resolved = true;
                reject(new Error("Echo server did not print READY within 10s"));
              }
            }, 10000);
          }
        );
      };

      on("after:run", () => {
        stopEchoServer();
        testkit.stop();
      });

      on("task", {
        log(message: string) {
          console.log(message);
          fs.appendFileSync(logFile, message + "\n");
          return null;
        },
        async startEchoServer() {
          return startEchoServerImpl(false);
        },
        async startEchoServerWithReflection() {
          // Same as startEchoServer, but the participant also hosts the gRPC
          // ServerReflection service (echo_server --reflection).
          return startEchoServerImpl(true);
        },
        stopEchoServer() {
          stopEchoServer();
          return null;
        },
        async generateToken(args: { room: string; identity: string }) {
          const token = new AccessToken(DEV_API_KEY, DEV_API_SECRET, {
            identity: args.identity,
          });
          token.addGrant({
            roomJoin: true,
            room: args.room,
            canPublish: true,
            canSubscribe: true,
          });
          return token.toJwt();
        },
      });

      return config;
    },
  },
  video: false,
  screenshotOnRunFailure: false,
});
