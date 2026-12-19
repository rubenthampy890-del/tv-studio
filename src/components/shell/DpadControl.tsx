import {
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  ChevronUp,
} from "lucide-react";

export type DpadDirection = "up" | "down" | "left" | "right" | "ok";

interface DpadControlProps {
  onPress: (direction: DpadDirection) => void;
  disabled?: boolean | undefined;
}

export function DpadControl({ onPress, disabled = false }: DpadControlProps) {
  return (
    <div
      className="dpad-disc relative w-[164px] h-[164px] rounded-full mx-auto select-none"
      role="group"
      aria-label="Directional pad"
    >
      <button
        type="button"
        disabled={disabled}
        onClick={() => onPress("up")}
        aria-label="Navigate Up"
        className="pressable absolute top-2 left-1/2 -translate-x-1/2 w-12 h-10 rounded-full inline-flex items-center justify-center text-fg-secondary hover:text-fg-primary cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
      >
        <ChevronUp className="w-5 h-5" strokeWidth={2} />
      </button>

      <button
        type="button"
        disabled={disabled}
        onClick={() => onPress("down")}
        aria-label="Navigate Down"
        className="pressable absolute bottom-2 left-1/2 -translate-x-1/2 w-12 h-10 rounded-full inline-flex items-center justify-center text-fg-secondary hover:text-fg-primary cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
      >
        <ChevronDown className="w-5 h-5" strokeWidth={2} />
      </button>

      <button
        type="button"
        disabled={disabled}
        onClick={() => onPress("left")}
        aria-label="Navigate Left"
        className="pressable absolute left-2 top-1/2 -translate-y-1/2 w-10 h-12 rounded-full inline-flex items-center justify-center text-fg-secondary hover:text-fg-primary cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
      >
        <ChevronLeft className="w-5 h-5" strokeWidth={2} />
      </button>

      <button
        type="button"
        disabled={disabled}
        onClick={() => onPress("right")}
        aria-label="Navigate Right"
        className="pressable absolute right-2 top-1/2 -translate-y-1/2 w-10 h-12 rounded-full inline-flex items-center justify-center text-fg-secondary hover:text-fg-primary cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
      >
        <ChevronRight className="w-5 h-5" strokeWidth={2} />
      </button>

      <button
        type="button"
        disabled={disabled}
        onClick={() => onPress("ok")}
        aria-label="Select OK"
        className="dpad-ok pressable absolute top-1/2 left-1/2 -translate-x-1/2 -translate-y-1/2 w-[62px] h-[62px] rounded-full inline-flex items-center justify-center text-[13px] font-semibold tracking-tight text-fg-primary cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
      >
        OK
      </button>
    </div>
  );
}
