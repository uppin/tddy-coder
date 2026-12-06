import { Loader2 } from "lucide-react";
import { Button } from "tddy-ui-web";

export interface ResumeButtonProps {
  /** The button's `data-testid` — each surface names its own (`sessions-main-resume-<id>`,
   *  `sessions-inspector-resume-<id>`). */
  testId: string;
  /** Whether a resume attempt is running: the button spins and cannot be clicked again. */
  resuming: boolean;
  onResume: () => void;
  variant?: "ghost" | "default";
  className?: string;
  title?: string;
}

/**
 * The session "Resume" button (n59 point 5): spins and is disabled while a resume attempt runs,
 * so a resume in flight is visible at every surface that offers it instead of a click that
 * seems to do nothing.
 */
export function ResumeButton({
  testId,
  resuming,
  onResume,
  variant = "default",
  className,
  title,
}: ResumeButtonProps) {
  return (
    <Button
      data-testid={testId}
      data-resuming={resuming ? "true" : undefined}
      disabled={resuming}
      size="sm"
      variant={variant}
      className={className}
      title={title}
      onClick={onResume}
    >
      {resuming && <Loader2 className="mr-1 h-3 w-3 animate-spin" aria-hidden />}
      Resume
    </Button>
  );
}
