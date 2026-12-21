/**
 * Asks the operator to sign in to a host's desktop, shaped by the methods that desktop advertises
 * (`#host-desktops 8/8`).
 *
 * Answers a `DESKTOP_CREDENTIALS` question. The fields are the chosen method's and no others:
 *
 * | Method | Fields |
 * |---|---|
 * | VNC Authentication | password |
 * | VeNCrypt Plain / TLSPlain, Apple Remote Desktop, RDP TLS | username, password |
 * | RDP NLA | username, domain (optional), password |
 *
 * The strongest advertised method is preselected and the operator can switch to any other one the
 * desktop advertised. **Remember** asks the host to keep the credential in the operator's
 * credential vault; unticked, it is used once and kept nowhere.
 *
 * The question arrives through the serving daemon's prompt store (`#vault-prompt` 4/5), and the
 * answer leaves this component in plaintext over the local link — the encoded
 * `DesktopCredentialAnswer` the store takes, which encrypts it for a peer under the key it pinned
 * for that peer. A desktop sign-in never reuses the superseded `VncPassphraseDialog` / `vnc_*`
 * surface.
 *
 * `error` is the desktop's own reason for refusing the last sign-in, shown when the host asks
 * again.
 */

import { create, toBinary } from "@bufbuild/protobuf";
import React, { useState } from "react";
import {
  DesktopAuthMethod,
  DesktopCredentialAnswerSchema,
} from "tddy-client-web/gen/screen_sharing_pb";
import { HostKeyStanding } from "tddy-client-web/gen/operator_prompts_pb";

export interface HostDesktopSignInDialogProps {
  /** The daemon whose desktop this signs in to. */
  hostId: string;
  /** The desktop, as the prompt names it. */
  subject: string;
  /** How the key the serving daemon would encrypt under stands against the pinned one. */
  standing: HostKeyStanding;
  /** The fingerprint the peer published with the prompt, shown while its key stands changed. */
  fingerprint: string;
  /** Whether this page is on the daemon's machine, so an answer typed here will be taken. */
  local: boolean;
  /** The methods the desktop advertises that tddy can sign in with, as `InspectHostDesktop` read them. */
  offered: DesktopAuthMethod[];
  /** Confirm the peer's changed key, once per press: the store pins it only after two. */
  onConfirmKey: () => void;
  /** Receives the encoded `DesktopCredentialAnswer` — plaintext, over the local link. */
  onSubmit: (answer: Uint8Array) => void;
  onCancel: () => void;
  /** Why the desktop refused the previous sign-in, in its own words. */
  error?: string;
}

/** What each method asks for, and what an operator calls it. */
const METHODS: Record<
  number,
  { label: string; username: boolean; domain: boolean; strength: number }
> = {
  [DesktopAuthMethod.RDP_NLA]: { label: "RDP (NLA)", username: true, domain: true, strength: 6 },
  [DesktopAuthMethod.APPLE_REMOTE_DESKTOP]: {
    label: "Apple Remote Desktop",
    username: false,
    domain: false,
    strength: 5,
  },
  [DesktopAuthMethod.VENCRYPT_TLS_PLAIN]: {
    label: "VeNCrypt (TLS, username and password)",
    username: true,
    domain: false,
    strength: 4,
  },
  [DesktopAuthMethod.VENCRYPT_PLAIN]: {
    label: "VeNCrypt (username and password)",
    username: true,
    domain: false,
    strength: 3,
  },
  [DesktopAuthMethod.RDP_TLS]: { label: "RDP (TLS)", username: true, domain: false, strength: 2 },
  [DesktopAuthMethod.VNC_PASSWORD]: {
    label: "VNC password",
    username: false,
    domain: false,
    strength: 1,
  },
};

/** The methods this dialog can sign in with, strongest first. */
function signInMethods(offered: DesktopAuthMethod[]): DesktopAuthMethod[] {
  return offered
    .filter((method) => method in METHODS)
    .sort((a, b) => METHODS[b].strength - METHODS[a].strength);
}

export function HostDesktopSignInDialog({
  hostId,
  subject,
  standing,
  fingerprint,
  local,
  offered,
  onConfirmKey,
  onSubmit,
  onCancel,
  error,
}: HostDesktopSignInDialogProps): React.ReactElement {
  const methods = signInMethods(offered);
  const [chosen, setChosen] = useState<DesktopAuthMethod | null>(null);
  // The strongest advertised method until the operator picks another; a pick the desktop no longer
  // advertises (a re-ask with a different list) falls back to the strongest.
  const method = chosen !== null && methods.includes(chosen) ? chosen : methods[0];
  const fields = METHODS[method];

  const [username, setUsername] = useState("");
  const [domain, setDomain] = useState("");
  const [password, setPassword] = useState("");
  const [remember, setRemember] = useState(false);
  const [sending, setSending] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);

  // A peer's changed or mismatched key blocks the answer: the serving daemon would encrypt under
  // a key it must not trust yet — or under no key at all.
  const keyChanged = standing === HostKeyStanding.CHANGED;
  const keyMismatched = standing === HostKeyStanding.MISMATCHED;
  const blocked = sending || keyChanged || keyMismatched || !local;

  const handleSubmit = (event: React.FormEvent) => {
    event.preventDefault();
    if (blocked) return;
    // Sent once: the prompt takes exactly one answer, and the field must not still hold the
    // secret after it left.
    setSending(true);
    setFailure(null);
    try {
      const answer = create(DesktopCredentialAnswerSchema, {
        method,
        username: fields.username ? username : "",
        domain: fields.domain ? domain : "",
        password,
        remember,
      });
      onSubmit(toBinary(DesktopCredentialAnswerSchema, answer));
    } catch (e) {
      // The answer never left, so say so rather than leaving the operator watching a dead dialog.
      setFailure(e instanceof Error ? e.message : String(e));
    } finally {
      // A secret on screen after the answer left, or failed to, is the same secret on screen.
      setPassword("");
      setSending(false);
    }
  };

  const handleCancel = () => {
    setPassword("");
    onCancel();
  };

  const inputClass = "border border-border rounded px-2 py-1 text-sm bg-background";

  return (
    <div
      data-testid={`host-desktop-sign-in-${hostId}`}
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50"
    >
      <form
        onSubmit={handleSubmit}
        className="bg-background border border-border rounded-md p-4 w-96 flex flex-col gap-3"
      >
        <p className="text-sm font-medium">Sign in to {subject}</p>
        <p className="text-xs text-muted-foreground">
          {hostId} is waiting for this desktop&apos;s credentials to open it.
        </p>
        {!local && (
          <p data-testid="operator-prompt-this-machine-only" className="text-xs text-muted-foreground">
            This prompt can only be answered on the daemon&apos;s own machine: type it in
            Tddy Desktop, or in the dashboard opened at localhost on the daemon&apos;s host.
          </p>
        )}
        {keyChanged && (
          <p data-testid="operator-prompt-key-changed" className="text-xs text-destructive">
            {hostId}&apos;s prompt key changed. Confirm the new key is its own before answering —
            the serving daemon encrypts under it. New key: {fingerprint}
            <button
              type="button"
              data-testid="operator-prompt-confirm-key"
              onClick={onConfirmKey}
              className="ml-2 px-2 py-0.5 text-xs border border-border rounded hover:bg-muted"
            >
              Confirm key
            </button>
          </p>
        )}
        {keyMismatched && (
          <p data-testid="operator-prompt-key-mismatched" className="text-xs text-destructive">
            {hostId} published a key whose fingerprint is not its own. It cannot be answered.
          </p>
        )}
        {error !== undefined && (
          <p data-testid="host-desktop-sign-in-error" className="text-xs text-destructive">
            {error}
          </p>
        )}
        {failure !== null && (
          <p data-testid="host-desktop-sign-in-failure" className="text-xs text-destructive">
            Nothing was sent: {failure}
          </p>
        )}
        <select
          data-testid="host-desktop-sign-in-method"
          aria-label="Sign-in method"
          value={String(method)}
          onChange={(e) => setChosen(Number(e.target.value) as DesktopAuthMethod)}
          className={inputClass}
        >
          {methods.map((m) => (
            <option key={m} value={String(m)}>
              {METHODS[m].label}
            </option>
          ))}
        </select>
        {fields.username && (
          <input
            data-testid="host-desktop-sign-in-username"
            type="text"
            autoComplete="off"
            value={username}
            disabled={blocked}
            onChange={(e) => setUsername(e.target.value)}
            className={inputClass}
            placeholder="Username"
          />
        )}
        {fields.domain && (
          <input
            data-testid="host-desktop-sign-in-domain"
            type="text"
            autoComplete="off"
            value={domain}
            disabled={blocked}
            onChange={(e) => setDomain(e.target.value)}
            className={inputClass}
            placeholder="Domain (optional)"
          />
        )}
        <input
          data-testid="host-desktop-sign-in-password"
          type="password"
          autoComplete="off"
          value={password}
          disabled={blocked}
          onChange={(e) => setPassword(e.target.value)}
          className={inputClass}
          placeholder="Password"
        />
        <label className="text-xs flex items-center gap-2">
          <input
            data-testid="host-desktop-sign-in-remember"
            type="checkbox"
            checked={remember}
            onChange={(e) => setRemember(e.target.checked)}
          />
          <span>Remember this sign-in on {hostId}</span>
        </label>
        <div className="flex gap-2 justify-end">
          <button
            type="button"
            data-testid="host-desktop-sign-in-cancel"
            onClick={handleCancel}
            className="px-3 py-1 text-xs border border-border rounded hover:bg-muted"
          >
            Cancel
          </button>
          <button
            type="submit"
            data-testid="host-desktop-sign-in-submit"
            disabled={blocked}
            className="px-3 py-1 text-xs bg-foreground text-background rounded hover:opacity-90 disabled:opacity-50"
          >
            Send
          </button>
        </div>
      </form>
    </div>
  );
}
