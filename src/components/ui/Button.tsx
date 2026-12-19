import type { ButtonHTMLAttributes, ReactNode } from "react";

export type ButtonVariant = "primary" | "solid" | "ghost" | "danger";
export type ButtonSize = "sm" | "md" | "icon";

interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: ButtonVariant | undefined;
  size?: ButtonSize | undefined;
  children: ReactNode;
}

const VARIANT_CLASSES: Record<ButtonVariant, string> = {
  primary:
    "bg-accent text-accent-on-solid hover:bg-accent-hover active:bg-accent-active border border-transparent shadow-sm",
  solid:
    "bg-control-solid text-fg-primary border border-control-border hover:border-border-strong shadow-segment",
  ghost:
    "bg-transparent text-fg-secondary hover:text-fg-primary hover:bg-hover active:bg-active border border-transparent",
  danger:
    "bg-protected-bg text-protected-fg border border-protected-border hover:brightness-95",
};

const SIZE_CLASSES: Record<ButtonSize, string> = {
  sm: "h-7 px-2.5 text-[12px] font-medium rounded-[var(--radius-sm)] gap-1.5",
  md: "h-8 px-3 text-[13px] font-medium rounded-[var(--radius-sm)] gap-1.5",
  icon: "h-7 w-7 p-0 rounded-full justify-center",
};

export function Button({
  variant = "solid",
  size = "md",
  className = "",
  type = "button",
  children,
  ...rest
}: ButtonProps) {
  return (
    <button
      type={type}
      className={`pressable inline-flex items-center justify-center whitespace-nowrap cursor-pointer select-none disabled:opacity-45 disabled:cursor-not-allowed ${VARIANT_CLASSES[variant]} ${SIZE_CLASSES[size]} ${className}`}
      {...rest}
    >
      {children}
    </button>
  );
}
