import type { HTMLAttributes, ReactNode } from "react";

interface GlassPanelProps extends HTMLAttributes<HTMLDivElement> {
  children: ReactNode;
  className?: string | undefined;
}

export function GlassPanel({
  children,
  className = "",
  ...rest
}: GlassPanelProps) {
  return (
    <div
      className={`liquid-glass rounded-[var(--radius-xl)] ${className}`}
      {...rest}
    >
      {children}
    </div>
  );
}
