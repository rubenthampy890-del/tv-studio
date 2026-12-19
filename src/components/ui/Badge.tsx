import type { ReactNode } from "react";

export type BadgeTone = "safe" | "caution" | "protected" | "info" | "neutral";

interface BadgeProps {
  tone?: BadgeTone | undefined;
  dot?: boolean | undefined;
  children: ReactNode;
  className?: string | undefined;
}

const TONE_CLASSES: Record<BadgeTone, string> = {
  safe: "bg-safe-bg border-safe-border text-safe-fg",
  caution: "bg-caution-bg border-caution-border text-caution-fg",
  protected: "bg-protected-bg border-protected-border text-protected-fg",
  info: "bg-info-bg border-info-border text-info-fg",
  neutral: "bg-surface-muted border-border-default text-fg-secondary",
};

const DOT_CLASSES: Record<BadgeTone, string> = {
  safe: "bg-safe-dot",
  caution: "bg-caution-dot",
  protected: "bg-protected-dot",
  info: "bg-info-dot",
  neutral: "bg-fg-tertiary",
};

export function Badge({
  tone = "neutral",
  dot = false,
  children,
  className = "",
}: BadgeProps) {
  return (
    <span
      className={`inline-flex items-center gap-1.5 h-5 px-2 rounded-full border text-[11px] font-medium leading-none whitespace-nowrap ${TONE_CLASSES[tone]} ${className}`}
    >
      {dot && (
        <span
          className={`w-1.5 h-1.5 rounded-full shrink-0 ${DOT_CLASSES[tone]}`}
          aria-hidden="true"
        />
      )}
      {children}
    </span>
  );
}
