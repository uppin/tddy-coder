/**
 * A peer's prompt key, as a store prompt carries it (`#vault-prompt` 4/5).
 *
 * The serving daemon pins the key it encrypts a peer's answer under; the browser only shows the
 * fingerprint the peer published and confirms it through the store. Reading those two fields lives
 * here — beside the wire types, not in a prompting surface — so no prompting surface names key
 * material it never computes: it displays a string and sends a confirmation, nothing more.
 */
import {
  HostKeyStanding,
  type OperatorPrompt,
} from "./gen/operator_prompts_pb";

export interface OperatorPromptKey {
  /** The fingerprint the peer published with the prompt. Carried, never computed. */
  readonly fingerprint: string;
  /** How the key stands against the one pinned for that peer. */
  readonly standing: HostKeyStanding;
}

/** The key a peer's store prompt carries: its published fingerprint and its standing. */
export function operatorPromptKeyOf(prompt: OperatorPrompt): OperatorPromptKey {
  return { fingerprint: prompt.hostKeyFingerprint, standing: prompt.standing };
}
