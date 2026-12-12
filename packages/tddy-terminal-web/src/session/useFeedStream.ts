import { useEffect, useRef, useState, type MutableRefObject, type RefObject } from "react";
import type { TerminalModel } from "../model/terminalModelStore";
import type { ByteDelta } from "../lib/byteDelta";
import type { TerminalViewHandle } from "../terminal/types";
import { dTerm, hexPreview } from "./sessionDiagnostics";

export interface FeedStreamInput {
  /** The terminal's model, which subscribes to the feed and parses every frame into its engines. */
  model: TerminalModel;
  debugMode: boolean;
  showBufferTextForTest: boolean;
  onOffsetUpdate: ((offset: bigint) => void) | undefined;
  onBytesRef: MutableRefObject<((delta: ByteDelta) => void) | undefined>;
  termRef: RefObject<TerminalViewHandle | null>;
  termReadyRef: MutableRefObject<boolean>;
  streamedTextRef: MutableRefObject<string>;
  setStreamedByteCount: (update: (count: number) => number) => void;
  noteLiveModeSwitches: (term: TerminalViewHandle, data: Uint8Array) => void;
}

/**
 * The view's side of the feed the model subscribes to: byte metering, the offset surfaced to the
 * parent, the debug and test probes' captures, and the live mode watching. The frames themselves
 * were parsed into the model's live engine by the time a listener here runs — with or without a
 * view mounted.
 */
export function useFeedStream({
  model,
  debugMode,
  showBufferTextForTest,
  onOffsetUpdate,
  onBytesRef,
  termRef,
  termReadyRef,
  streamedTextRef,
  setStreamedByteCount,
  noteLiveModeSwitches,
}: FeedStreamInput) {
  const [firstOutputReceived, setFirstOutputReceived] = useState(model.receivedFirstFrame);
  const [rpcReceivedCount, setRpcReceivedCount] = useState(0);
  const [rpcReceivedSample, setRpcReceivedSample] = useState("");
  const onOffsetUpdateRef = useRef(onOffsetUpdate);
  onOffsetUpdateRef.current = onOffsetUpdate;
  const noteModesRef = useRef(noteLiveModeSwitches);
  noteModesRef.current = noteLiveModeSwitches;

  useEffect(() => {
    let received = 0;
    const decoder = new TextDecoder();
    return model.onFrame((frame) => {
      const data = frame.data;
      received += 1;
      onBytesRef.current?.({ bytesIn: data.length });
      if (received === 1) setFirstOutputReceived(true);
      // The cumulative output offset the model has accounted this frame into, surfaced to the
      // parent (see `TerminalSession.onOffsetUpdate`).
      onOffsetUpdateRef.current?.(model.offset);

      if (debugMode) {
        setRpcReceivedCount(received);
        setRpcReceivedSample(decoder.decode(data.slice(0, 200)));
        return;
      }
      if (showBufferTextForTest) {
        streamedTextRef.current += decoder.decode(data);
        setStreamedByteCount((count) => count + data.length);
      }
      if (dTerm.enabled) {
        dTerm("recv %d bytes ready=%o %s", data.length, termReadyRef.current, hexPreview(data));
      }
      const term = termRef.current;
      if (term && termReadyRef.current) {
        noteModesRef.current(term, data);
      }
    });
  }, [model, debugMode, showBufferTextForTest]);

  return { firstOutputReceived, rpcReceivedCount, rpcReceivedSample };
}

/**
 * The far end going away: the feed settled its `ended`. Input stops going out (there is nothing
 * reading it) and the pane says so, rather than looking interactive over a dead PTY.
 *
 * The model watches the feed, so the end is recorded even while this terminal has no view — a view
 * mounted later shows the ended state at once, and the owner is told then.
 */
export function useSessionEnded(
  model: TerminalModel,
  onRemoteSessionEnded: (() => void) | undefined,
) {
  const [sessionEnded, setSessionEnded] = useState(model.ended);
  const sessionEndedRef = useRef(model.ended);
  sessionEndedRef.current = sessionEnded;
  const onRemoteSessionEndedRef = useRef(onRemoteSessionEnded);
  onRemoteSessionEndedRef.current = onRemoteSessionEnded;

  useEffect(() => {
    const settle = () => {
      sessionEndedRef.current = true;
      setSessionEnded(true);
      onRemoteSessionEndedRef.current?.();
    };
    if (model.ended) {
      settle();
      return;
    }
    return model.onEnded(settle);
  }, [model]);

  return { sessionEnded, sessionEndedRef };
}
