import type { ReactNode } from "react";

export interface SegmentOption<T extends string> {
  value: T;
  label: string;
  icon?: ReactNode | undefined;
}

interface SegmentedControlProps<T extends string> {
  options: Array<SegmentOption<T>>;
  value: T;
  onChange: (value: T) => void;
  ariaLabel: string;
  size?: "sm" | "md" | undefined;
  className?: string | undefined;
}

export function SegmentedControl<T extends string>({
  options,
  value,
  onChange,
  ariaLabel,
  size = "md",
  className = "",
}: SegmentedControlProps<T>) {
  return (
    <div
      role="radiogroup"
      aria-label={ariaLabel}
      className={`inline-flex items-center p-[2px] rounded-[var(--radius-sm)] bg-surface-muted border border-border-subtle ${className}`}
    >
      {options.map((opt) => {
        const active = opt.value === value;
        return (
          <button
            key={opt.value}
            type="button"
            role="radio"
            aria-checked={active}
            onClick={() => onChange(opt.value)}
            className={`inline-flex items-center justify-center gap-1.5 rounded-[6px] font-medium whitespace-nowrap cursor-pointer transition-all duration-140 ${
              size === "sm" ? "h-6 px-2 text-[12px]" : "h-7 px-3 text-[12px]"
            } ${
              active
                ? "bg-surface text-fg-primary shadow-segment"
                : "text-fg-secondary hover:text-fg-primary"
            }`}
          >
            {opt.icon}
            {opt.label}
          </button>
        );
      })}
    </div>
  );
}
