import { useEffect, useRef, useState } from "react";
import {
  Check,
  ChevronsUpDown,
  Plus,
  Tv,
  Wifi,
} from "lucide-react";
import { useDevice } from "../../hooks/useDevice.tsx";
import { useToast } from "../../hooks/useToast.tsx";
import {
  formatDeviceLabel,
  formatEndpoint,
} from "../../lib/format.ts";
import { normalizeIpcError } from "../../lib/ipc.ts";

interface DeviceSwitcherProps {
  compact?: boolean | undefined;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onGoToDiscovery: () => void;
  onConnected: () => void;
}

export function DeviceSwitcher({
  compact = false,
  open,
  onOpenChange,
  onGoToDiscovery,
  onConnected,
}: DeviceSwitcherProps) {
  const {
    activeDevice,
    savedDevices,
    discoveredDevices,
    liveDevices,
    reconnectSaved,
    switchActive,
  } = useDevice();
  const { pushToast } = useToast();
  const containerRef = useRef<HTMLDivElement>(null);
  const [busyId, setBusyId] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: MouseEvent) => {
      if (
        containerRef.current &&
        !containerRef.current.contains(e.target as Node)
      ) {
        onOpenChange(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        onOpenChange(false);
      }
    };
    document.addEventListener("mousedown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("mousedown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open, onOpenChange]);

  const activeSaved = activeDevice
    ? savedDevices.find(
        (d) =>
          activeDevice.host === d.host &&
          (activeDevice.port ?? 5555) === d.port
      )
    : undefined;

  const displayName = activeDevice
    ? activeSaved?.nickname ||
      formatDeviceLabel(activeDevice.model, activeDevice.host ?? activeDevice.serial)
    : "No TV Connected";

  const displayMeta = activeDevice
    ? formatEndpoint(activeDevice.host, activeDevice.port, activeDevice.serial)
    : "Click to pair or connect";

  const statusDotClass = !activeDevice
    ? "bg-fg-tertiary"
    : activeDevice.state === "device"
      ? "bg-safe-dot"
      : activeDevice.state === "unauthorized" ||
          activeDevice.state === "connecting" ||
          activeDevice.state === "authorizing"
        ? "bg-caution-dot"
        : "bg-protected-dot";

  const handleSelectSaved = async (id: string, label: string) => {
    setBusyId(id);
    try {
      const target = savedDevices.find((d) => d.id === id);
      const alreadyLive = target
        ? liveDevices.find(
            (l) =>
              l.state === "device" &&
              l.host === target.host &&
              (l.port ?? 5555) === target.port
          )
        : undefined;

      if (alreadyLive) {
        await switchActive(alreadyLive.serial);
      } else {
        const res = await reconnectSaved(id);
        if (res.state === "unauthorized") {
          pushToast({
            tone: "warning",
            title: "Approval needed on TV",
            message: "Accept the debugging prompt on your TV screen.",
          });
          onOpenChange(false);
          onGoToDiscovery();
          return;
        }
      }
      pushToast({ tone: "success", title: `Connected to ${label}` });
      onOpenChange(false);
      onConnected();
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: `Could not connect to ${label}`,
        message: norm.message,
      });
    } finally {
      setBusyId(null);
    }
  };

  return (
    <div ref={containerRef} className="relative">
      <button
        type="button"
        onClick={() => onOpenChange(!open)}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-label={`Active TV: ${displayName}. Open TV switcher.`}
        title={compact ? `${displayName} (${displayMeta})` : undefined}
        className={`pressable w-full flex items-center rounded-[var(--radius-md)] bg-control-solid border border-control-border hover:border-border-strong shadow-segment cursor-pointer ${
          compact ? "justify-center h-10 px-0" : "gap-2.5 px-2.5 py-2 text-left"
        }`}
      >
        <div className="relative shrink-0 w-7 h-7 rounded-[7px] bg-surface-muted flex items-center justify-center text-fg-primary">
          <Tv className="w-4 h-4" strokeWidth={1.75} aria-hidden="true" />
          <span
            className={`absolute -bottom-0.5 -right-0.5 w-2 h-2 rounded-full ring-2 ring-surface ${statusDotClass}`}
            aria-hidden="true"
          />
        </div>
        {!compact && (
          <>
            <div className="min-w-0 flex-1">
              <div className="text-[13px] font-semibold leading-tight text-fg-primary truncate">
                {displayName}
              </div>
              <div className="mt-0.5 text-[11px] font-mono leading-tight text-fg-tertiary truncate tabular">
                {displayMeta}
              </div>
            </div>
            <ChevronsUpDown
              className="w-3.5 h-3.5 shrink-0 text-fg-tertiary"
              strokeWidth={1.75}
              aria-hidden="true"
            />
          </>
        )}
      </button>

      {open && (
        <div
          role="menu"
          className="liquid-glass absolute left-0 top-full mt-2 w-[248px] z-[var(--z-popover)] rounded-[var(--radius-lg)] p-1.5 animate-scale-in"
          style={{ boxShadow: "var(--shadow-glass-rim), var(--shadow-modal)" }}
        >
          {savedDevices.length > 0 && (
            <div className="mb-1">
              <div className="px-2.5 pt-1.5 pb-1 text-[11px] font-medium text-fg-tertiary tracking-wide uppercase">
                Saved TVs
              </div>
              {savedDevices.map((dev) => {
                const isActive =
                  activeDevice?.host === dev.host &&
                  (activeDevice.port ?? 5555) === dev.port;
                const isBusy = busyId === dev.id;
                return (
                  <button
                    key={dev.id}
                    type="button"
                    role="menuitem"
                    disabled={isBusy}
                    onClick={() => void handleSelectSaved(dev.id, dev.nickname)}
                    className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-[var(--radius-sm)] hover:bg-hover text-left cursor-pointer disabled:opacity-60"
                  >
                    <span
                      className={`w-1.5 h-1.5 rounded-full shrink-0 ${
                        isActive ? "bg-safe-dot" : "bg-fg-tertiary"
                      }`}
                    />
                    <div className="min-w-0 flex-1">
                      <div className="text-[13px] font-medium text-fg-primary truncate">
                        {dev.nickname}
                      </div>
                      <div className="text-[11px] font-mono text-fg-tertiary truncate tabular">
                        {formatEndpoint(dev.host, dev.port)}
                      </div>
                    </div>
                    {isActive && (
                      <Check
                        className="w-3.5 h-3.5 text-accent shrink-0"
                        strokeWidth={2}
                      />
                    )}
                  </button>
                );
              })}
            </div>
          )}

          {discoveredDevices.length > 0 && (
            <div className="mb-1 pt-1 border-t border-border-subtle">
              <div className="px-2.5 pt-1.5 pb-1 text-[11px] font-medium text-fg-tertiary tracking-wide uppercase">
                On Wi-Fi
              </div>
              {discoveredDevices.slice(0, 3).map((dev) => (
                <button
                  key={`${dev.host}:${dev.port}`}
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    onOpenChange(false);
                    onGoToDiscovery();
                  }}
                  className="w-full flex items-center gap-2 px-2.5 py-1.5 rounded-[var(--radius-sm)] hover:bg-hover text-left cursor-pointer"
                >
                  <Wifi className="w-3.5 h-3.5 text-info-dot shrink-0" strokeWidth={1.75} />
                  <div className="min-w-0 flex-1">
                    <div className="text-[12px] font-medium text-fg-primary truncate">
                      {formatDeviceLabel(
                        dev.modelHint ?? dev.serviceName,
                        dev.host
                      )}
                    </div>
                    <div className="text-[11px] font-mono text-fg-tertiary truncate tabular">
                      {formatEndpoint(dev.host, dev.port)}
                    </div>
                  </div>
                </button>
              ))}
            </div>
          )}

          <div
            className={
              savedDevices.length > 0 || discoveredDevices.length > 0
                ? "pt-1 border-t border-border-subtle"
                : ""
            }
          >
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                onOpenChange(false);
                onGoToDiscovery();
              }}
              className="w-full flex items-center gap-2 px-2.5 py-2 rounded-[var(--radius-sm)] hover:bg-hover text-[13px] font-medium text-accent cursor-pointer"
            >
              <Plus className="w-4 h-4 shrink-0" strokeWidth={1.9} />
              Connect or Pair a TV...
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
