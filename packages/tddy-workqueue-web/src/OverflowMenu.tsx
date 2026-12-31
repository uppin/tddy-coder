import type React from "react";
import { MoreHorizontal } from "lucide-react";
import { HoverPopover } from "./HoverPopover";

/**
 * A "⋯" menu: the occasional actions of a row or of the queue, kept off the surface until asked for.
 * Opens like a tooltip — on hover with a mouse, pinned by a tap or click — and closes on an outside
 * press or Escape (see {@link HoverPopover}).
 */
export function OverflowMenu({
  testId,
  label,
  children,
}: {
  testId: string;
  label: string;
  children: React.ReactNode;
}): React.ReactElement {
  return (
    <HoverPopover
      triggerTestId={testId}
      triggerLabel={label}
      triggerClassName="flex h-6 w-6 flex-shrink-0 items-center justify-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground data-[state=open]:bg-muted"
      contentTestId={`${testId}-content`}
      contentClassName="flex flex-col gap-0.5"
      align="end"
      trigger={<MoreHorizontal className="h-4 w-4" aria-hidden />}
    >
      {children}
    </HoverPopover>
  );
}

/** One action in an {@link OverflowMenu}. */
export function OverflowMenuItem({
  icon,
  children,
  ...button
}: React.ButtonHTMLAttributes<HTMLButtonElement> & { icon?: React.ReactNode }): React.ReactElement {
  return (
    <button
      type="button"
      {...button}
      className="flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-xs hover:bg-muted disabled:opacity-50"
    >
      {icon}
      {children}
    </button>
  );
}
