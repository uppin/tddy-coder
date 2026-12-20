/**
 * The browser does no prompt cryptography (`#vault-prompt` 4/5).
 *
 * Every prompt — this daemon's or a peer's — is answered in plaintext to the serving daemon's prompt
 * store, which encrypts a peer's answer itself under the key it pinned for that peer. So no web
 * package that answers prompts may encrypt, fingerprint or pin anything: Web Crypto is only
 * available on a secure origin, and a dashboard opened over plain HTTP must still answer prompts.
 */
import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";

const PACKAGES = join(import.meta.dir, "..", "..");
/** The packages whose surfaces answer an operator's prompts. */
const PROMPT_ANSWERING_PACKAGES = ["tddy-hosts-web", "tddy-session-web", "tddy-web"];
/** What the browser's prompt cryptography was built from. */
const BROWSER_CRYPTO = [/crypto\.subtle/, /\bsubtleCrypto\b/, /\bencryptForHost\b/, /\bhostKeyPinning\b/, /\bhostKeyFingerprint\b/, /\buseHostPromptAnswer\b/];
/** The modules that held it, which go with it. */
const REMOVED_MODULES = [
  "tddy-hosts-web/src/encryptForHost.ts",
  "tddy-hosts-web/src/hostKeyFingerprint.ts",
  "tddy-hosts-web/src/hostKeyPinning.ts",
  "tddy-hosts-web/src/subtleCrypto.ts",
  "tddy-hosts-web/src/useHostPromptAnswer.ts",
];

function sourcesUnder(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return name === "gen" || name === "node_modules" ? [] : sourcesUnder(path);
    const isSource = /\.(ts|tsx)$/.test(name) && !/\.test\.tsx?$/.test(name);
    return isSource ? [path] : [];
  });
}

describe("prompt answering in the browser", () => {
  test("no_prompt_flow_calls_web_crypto", () => {
    // Given every production source of the packages that answer prompts
    const sources = PROMPT_ANSWERING_PACKAGES.flatMap((pkg) => sourcesUnder(join(PACKAGES, pkg, "src")));

    // When they are searched for the browser's prompt cryptography
    const found = sources.flatMap((path) => {
      const text = readFileSync(path, "utf8");
      return BROWSER_CRYPTO.filter((pattern) => pattern.test(text)).map(
        (pattern) => `${relative(PACKAGES, path)}: ${pattern.source}`,
      );
    });

    // Then none is left, and neither are the modules that held it
    expect({
      found,
      modulesLeft: REMOVED_MODULES.filter((module) => existsSync(join(PACKAGES, module))),
    }).toEqual({ found: [], modulesLeft: [] });
  });
});
