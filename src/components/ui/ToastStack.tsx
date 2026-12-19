import {
  AlertCircle,
  AlertTriangle,
  CheckCircle2,
  Info,
  X,
} from "lucide-react";
import { useToast, type ToastTone } from "../../hooks/useToast.tsx";

const TONE_ICON: Record<ToastTone, typeof Info> = {
  info: Info,
  success: CheckCircle2,
  warning: AlertTriangle,
  error: AlertCircle,
};

const TONE_COLOR: Record<ToastTone, string> = {
  info: "text-info-dot",
  success: "text-safe-dot",
  warning: "text-caution-dot",
  error: "text-protected-dot",
};

export function ToastStack() {
  const { toasts, dismissToast } = useToast();

  if (toasts.length === 0) return null;

  return (
    <div
      className="fixed bottom-4 right-4 z-[var(--z-toast)] flex flex-col gap-2 w-[320px] max-w-[calc(100vw-32px)] pointer-events-none"
      aria-live="polite"
    >
      {toasts.map((toast) => {
        const Icon = TONE_ICON[toast.tone];
        const isAlert = toast.tone === "error";
        return (
          <div
            key={toast.id}
            role={isAlert ? "alert" : "status"}
            className="liquid-glass pointer-events-auto rounded-[var(--radius-lg)] px-3.5 py-2.5 flex items-start gap-2.5 animate-slide-up"
          >
            <Icon
              className={`w-4 h-4 mt-0.5 shrink-0 ${TONE_COLOR[toast.tone]}`}
              strokeWidth={1.9}
              aria-hidden="true"
            />
            <div className="min-w-0 flex-1">
              <div className="text-[13px] font-medium leading-snug text-fg-primary">
                {toast.title}
              </div>
              {toast.message && (
                <div className="mt-0.5 text-[12px] leading-snug text-fg-secondary break-words">
                  {toast.message}
                </div>
              )}
              {toast.detail && (
                <div className="mt-1 text-[11px] font-mono text-fg-tertiary truncate">
                  {toast.detail}
                </div>
              )}
            </div>
            <button
              type="button"
              onClick={() => dismissToast(toast.id)}
              aria-label="Dismiss notification"
              className="shrink-0 p-1 rounded-full text-fg-tertiary hover:text-fg-primary hover:bg-hover cursor-pointer"
            >
              <X className="w-3.5 h-3.5" strokeWidth={1.75} />
            </button>
          </div>
        );
      })}
    </div>
  );
}
