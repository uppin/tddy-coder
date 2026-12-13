import { useEffect, useRef, useState } from "react";
import { TerminalHistoryForwardLoader } from "tddy-client-web";
import { feedSupportsHistory } from "tddy-client-web/connections/terminal";
import { PAGE_SCROLLBACK, type TerminalModel } from "../model/terminalModelStore";
import type { TerminalViewHandle } from "../terminal/types";
import type { PersistedTerminalViewport } from "../lib/terminalViewportPersistence";
import { dHistory, decModeChanges, traceModes, tuiOwnsNavigation } from "./sessionDiagnostics";

/**
 * The history double buffer: two terminals share one rect and `view` decides which is foreground.
 * Owns the forward fill of the older-history page terminal and which affordances are offered.
 *
 * The page terminal is the model's: a fill writes into it with or without a view mounted, and a
 * view that comes back after an eviction finds the filled page exactly as it left it (the model
 * records that it was filled). The anchor the fill chains from is the model's too — it was captured
 * from the feed, which the model subscribes to.
 *
 * It also restores the viewport a previous page lifetime persisted (`sessionStorage`, see
 * `lib/terminalViewportPersistence.ts`): on the (re)open a view observes, a viewer who was
 * following the tip stays on live (nothing is fetched), and a scrolled-up viewer gets the forward
 * fill run for them and lands in the history page at the remembered distance. A fill that fails
 * leaves them on live with the affordance — never a blank page.
 */
export function useHistoryDoubleBuffer({
  model,
  refreshMirrors,
  restoreViewport,
}: {
  model: TerminalModel;
  refreshMirrors: () => void;
  /** The persisted viewport to restore on a (re)open, or null when this view must not restore one. */
  restoreViewport: PersistedTerminalViewport | null;
}) {
  const loaderRef = useRef<TerminalHistoryForwardLoader | null>(null);
  const [anchor, setAnchor] = useState(model.anchor);
  const fillingRef = useRef(false);
  const [view, setView] = useState<"live" | "page">("live");
  const [loading, setLoading] = useState(false);
  const [filled, setFilled] = useState(model.pageFilled);
  // The (re)opens this view's lifetime has observed: a model born with the view opens with its
  // first replay frame; a kept model's re-open swaps the feed under the mounted view. Each tick
  // is one chance to restore the persisted viewport.
  const [reopenTick, setReopenTick] = useState(0);
  // Whether the model had received no frame when this hook mounted — a model born with this view
  // (a reload's fresh model). Its first replay frame is then the open to restore from.
  const modelWasFreshRef = useRef(!model.receivedFirstFrame);
  // The feed the last observed frame came from: a change is a re-open of a kept model.
  const knownFeedRef = useRef(model.feed);
  // True while a restore the target asked for has not settled: the view holds its persistence
  // writes meanwhile, so a programmatic scroll of the opening stream cannot overwrite the
  // remembered position a failed attempt should leave for the next one.
  const [restorePending, setRestorePending] = useState(
    () =>
      restoreViewport !== null &&
      (restoreViewport.pane === "page" || restoreViewport.linesFromEnd > 0),
  );
  // Whether the live terminal's program owns navigation (see `tuiOwnsNavigation`) — re-read after
  // every chunk that switches a mode, since the engine holds the state and does not report changes.
  const [liveTuiOwnsNavigation, setLiveTuiOwnsNavigation] = useState(false);
  // The terminal parses written data after `write` returns, so the modes a chunk switches are read
  // when the parse lands: a listener per terminal re-reads them after every parse.
  const modeWatchRef = useRef<{ term: TerminalViewHandle; subscription: { dispose(): void } } | null>(null);
  const noteLiveModeSwitches = (term: TerminalViewHandle, data: Uint8Array) => {
    const modes = decModeChanges(data);
    if (modes.length === 0) return;
    if (modeWatchRef.current?.term !== term) {
      modeWatchRef.current?.subscription.dispose();
      const subscription = term.onWriteParsed?.(() => setLiveTuiOwnsNavigation(tuiOwnsNavigation(term)));
      modeWatchRef.current = subscription ? { term, subscription } : null;
    }
    traceModes(term, modes);
    setLiveTuiOwnsNavigation(tuiOwnsNavigation(term));
  };
  useEffect(
    () => () => {
      modeWatchRef.current?.subscription.dispose();
      modeWatchRef.current = null;
    },
    [],
  );

  // The anchor arrives with the feed's frames, which the model consumes: mirror it into state so
  // the affordances re-render the moment it is captured. The same frames mark the (re)opens a
  // restore can ride on.
  useEffect(
    () =>
      model.onFrame((frame) => {
        const a = model.anchor;
        setAnchor((prev) => (prev === a ? prev : a));
        const rewired = model.feed !== knownFeedRef.current;
        if (rewired) knownFeedRef.current = model.feed;
        // A replay frame (an offset past zero) is an open's snapshot. For a model born with this
        // view (a reload) the first of them is the open; for a kept model each feed swap is a
        // re-open. Prologue frames carry no offset and open nothing.
        if (frame.endOffset > 0n && (rewired || modelWasFreshRef.current)) {
          modelWasFreshRef.current = false;
          setReopenTick((tick) => tick + 1);
        }
      }),
    [model],
  );

  // Whether this terminal can page back at all — the feed's answer, not the transport's. This is
  // the whole of what gives a LiveKit-carried session scrollback: the same question, asked of the
  // connection rather than of the component that happened to be rendering.
  const canScrollBack = feedSupportsHistory(model.feed);
  const historyRef = useRef(model.feed.history);
  historyRef.current = model.feed.history;

  /** Land the page viewport `linesFromEnd` above its newest end (`0` = the bottom). */
  const landPageViewport = (linesFromEnd: number) => {
    model.page.scrollToBottom();
    if (linesFromEnd > 0) {
      model.page.scrollToLine(Math.max(0, model.page.scrollbackLength() - linesFromEnd));
    }
  };

  /**
   * Forward-fill the older-history page and swap it to the foreground, landing `linesFromEnd`
   * lines above its newest end (`0` = its bottom, the affordance's landing).
   */
  const startForwardFill = async (linesFromEnd = 0) => {
    if (fillingRef.current || filled) return;
    const fetcher = historyRef.current;
    if (!fetcher) return;
    const a = model.anchor;
    // `a.atOldest` (captured from the initial replay frame) gates the fill: if the ring was already
    // at its oldest at open time, there is no older history to load.
    if (a?.atOldest) return;
    // The forward-fill upper bound is the CURRENT live tip (`model.offset`), NOT the stale anchor
    // `endOffset`: the capture ring may have evicted the original tip, in which case
    // `replay_from(0, anchor)` is an empty range and the page would swap to blank. Bounding by the
    // current tip yields `[start_offset, tip]` — the full retained history at fill time.
    //
    // `null` where no anchor was ever captured: no frame has reported an offset past zero. There
    // the fill runs to the capture tip and ends on the chunk's own `atEnd` — see
    // `TerminalHistoryForwardLoader`.
    const untilOffset = a === null ? null : model.offset;
    if (untilOffset !== null && untilOffset <= 0n) return;
    fillingRef.current = true;
    setLoading(true);
    if (loaderRef.current === null) {
      loaderRef.current = new TerminalHistoryForwardLoader(untilOffset, a?.atOldest ?? false, PAGE_SCROLLBACK);
    }
    const loader = loaderRef.current;
    let wroteAny = false;
    let failed = false;
    try {
      while (!loader.done) {
        const chunk = await loader.loadNext(fetcher);
        if (chunk === null) break;
        if (chunk.data.length > 0) {
          wroteAny = true;
          if (linesFromEnd > 0 && loader.done) {
            // The restore's landing must measure the page's scrollback AFTER the last chunk has
            // been parsed into it — `write` returns before the parser has consumed the data, and
            // a viewport landed against a short buffer ends up closer to the tip than the
            // remembered distance. The callback is armed before the write so a write the parser
            // consumes synchronously (user input un-pends the write queue) still lands.
            const subscription = model.page.onWriteParsed(() => {
              subscription.dispose();
              landPageViewport(linesFromEnd);
              refreshMirrors();
            });
          }
          // The page engine exists from the moment the model does: the chunk is parsed whether or
          // not this terminal holds a view right now, and tapped for OSC 52 like every byte the
          // terminal takes in.
          model.writePage(chunk.data);
          dHistory(
            "forward-filled chunk startOffset=%s endOffset=%s atEnd=%o bytes=%d",
            chunk.startOffset.toString(),
            chunk.endOffset.toString(),
            chunk.atEnd,
            chunk.data.length,
          );
        }
      }
    } catch (err) {
      // A failed fetch (e.g. `getTerminalHistory` not supported for this session type, or a transport
      // error) must NOT swap to a blank page — stay on the live pane so the user keeps their terminal.
      failed = true;
      dHistory(
        "forward-fill failed (staying on live): %s",
        err instanceof Error ? err.message : String(err),
      );
    } finally {
      fillingRef.current = false;
      setLoading(false);
      // Only swap to the history page when the fill actually produced history. A failed fetch or an
      // empty retained range leaves the user on the live pane (the affordance stays available so the
      // fill can be retried once history is available) instead of swapping to a blank page.
      if (!failed && wroteAny) {
        model.markPageFilled();
        setFilled(true);
        // Swap the page terminal to the foreground and land at its bottom (newest pre-anchor line).
        // Synchronous (not rAF-deferred) so a subsequent programmatic scroll can't race with a pending
        // landing scroll and get clobbered back to the bottom. A restore's landing re-lands at the
        // remembered distance once the last chunk has parsed.
        setView("page");
        landPageViewport(linesFromEnd);
      }
      // The restore attempt has settled — the remembered position is realized (the landing's own
      // scroll re-persists it) or the attempt failed and the remembered position stays stored.
      setRestorePending(false);
      refreshMirrors();
    }
  };

  // Swap back to the live terminal (instant — it has been streaming underneath, so it is current).
  const backToLive = () => {
    setView("live");
  };

  // Swap to the history page terminal instantly (no re-fetch) once it has already been filled.
  const viewHistory = () => {
    if (!filled) return;
    setView("page");
    model.page.scrollToBottom();
  };

  // The restore of the persisted viewport, decided ONCE per observed (re)open and once at mount
  // when the open's anchor is already in. A viewer following the tip stays on live (nothing is
  // fetched); a scrolled-up viewer gets the forward fill run for them and lands in the history
  // page at the remembered distance. A kept model whose live viewport still remembers a user
  // scroll was not repainted since — the panes' ready landing restores it from the model, and the
  // persisted value stays stored for the next reload.
  const restoredForTickRef = useRef(-1);
  useEffect(() => {
    if (restoreViewport === null || !restorePending) return;
    if (restoredForTickRef.current === reopenTick) return;
    if (anchor === null && reopenTick === 0) return;
    restoredForTickRef.current = reopenTick;
    const followingTheTip = restoreViewport.pane === "live" && restoreViewport.linesFromEnd === 0;
    if (followingTheTip) {
      setRestorePending(false);
      return;
    }
    if (model.viewport !== "bottom") {
      setRestorePending(false);
      return;
    }
    if (filled) {
      // The page already holds its fill (a re-open of a stream whose history was fetched before):
      // land in it at the remembered distance without a fetch.
      setView("page");
      landPageViewport(restoreViewport.linesFromEnd);
      refreshMirrors();
      setRestorePending(false);
      return;
    }
    if (!canScrollBack || anchor === null || anchor.atOldest) {
      // Nothing to fill from — an open that reported no history, or a feed that cannot serve any:
      // stay live; the affordance (when it can appear) remains for a later retry.
      setRestorePending(false);
      return;
    }
    void startForwardFill(restoreViewport.linesFromEnd);
    // The restore decides once per (re)open on the state above; the fill and the landing close
    // over refs and the model and conclude `restorePending` themselves.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [anchor, reopenTick, filled, canScrollBack, restoreViewport, restorePending]);

  // The "Load earlier output" affordance is shown on the live pane before the first fill (older
  // history can be served and is not yet loaded). After the first fill, the live pane shows a
  // "View history" affordance instead (instant swap, no fetch). The anchor only ever *withdraws*
  // the offer — a wire that states `atOldest` has nothing older — because a wire that states no
  // anchor at all is not a wire without history; it is one whose history the connection fetches
  // from somewhere else. Neither is offered while a full-screen TUI owns navigation: it scrolls its
  // own output, and its alternate-screen repaints never become scrollback, so the history replay
  // would hold frames rather than a transcript. "Back to live" is never withheld.
  const historyOffered = canScrollBack && !liveTuiOwnsNavigation;
  const loadEarlierVisible = historyOffered && !anchor?.atOldest && !filled && !loading;
  const viewHistoryVisible = historyOffered && filled && view === "live";
  const backToLiveVisible = view === "page";

  return {
    canScrollBack,
    view,
    loading,
    filled,
    /** True while a persisted-viewport restore has not settled; the view holds its persistence writes. */
    restorePending,
    noteLiveModeSwitches,
    startForwardFill,
    backToLive,
    viewHistory,
    loadEarlierVisible,
    viewHistoryVisible,
    backToLiveVisible,
  };
}
