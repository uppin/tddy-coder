/**
 * Load a private key into a host's ssh-agent, from the browser.
 *
 * This is the surface that *starts* the flow the rest of this node builds. `AddHostKey` blocks for
 * as long as the add takes: it raises a passphrase prompt on `StreamHostPrompts`, waits for the
 * ciphertext to come back on `AnswerHostPrompt`, unlocks the key and hands it to the agent. So this
 * component both issues that call and, through `useHostPrompts`, renders the dialog the same call
 * is waiting on.
 *
 * It is offered **only where there is an agent to add to**. A host whose agent did not answer needs
 * an agent started, not a key loaded, and offering an add there would put a control in front of an
 * operator that cannot do anything. `HostRowSshAgent` already draws that distinction for the
 * summary text; this reads the same block rather than restating the rule.
 *
 * The outcome is reported from `AddHostKeyOutcome`, not from `added` alone. A wrong passphrase is
 * worth retyping, an absent agent is not, and an expired prompt means answering faster — three
 * different next actions, which is the entire reason the response carries an enum.
 *
 * The prompt question itself — its feed and the answer — is `useHostPromptAnswer`, shared with
 * the create-session form's start, when the host is any other daemon. The serving daemon's own
 * prompts arrive through its prompt store instead (`useOperatorPrompts` /
 * `useOperatorPromptAnswer`), in plaintext over the local link.
 *
 * The key is named by an **absolute path**, in the picker and in the field alike. `~` is expanded
 * nowhere — not here, which does not know the host's home, and not in the daemon, whose confinement
 * is deliberately lexical — and its refusal (`KEY_OUTSIDE_HOME`) names no path, so an operator who
 * sent one would be told only that their key must be inside a home it already was inside. This side
 * holds the context that makes that legible, so this side refuses it.
 *
 * The prompt feed is read only while an add is in flight, so a screenful of hosts nobody is adding a
 * key to opens no streams at all.
 *
 * Feature: `docs/ft/web/hosts-screen-add-key.md`
 */

import React, { useEffect, useRef, useState } from "react";
import {
  AddHostKeyOutcome,
  HostPromptKind,
  HostService,
  ProbeOutcome,
  type AddHostKeyResponse,
  type HostKeyCandidate,
  type HostSshAgent,
} from "tddy-client-web/gen/host_pb";
import { useAuth, tddyDebug } from "tddy-client-web";
import { HostPassphraseDialog } from "./HostPassphraseDialog";
import { OperatorPromptDialog } from "./OperatorPromptDialog";
import { useHostPromptAnswer } from "./useHostPromptAnswer";
import { useOperatorPromptAnswer, useOperatorPrompts } from "./operatorPrompts";
import type { OperatorPromptView } from "./operatorPrompts";
import { useHostClient, useSelectedDaemon } from "tddy-client-web";

const dbg = tddyDebug("tddy:hosts");

export interface HostAddKeyActionProps {
  instanceId: string;
  /** This host's ssh-agent probe result — the same block `HostRowSshAgent` summarises. */
  sshAgent: HostSshAgent | undefined;
  /**
   * The page's origin; defaults to `window.location.origin`. On the serving daemon's own host the
   * passphrase goes through its prompt store, which takes it only from this machine
   * (`#vault-prompt` 2/5) — anywhere else the dialog says where to answer instead of offering a
   * field.
   */
  origin?: string;
}

/** What the add came to, as an operator reads it. */
interface AddReport {
  text: string;
  /** The daemon's own words, when it had any — detail, never the distinction itself. */
  title?: string;
}

/**
 * Whether an ssh-agent answered for this host, and there is therefore something to add a key to.
 *
 * Only `OK` licenses a finding, for the reason `HostRowSshAgent` spells out: proto3 enums are open,
 * so a probe outcome this bundle cannot name must not be read as a reachable agent. An agent
 * holding keys already is still an agent worth adding to — a host commonly needs a second key.
 */
function anAgentAnswered(sshAgent: HostSshAgent | undefined): boolean {
  return sshAgent !== undefined && sshAgent.outcome === ProbeOutcome.OK && sshAgent.reachable;
}

/**
 * What `outcome` means for the operator standing in front of it.
 *
 * Written per arm rather than by echoing `failureReason`, because the response carries an enum
 * precisely so that a daemon with nothing to say still distinguishes the three failures an operator
 * would act on differently. `failureReason` is offered as detail — except on the arm that has no
 * meaning of its own, where it is the only account there is.
 */
function reportOf(response: AddHostKeyResponse): AddReport {
  const detail = response.failureReason === "" ? undefined : response.failureReason;
  switch (response.outcome) {
    case AddHostKeyOutcome.ADDED:
      return { text: "Key added.", title: detail };
    case AddHostKeyOutcome.WRONG_PASSPHRASE:
      return { text: "That passphrase did not unlock the key. Try again.", title: detail };
    case AddHostKeyOutcome.PROMPT_EXPIRED:
      return {
        text: "The question expired before it was answered. Start the add again.",
        title: detail,
      };
    case AddHostKeyOutcome.NO_AGENT:
      return {
        text: "No ssh-agent answered on this host, so there was nothing to load the key into.",
        title: detail,
      };
    case AddHostKeyOutcome.KEY_UNREADABLE:
      return { text: "That key could not be read on this host.", title: detail };
    // UNSPECIFIED — the daemon's own fallback, for an answer it could not decrypt or an agent that
    // refused — and every outcome a newer daemon may add that this bundle cannot name. Neither has
    // a cause this bundle can state, so the daemon's words stand in rather than an invented one.
    default:
      return { text: detail ?? "The key was not added.", title: undefined };
  }
}

export function HostAddKeyAction({
  instanceId,
  sshAgent,
  origin,
}: HostAddKeyActionProps): React.ReactElement | null {
  const client = useHostClient(HostService, instanceId);
  const { sessionToken } = useAuth();
  // The daemon serving this page answers its own prompts through its prompt store
  // (`#vault-prompt` 2/5); any other host keeps the per-host encrypted path until `#vault-prompt`
  // 4/5.
  const { servingInstanceId } = useSelectedDaemon();
  const viaStore = servingInstanceId !== undefined && servingInstanceId === instanceId;
  const [subject, setSubject] = useState("");
  const [adding, setAdding] = useState(false);
  // The in-flight `AddHostKey`, so cancelling the dialog can end it. The call blocks for the
  // prompt's whole lifetime, and a cancel that only closed the dialog would leave the row disabled
  // for minutes with nothing on screen explaining the wait.
  const addInFlight = useRef<AbortController | null>(null);
  const [report, setReport] = useState<AddReport | null>(null);
  const [addedFingerprint, setAddedFingerprint] = useState<string | null>(null);

  // Only while a call of ours is blocked on an answer: an inactive row costs no stream.
  const { prompt: outstandingPrompt, answering, acceptChangedKey, answer, cancel } =
    useHostPromptAnswer(instanceId, adding && !viaStore, sessionToken ?? "");
  // The serving daemon's own prompts, answered in plaintext through its store — no stream while
  // the add is to another host.
  const storePrompts = useOperatorPrompts(sessionToken ?? "", adding && viaStore);
  const storeAnswering = useOperatorPromptAnswer(sessionToken ?? "", origin);
  // Answered, declined or cancelled here: the prompt leaves the feed when its resolution arrives,
  // but the dialog must not wait for that round trip to close.
  const [handledStorePromptId, setHandledStorePromptId] = useState<string | null>(null);
  useEffect(() => {
    if (!adding) setHandledStorePromptId(null);
  }, [adding]);
  const storePrompt: OperatorPromptView | null = viaStore
    ? [...storePrompts].reverse().find((prompt) => prompt.promptId !== handledStorePromptId) ?? null
    : null;

  const [candidates, setCandidates] = useState<HostKeyCandidate[]>([]);
  const thereIsAnAgent = anAgentAnswered(sshAgent);

  // Asked once, and only of a host there is an agent to add to: a row that cannot take a key has no
  // business enumerating its operator's keys either. Addressed to this row's own host, because the
  // paths are files on one machine and a listing addressed to nobody in particular would offer
  // paths from whichever daemon took the call.
  useEffect(() => {
    if (!client || !thereIsAnAgent) return;
    let current = true;
    void client
      .listHostKeyCandidates({ sessionToken: sessionToken ?? "", daemonInstanceId: instanceId })
      .then((listed) => {
        if (current) setCandidates(listed.candidates);
      })
      .catch((error: unknown) => {
        // Not the operator's problem: a host that cannot say what keys it has — an older daemon, a
        // refusal — is not a host that cannot take one, and the field beside the picker still works.
        dbg("HostAddKeyAction: host offered no key listing", instanceId, error);
      });
    return () => {
      current = false;
    };
  }, [client, thereIsAnAgent, instanceId, sessionToken]);

  if (!thereIsAnAgent) {
    return null;
  }

  // One subject, two ways to name it: picking sets it, typing replaces it, and a typed path that is
  // none of the offered ones leaves the picker showing nothing rather than a choice nobody made.
  const pickedPath = candidates.some((candidate) => candidate.path === subject) ? subject : "";

  const startAdd = async () => {
    if (!isAnAbsolutePath(subject)) {
      // Refused here rather than sent: `confined_to_home` rejects this, and its refusal names no
      // path on purpose, so an operator who typed `~/.ssh/id_ed25519` would be told their key must
      // be inside their home — about a path that was.
      setReport({ text: ABSOLUTE_PATH_REQUIRED });
      return;
    }
    if (!client) {
      // Not a state to paper over: the row can name this host, but nothing routes to it, so the add
      // was never issued and must not read as one that failed on the host.
      setReport({ text: "This host cannot be reached from here." });
      return;
    }
    const call = new AbortController();
    addInFlight.current = call;
    setAdding(true);
    setReport(null);
    setAddedFingerprint(null);
    try {
      const response = await client.addHostKey(
        {
          sessionToken: sessionToken ?? "",
          daemonInstanceId: instanceId,
          subject,
        },
        { signal: call.signal },
      );
      setReport(reportOf(response));
      // The fingerprint the agent reported, so the operator can match it against the key list
      // beside it rather than taking "done" on trust.
      setAddedFingerprint(response.added ? response.fingerprint : null);
    } catch (error) {
      // A call we aborted ourselves is not a failure to report: the operator already knows, because
      // they are the one who cancelled, and `cancelAdd` has said so.
      if (!call.signal.aborted) {
        setReport({ text: `The add could not be sent: ${messageOf(error)}` });
      }
    } finally {
      setAdding(false);
    }
  };

  /**
   * Give up on the add the operator started.
   *
   * What ends here is this browser's side: the call is aborted and the control comes back, rather
   * than staying disabled for the prompt's full TTL. The prompt itself stands until it expires on
   * its own — unanswered, which is a state the daemon already handles.
   */
  const cancelAdd = () => {
    cancel();
    addInFlight.current?.abort();
    addInFlight.current = null;
    // Not left to the aborted call's `finally`: the row must come back now, whether or not the
    // transport surfaces the abort as a rejection.
    setAdding(false);
    setReport({ text: "The add was cancelled. Nothing was sent." });
  };

  /** Send the ciphertext the dialog produced. The passphrase itself never reaches this component. */
  const answerPrompt = async (encryptedAnswer: Uint8Array) => {
    const refusal = await answer(encryptedAnswer);
    if (refusal !== null) setReport({ text: refusal });
  };

  /** Send the passphrase the store dialog produced, in plaintext over the local link. */
  const answerStorePrompt = async (secret: string) => {
    if (storePrompt === null) return;
    // One prompt accepts exactly one answer, so the question is closed here rather than when the
    // resolution comes back.
    setHandledStorePromptId(storePrompt.promptId);
    try {
      const result = await storeAnswering.answer(storePrompt, secret);
      if (!result.accepted) {
        setReport({
          text:
            result.rejectionReason === ""
              ? "The host refused that answer."
              : `The host refused that answer: ${result.rejectionReason}`,
        });
      }
    } catch (error) {
      setReport({ text: `The answer could not be sent: ${messageOf(error)}` });
    }
  };

  return (
    <span
      data-testid={`hosts-row-${instanceId}-add-key`}
      className="flex items-baseline gap-1"
    >
      {candidates.length > 0 && (
        <select
          data-testid={`hosts-row-${instanceId}-add-key-choices`}
          aria-label={`Keys ${instanceId} offered to load into its ssh-agent`}
          // The picked path *is* the subject: it goes back to the host unchanged, because the
          // confinement it is read under is lexical and would refuse anything this side adorned.
          value={pickedPath}
          disabled={adding}
          onChange={(event) => setSubject(event.target.value)}
          className="border border-border rounded px-1 text-xs bg-background font-mono max-w-64"
        >
          <option value="">Pick a key…</option>
          {candidates.map((candidate) => (
            <option key={candidate.path} value={candidate.path}>
              {`${candidate.path} — ${candidate.keyType} ${candidate.fingerprint}`}
            </option>
          ))}
        </select>
      )}
      <input
        data-testid={`hosts-row-${instanceId}-add-key-subject`}
        type="text"
        aria-label={`Private key to load into ${instanceId}'s ssh-agent`}
        value={subject}
        disabled={adding}
        onChange={(event) => setSubject(event.target.value)}
        // An absolute path, because that is the only kind the host accepts and the only kind the
        // picker beside this field offers. `~` is expanded nowhere.
        placeholder="/home/you/.ssh/id_ed25519"
        className="border border-border rounded px-1 text-xs bg-background font-mono w-48"
      />
      <button
        type="button"
        data-testid={`hosts-row-${instanceId}-add-key-start`}
        onClick={() => void startAdd()}
        disabled={adding || subject.trim() === ""}
        className="px-2 border border-border rounded hover:bg-muted disabled:opacity-50"
      >
        Add
      </button>
      {report !== null && (
        <span data-testid={`hosts-row-${instanceId}-add-key-outcome`} title={report.title}>
          {report.text}
        </span>
      )}
      {addedFingerprint !== null && (
        <span
          data-testid={`hosts-row-${instanceId}-add-key-added`}
          className="break-all font-mono"
        >
          {addedFingerprint}
        </span>
      )}
      {storePrompt !== null && (
        <OperatorPromptDialog
          hostId={instanceId}
          kind={HostPromptKind.SSH_KEY_PASSPHRASE}
          subject={storePrompt.subject}
          expiresAtUnixMs={storePrompt.expiresAtUnixMs}
          local={storeAnswering.local}
          onSubmit={(secret) => void answerStorePrompt(secret)}
          onCancel={cancelAdd}
        />
      )}
      {!viaStore && outstandingPrompt !== null && (
        <HostPassphraseDialog
          hostId={instanceId}
          subject={outstandingPrompt.subject}
          // The key in hand, and only what has been established about *it*. Both derived facts come
          // from `answering`, whose prompt is this one, so the fingerprint on screen is the digest
          // of the very bytes beside it — never the string advertised with them, and never the
          // previous key's. Until that pair exists there is nothing to say and nothing to send.
          fingerprint={answering?.check.fingerprint ?? null}
          spkiDer={outstandingPrompt.hostPublicKey}
          keyContinuity={answering?.check.verdict ?? { kind: "unchecked" }}
          onSubmit={(encryptedAnswer) => void answerPrompt(encryptedAnswer)}
          onAcceptChangedKey={acceptChangedKey}
          onCancel={cancelAdd}
        />
      )}
    </span>
  );
}

/**
 * What an operator is told when the path they typed is not one the host can accept.
 *
 * Says what to do about it, which the daemon's own refusal deliberately cannot: `KEY_OUTSIDE_HOME`
 * names no path, so a `~` sent to the host comes back as "a key must be a path inside your own home"
 * about a path that was inside it.
 */
const ABSOLUTE_PATH_REQUIRED =
  "Name the key by its absolute path on this host, starting with “/” — “~” is not expanded anywhere.";

/**
 * Whether `subject` is a path the host's confinement can accept.
 *
 * The same lexical question `confined_to_home` asks, restated on the side that can explain the
 * answer. Nothing here resolves anything: a path is absolute or it is not.
 */
function isAnAbsolutePath(subject: string): boolean {
  return subject.trim().startsWith("/");
}

/** The one line of an error worth putting in front of an operator. */
function messageOf(error: unknown): string {
  return error instanceof Error ? error.message : String(error);
}
