import type { HTMLAttributes, ReactNode } from "react";

interface GlassPillProps extends HTMLAttributes<HTMLDivElement> {
  children: ReactNode;
  className?: string | undefined;
}

export function GlassPill({
  children,
  className = "",
  ...rest
}: GlassPillProps) {
  return (
    <div
      className={`glass-pill h-[var(--toolbar-height)] rounded-[var(--radius-full)] inline-flex items-center ${className}`}
      {...rest}
    >
      {children}
    </div>
  );
}
