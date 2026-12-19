export interface BarSegment {
  valuePercent: number;
  color: "primary" | "secondary" | "system" | "caution" | "danger";
  label?: string | undefined;
}

interface SegmentedBarProps {
  segments: BarSegment[];
  totalPercent: number;
  ariaLabel: string;
  height?: "sm" | "md" | undefined;
  className?: string | undefined;
}

const COLOR_VAR: Record<BarSegment["color"], string> = {
  primary: "var(--color-meter-primary)",
  secondary: "var(--color-meter-secondary)",
  system: "var(--color-meter-system)",
  caution: "var(--color-meter-caution)",
  danger: "var(--color-meter-danger)",
};

export function SegmentedBar({
  segments,
  totalPercent,
  ariaLabel,
  height = "md",
  className = "",
}: SegmentedBarProps) {
  const clamped = Math.max(0, Math.min(100, Math.round(totalPercent)));
  const heightClass = height === "sm" ? "h-[5px]" : "h-[8px]";

  return (
    <div
      role="progressbar"
      aria-label={ariaLabel}
      aria-valuenow={clamped}
      aria-valuemin={0}
      aria-valuemax={100}
      className={`w-full ${heightClass} rounded-full bg-meter-track overflow-hidden flex ${className}`}
    >
      {segments.map((seg, idx) => {
        const width = Math.max(0, Math.min(100, seg.valuePercent));
        if (width <= 0) return null;
        return (
          <div
            key={seg.label ?? idx}
            style={{
              width: `${width}%`,
              backgroundColor: COLOR_VAR[seg.color],
              transition: "width var(--duration-slow) var(--ease-out)",
            }}
            className="h-full shrink-0 first:rounded-l-full last:rounded-r-full"
          />
        );
      })}
    </div>
  );
}
