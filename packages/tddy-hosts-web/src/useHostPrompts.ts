/**
 * The question a host is waiting on, for whichever surface can answer it.
 *
 * Subscribes to `HostService.StreamHostPrompts` for one host and surfaces its current
 * outstanding prompt. Nothing else in this app is server-initiated except the ACP bidi stream, so
 * this is the whole of "the daemon asked us something" — the hook returns the prompt and the caller
 * decides what dialog it deserves.
 *
 * `null` for `hostId` subscribes to nothing, the same tri-state `useHostStats` uses: a row that
 * nothing routes to must not silently read another host's prompts.
 *
 * The reading itself is `subscribeHostPrompts`, which is where the teardown lives — unmounting
 * closes the stream even when the host has never raised a prompt, which is the normal case for this
 * feed and which a `for await` parked on its first frame could not do.
 *
 * Feature: `docs/ft/web/hosts-screen-add-key.md`
 */

import { useEffect, useState } from "react";
import { HostService } from "tddy-client-web/gen/host_pb";
import { subscribeHostPrompts, type HostPromptEventLike } from "./hostPromptsSubscription";
import { tddyDebug, useAuth, useHostClient } from "tddy-client-web";

const dbg = tddyDebug("tddy:hosts");

export type { HostPromptEventLike };

/**
 * Subscribe to `hostId`'s prompt feed and return the prompt it is currently waiting on.
 *
 * @param hostId the host to read; `null` to subscribe to nothing.
 * @returns the outstanding prompt, or `null` when the host is not asking anything.
 */
export function useHostPrompts(hostId: string | null): HostPromptEventLike | null {
  const { sessionToken } = useAuth();
  return useHostPromptsFor(hostId, sessionToken ?? "");
}

/**
 * [`useHostPrompts`] for a caller that holds the operator's session token itself.
 *
 * The create-session pane is handed its token as a prop and is mounted without the auth context, so
 * a hook that reads the context would throw there. Everything else about the feed is identical.
 *
 * @param promptId binds the read to one prompt (`#key-unlock` 2/7): only a frame carrying this id
 *   reaches the caller, so a later question on the same host's feed cannot evict the one in hand —
 *   the feed exposes only its latest frame, and a caller answering its session's prompt must not
 *   have it replaced by the next one raised. Omitted, every frame is passed through.
 */
export function useHostPromptsFor(
  hostId: string | null,
  sessionToken: string,
  promptId?: string,
): HostPromptEventLike | null {
  const client = useHostClient(HostService, hostId);
  const [prompt, setPrompt] = useState<HostPromptEventLike | null>(null);

  useEffect(() => {
    if (!client || hostId === null) {
      // Nothing routes here, so there is nothing outstanding either. A prompt left standing from an
      // earlier feed would offer to answer a question no host is waiting on any more.
      setPrompt(null);
      return;
    }

    // A question belongs to the feed that raised it: a host that went away and came back is not
    // still waiting on what it asked before.
    setPrompt(null);

    const subscription = subscribeHostPrompts(
      (signal) =>
        client.streamHostPrompts(
          { sessionToken, daemonInstanceId: hostId },
          { signal },
        ),
      (event) => {
        // Filtered on arrival rather than by comparing the latest frame afterwards: the feed
        // exposes only the frame raised last, so one raised for another session after ours would
        // have replaced it before any comparison could keep it.
        if (promptId === undefined || event.promptId === promptId) setPrompt(event);
      },
      (error) => {
        // Not the caller's to render: this hook reports what a host is asking, and a feed that died
        // is asking nothing. Said out loud all the same, because a dead feed and an idle one look
        // identical from here.
        dbg("useHostPrompts: host prompt stream ended", hostId, error);
      },
    );

    return () => subscription.unsubscribe();
  }, [client, hostId, sessionToken, promptId]);

  return prompt;
}
