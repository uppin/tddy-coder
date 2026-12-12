/**
 * One session terminal's owner: the component that opened the terminal's stream acquires the
 * terminal's model in the `TerminalModelStore` with that feed and releases it when it unmounts —
 * that is what keeps the stream's lifetime where it was (tab closed, session detached, stream
 * ended) while the terminal's *view* comes and goes with the `TerminalViewSlots` cap.
 */

import { useMemo } from "react";
import type { TerminalFeed } from "tddy-client-web/connections/terminal";
import { TerminalSession, terminalModelKey, useOwnedTerminalModel } from "tddy-terminal-web";
import type { TerminalSessionProps } from "tddy-terminal-web";

type OwnedTerminalSessionProps = Omit<TerminalSessionProps, "feed" | "modelKey" | "shown"> & {
  sessionId: string;
  /** Empty (the default) is the session's Agent terminal. */
  terminalId?: string;
  feed: TerminalFeed;
  /** Whether this terminal is the one on screen; it then takes a view slot. */
  shown: boolean;
};

export function OwnedTerminalSession({
  sessionId,
  terminalId = "",
  feed,
  shown,
  ...rest
}: OwnedTerminalSessionProps) {
  const modelKey = useMemo(() => terminalModelKey(sessionId, terminalId), [sessionId, terminalId]);
  useOwnedTerminalModel(modelKey, feed);
  return <TerminalSession {...rest} sessionId={sessionId} feed={feed} modelKey={modelKey} shown={shown} />;
}
