import React, { useEffect, useRef, useState } from "react";
import { Popover, PopoverContent, PopoverTrigger } from "tddy-ui-web";

/** How long the pointer may be between the trigger and the content before a hover-opened popover closes. */
const HOVER_CLOSE_DELAY_MS = 150;

export interface HoverPopoverProps {
  /** The trigger's own content — it is rendered inside a `<button>`. */
  trigger: React.ReactNode;
  triggerTestId: string;
  triggerLabel: string;
  triggerClassName?: string;
  contentTestId: string;
  contentClassName?: string;
  align?: "start" | "center" | "end";
  children: React.ReactNode;
}

/**
 * A popover that reads like a tooltip on a desktop and like a sheet on a phone: a mouse hovering the
 * trigger opens it, and leaving both the trigger and the content closes it; a tap or click opens it
 * pinned, until a second tap, an outside tap or Escape. The content may hold controls — that is why
 * it is a popover, not a tooltip.
 */
export function HoverPopover({
  trigger,
  triggerTestId,
  triggerLabel,
  triggerClassName,
  contentTestId,
  contentClassName,
  align = "start",
  children,
}: HoverPopoverProps): React.ReactElement {
  const [open, setOpen] = useState(false);
  const [pinned, setPinned] = useState(false);
  const closeTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const cancelClose = () => {
    if (closeTimer.current) clearTimeout(closeTimer.current);
    closeTimer.current = null;
  };
  const hoverIn = (event: React.PointerEvent) => {
    if (event.pointerType !== "mouse") return;
    cancelClose();
    setOpen(true);
  };
  const hoverOut = (event: React.PointerEvent) => {
    if (event.pointerType !== "mouse" || pinned) return;
    cancelClose();
    closeTimer.current = setTimeout(() => setOpen(false), HOVER_CLOSE_DELAY_MS);
  };
  useEffect(() => cancelClose, []);

  return (
    <Popover
      open={open}
      onOpenChange={(next) => {
        // Radix asks to close on an outside press or Escape; opening is ours (hover, tap).
        if (!next) {
          cancelClose();
          setOpen(false);
          setPinned(false);
        }
      }}
    >
      <PopoverTrigger asChild>
        <button
          type="button"
          data-testid={triggerTestId}
          aria-label={triggerLabel}
          title={triggerLabel}
          className={triggerClassName}
          onPointerEnter={hoverIn}
          onPointerLeave={hoverOut}
          onClick={(event) => {
            // Radix would toggle; a hover-opened popover is pinned by the click instead of closed.
            event.preventDefault();
            cancelClose();
            if (open && pinned) {
              setOpen(false);
              setPinned(false);
            } else {
              setOpen(true);
              setPinned(true);
            }
          }}
        >
          {trigger}
        </button>
      </PopoverTrigger>
      <PopoverContent
        data-testid={contentTestId}
        align={align}
        side="bottom"
        collisionPadding={8}
        onPointerEnter={hoverIn}
        onPointerLeave={hoverOut}
        onOpenAutoFocus={(event) => event.preventDefault()}
        className={`max-h-[70svh] w-[min(24rem,calc(100vw-16px))] overflow-y-auto p-1 ${contentClassName ?? ""}`}
      >
        {children}
      </PopoverContent>
    </Popover>
  );
}
