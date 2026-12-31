import type React from "react";
import { MoreHorizontal } from "lucide-react";
import { Popover, PopoverContent, PopoverTrigger } from "tddy-ui-web";

/**
 * A "⋯" menu: the occasional actions of a row or of the queue, kept off the surface until asked for.
 * Opens on click or tap, closes on an outside press or Escape.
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
    <Popover>
      <PopoverTrigger asChild>
        <button
          type="button"
          data-testid={testId}
          aria-label={label}
          title={label}
          className="flex h-7 w-7 flex-shrink-0 items-center justify-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground data-[state=open]:bg-muted"
        >
          <MoreHorizontal className="h-4 w-4" aria-hidden />
        </button>
      </PopoverTrigger>
      <PopoverContent
        data-testid={`${testId}-content`}
        align="end"
        collisionPadding={8}
        className="flex w-[min(18rem,calc(100vw-16px))] flex-col gap-0.5 p-1"
      >
        {children}
      </PopoverContent>
    </Popover>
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
