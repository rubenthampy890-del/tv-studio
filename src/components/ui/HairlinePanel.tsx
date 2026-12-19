import type { HTMLAttributes, ReactNode } from "react";

interface HairlinePanelProps extends HTMLAttributes<HTMLDivElement> {
  children: ReactNode;
  className?: string | undefined;
}

export function HairlinePanel({
  children,
  className = "",
  ...rest
}: HairlinePanelProps) {
  return (
    <div
      className={`bg-surface border border-border-default rounded-[var(--radius-lg)] divide-y divide-border-subtle overflow-hidden ${className}`}
      {...rest}
    >
      {children}
    </div>
  );
}

interface HairlineRowProps extends HTMLAttributes<HTMLDivElement> {
  children: ReactNode;
  interactive?: boolean | undefined;
  className?: string | undefined;
}

export function HairlineRow({
  children,
  interactive = false,
  className = "",
  ...rest
}: HairlineRowProps) {
  return (
    <div
      className={`hairline-row px-4 py-3 flex items-center justify-between gap-4 ${
        interactive ? "hover:bg-hover transition-colors duration-140" : ""
      } ${className}`}
      {...rest}
    >
      {children}
    </div>
  );
}
