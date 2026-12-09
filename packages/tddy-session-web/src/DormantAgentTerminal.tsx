import React, { useEffect, useRef, useState } from "react";
import { Code, ConnectError } from "@connectrpc/connect";
import { TerminalView, type TerminalViewHandle } from "tddy-terminal-web";
import { HISTORY_FILTER, HISTORY_THEME } from "tddy-terminal-web";
import {
  createForwardHistoryFetcher,
  TerminalHistoryForwardLoader,
} from "tddy-client-web";
import { rpcFailureText } from "tddy-client-web";
import { useIsMobile, Toast, InlineError } from "tddy-ui-web";
import type { TerminalClient } from "./sessionRuntimeProps";
import { AGENT_TERMINAL_ID } from "./useSessionTerminals";
import { NO_RESUME_PROGRESS, resumeProgressAfter, type ResumeProgressListener } from "./resumeProgress";
import { ResumeProgressList } from "./ResumeProgressList";
import type { ReactivationState } from "./useSessionReactivation";

/**
 * The Agent tab of a session whose agent is not running: what the agent terminal last printed,
 * read-only and in the terminal's history colour scheme (`HISTORY_THEME`, `HISTORY_FILTER`), with a
 * toast that says the session is not running and offers Resume.
 *
 * The output comes from `GetTerminalHistory` for the `main` terminal, which the daemon answers from
 * the session's recording once the process has exited. Keystrokes go nowhere. A session with no
 * recording says "No recorded output".
 *
 * PRD: docs/ft/web/session-terminal-tabs.md (`#session-tabs 6/7`)
 */
export interface DormantAgentTerminalProps {
  sessionId: string;
  sessionToken: string;
  /** The owning daemon's terminal client — where the recorded history is read. */
  terminalClient?: TerminalClient | null;
  /** Resume the session, reporting each streamed event to `onProgress` (`#live-truth` 2/5). A
   *  rejection is shown in the toast and the greyed view stays. */
  onResume: (onProgress?: ResumeProgressListener) => Promise<void>;
  /** A reactivation started by selecting this session (`#live-truth` 5/5): when set, the toast shows
   *  its message, progress and error, and its action is Retry. */
  reactivation?: ReactivationState | null;
  /** Start `reactivation` again after it failed. */
  onRetryReactivation?: () => void;
}

/** A stopped session's whole recording stays scrollable, as the history view's does. */
const RECORDING_SCROLLBACK = 50000;

const NO_TERMINAL_CLIENT =
  "This session's terminal service is not connected, so its recorded output cannot be read.";

/** What reading the recording has found so far. */
interface RecordedOutput {
  /** The text the terminal holds, mirrored for the terminal specs. */
  bufferText: string;
  /** The daemon has no recording for this terminal, or the recording is empty. */
  noRecording: boolean;
  /** Why the recording could not be read, other than there being none. */
  historyError: string | null;
}

/**
 * Write the agent terminal's whole recording into `terminalRef` once the emulator has `opened`, chunk
 * by chunk up to the end the daemon reports with `atEnd`. A stopped session has no live stream to
 * anchor on, so the fill runs to the recording's end.
 */
function useRecordedOutput(
  terminalRef: React.RefObject<TerminalViewHandle | null>,
  opened: boolean,
  terminalClient: TerminalClient | null,
  sessionId: string,
  sessionToken: string,
): RecordedOutput {
  const [bufferText, setBufferText] = useState("");
  const [noRecording, setNoRecording] = useState(false);
  const [historyError, setHistoryError] = useState<string | null>(null);

  useEffect(() => {
    if (!opened || terminalClient === null) return;
    let stale = false;
    const fetchChunk = createForwardHistoryFetcher(terminalClient, {
      sessionToken,
      sessionId,
      terminalId: AGENT_TERMINAL_ID,
    });
    const loader = new TerminalHistoryForwardLoader(null);
    // The read waiting on the latest write's parse; one is enough, since it reads the whole buffer.
    let parseWatch: { dispose(): void } | null = null;
    void (async () => {
      let wrote = false;
      try {
        while (!loader.done) {
          const chunk = await loader.loadNext(fetchChunk);
          if (stale) return;
          if (chunk === null) break;
          if (chunk.data.length > 0) {
            const terminal = terminalRef.current;
            terminal?.write(chunk.data);
            wrote = true;
            // The terminal parses a write after it returns: read the text once it has.
            parseWatch?.dispose();
            parseWatch =
              terminal?.onWriteParsed?.(() => {
                parseWatch?.dispose();
                parseWatch = null;
                if (!stale) setBufferText(terminal.getBufferText?.() ?? "");
              }) ?? null;
          }
        }
        if (!wrote) setNoRecording(true);
      } catch (err) {
        if (stale) return;
        // `NOT_FOUND` is the daemon's word that there is no recording for this terminal. Any other
        // failure is shown as what it is, not as an empty recording.
        if (ConnectError.from(err).code === Code.NotFound) setNoRecording(true);
        else setHistoryError(rpcFailureText(err));
      }
    })();
    return () => {
      stale = true;
      parseWatch?.dispose();
    };
  }, [terminalRef, opened, terminalClient, sessionId, sessionToken]);

  return { bufferText, noRecording, historyError };
}

/** The toast's Resume: busy while it runs, the steps it reports, and the rejection's text once it fails. */
function useResumeAction(onResume: (onProgress?: ResumeProgressListener) => Promise<void>) {
  const [resuming, setResuming] = useState(false);
  const [resumeError, setResumeError] = useState<string | null>(null);
  const [progress, setProgress] = useState(NO_RESUME_PROGRESS);

  const resume = async () => {
    setResuming(true);
    setResumeError(null);
    setProgress(NO_RESUME_PROGRESS);
    try {
      await onResume((event) => {
        setProgress((current) => resumeProgressAfter(current, event, Date.now()));
      });
    } catch (err) {
      // The step that was under way is the one the stream stopped at; the toast keeps the list.
      setResumeError(rpcFailureText(err));
    } finally {
      setResuming(false);
    }
  };

  return { resume, resuming, resumeError, progress };
}

export function DormantAgentTerminal({
  sessionId,
  sessionToken,
  terminalClient = null,
  onResume,
  reactivation = null,
  onRetryReactivation,
}: DormantAgentTerminalProps): React.ReactElement {
  const terminalRef = useRef<TerminalViewHandle>(null);
  // A touch device keeps the keyboard down over a view that takes no input, as the live terminal
  // does while its keyboard is closed. A pointer device may focus it, so a click lands in it.
  const isMobile = useIsMobile();
  // The emulator takes writes only once it has opened, so the recording is read from then on.
  const [opened, setOpened] = useState(false);
  const { bufferText, noRecording, historyError } = useRecordedOutput(
    terminalRef,
    opened,
    terminalClient,
    sessionId,
    sessionToken,
  );
  const { resume, resuming, resumeError, progress } = useResumeAction(onResume);
  // The selection's own reactivation owns the toast while it runs — or while it waits for its
  // Retry — and the explicit Resume keeps the toast otherwise (`#live-truth` 5/5).
  const reactivating = reactivation !== null;
  const toastMessage = reactivating ? reactivation.message : "This session is not running";
  const toastAction = reactivating
    ? reactivation.error !== null
      ? // The reactivation failed: the toast's action starts it again.
        { label: "Retry", onClick: () => onRetryReactivation?.(), busy: reactivation.running }
      : // Nothing to press while it runs: cancelling it is the next selection's act.
        undefined
    : { label: "Resume", onClick: () => void resume(), busy: resuming };
  const toastError = reactivating ? reactivation.error : resumeError;
  const toastProgress =
    (reactivating ? reactivation.progress : progress).steps.length > 0 ? (
      <ResumeProgressList
        progress={reactivating ? reactivation.progress : progress}
        nowMs={Date.now()}
      />
    ) : null;

  return (
    <div
      data-testid="dormant-agent-terminal"
      data-color-scheme="history"
      className="relative flex-1 min-h-0 w-full overflow-hidden"
    >
      <div className="absolute inset-0" style={{ filter: HISTORY_FILTER }}>
        <TerminalView
          ref={terminalRef}
          theme={HISTORY_THEME}
          scrollback={RECORDING_SCROLLBACK}
          testId="terminal-dormant"
          containerMinHeightPx={0}
          preventFocusOnTap={isMobile}
          onReady={() => setOpened(true)}
        />
      </div>
      {/* The text the terminal holds, read by the terminal specs as `TerminalSession` exposes its own. */}
      <div data-testid="terminal-buffer-text" style={{ display: "none" }} aria-hidden>
        {bufferText}
      </div>
      {noRecording && (
        <div
          data-testid="dormant-agent-terminal-empty"
          className="absolute inset-0 flex items-center justify-center p-4 text-center text-sm text-muted-foreground"
        >
          No recorded output
        </div>
      )}
      <Toast testId="dormant-agent-toast" message={toastMessage} action={toastAction} error={toastError} progress={toastProgress} />
      <InlineError
        testId="dormant-agent-terminal-error"
        message={terminalClient === null ? NO_TERMINAL_CLIENT : historyError}
        className="absolute inset-x-3 bottom-3 text-center"
      />
    </div>
  );
}
