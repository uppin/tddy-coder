/**
 * Host prompt keys, as a spec states them: real key material, and the fingerprint a daemon would
 * publish beside it.
 *
 * Real keys because the passphrase dialog genuinely encrypts its answer under the published key; a
 * stubbed `crypto.subtle` would hollow out the claim that no passphrase leaves in the clear. The
 * fingerprint is computed here from the key's bytes — SHA-256 over the SPKI DER, base64 with the
 * padding stripped, prefixed `SHA256:` — rather than by the code under test.
 *
 * FIXME: a subset of `tddy-hosts-web/cypress/support/hostKeys.ts`; Cypress support is not exported
 * across packages. See the changeset's Refactoring needed.
 */

/** A 2048-bit RSA-OAEP(SHA-256) public key in SPKI DER — the shape a daemon publishes with a prompt. */
export async function anRsaOaepPublicKey(): Promise<Uint8Array> {
  const keyPair = await crypto.subtle.generateKey(
    {
      name: "RSA-OAEP",
      modulusLength: 2048,
      publicExponent: new Uint8Array([0x01, 0x00, 0x01]),
      hash: "SHA-256",
    },
    true,
    ["encrypt", "decrypt"],
  );
  return new Uint8Array(await crypto.subtle.exportKey("spki", keyPair.publicKey));
}

/** The fingerprint a host honestly advertises for `spkiDer`. */
export async function fingerprintOf(spkiDer: Uint8Array): Promise<string> {
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", spkiDer as BufferSource));
  const binary = Array.from(digest, (byte) => String.fromCharCode(byte)).join("");
  return `SHA256:${btoa(binary).replace(/=+$/, "")}`;
}
