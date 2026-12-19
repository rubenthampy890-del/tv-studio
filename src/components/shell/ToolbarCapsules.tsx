import { useState } from "react";
import {
  Camera,
  Maximize2,
  Minimize2,
  Plus,
  RefreshCw,
  SlidersHorizontal,
} from "lucide-react";
import { useDevice } from "../../hooks/useDevice.tsx";
import { usePreview } from "../../hooks/usePreview.tsx";
import { useToast } from "../../hooks/useToast.tsx";
import { formatShortcut } from "../../lib/platform.ts";
import { normalizeIpcError, takeScreenshot } from "../../lib/ipc.ts";
import type { NavView } from "../../types/ipc.ts";
import { GlassPill } from "../ui/GlassPill.tsx";

const VIEW_TITLE: Record<NavView, string> = {
  live: "Live Screen",
  discovery: "Connect TV",
  system: "System & Info",
  apps: "Apps & Sideload",
  debloat: "Debloat",
  optimize: "Optimize",
  customize: "Customize",
  settings: "Settings",
};

interface ToolbarCapsulesProps {
  activeView: NavView;
  theaterMode: boolean;
  onToggleTheater: () => void;
  remoteOpen: boolean;
  onToggleRemote: () => void;
  onRefresh: () => void;
  refreshing: boolean;
  onConnectClick: () => void;
}

export function ToolbarCapsules({
  activeView,
  theaterMode,
  onToggleTheater,
  remoteOpen,
  onToggleRemote,
  onRefresh,
  refreshing,
  onConnectClick,
}: ToolbarCapsulesProps) {
  const { activeDevice, inTauri } = useDevice();
  const { previewState, activeMode, fps, paused } = usePreview();
  const { pushToast } = useToast();
  const [capturing, setCapturing] = useState(false);

  const isConnected = activeDevice?.state === "device";

  const isFallback =
    activeMode === "screencap_fallback" || previewState === "fallback";

  const statusDotClass = !inTauri
    ? "bg-info-dot"
    : isConnected
      ? paused
        ? "bg-fg-tertiary"
        : isFallback || previewState === "drm_blocked"
          ? "bg-caution-dot"
          : previewState === "error"
            ? "bg-protected-dot"
            : "bg-safe-dot"
      : activeDevice?.state === "unauthorized"
        ? "bg-caution-dot"
        : "bg-fg-tertiary";

  const statusLabel = !inTauri
    ? "UI Preview"
    : isConnected
      ? activeView === "live"
        ? paused
          ? "Paused"
          : isFallback
            ? fps !== null
              ? `Fallback (PNG) · ${fps.toFixed(1)} fps`
              : "Fallback (PNG)"
            : previewState === "starting"
              ? "Starting preview…"
              : fps !== null
                ? `Live · ${Math.round(fps)} fps`
                : activeDevice.mode === "wireless_tls"
                  ? "Connected · Encrypted"
                  : "Connected · TCP :5555"
        : activeDevice.mode === "wireless_tls"
          ? "Connected · Encrypted"
          : "Connected · TCP :5555"
      : activeDevice?.state === "unauthorized"
        ? "Waiting for approval"
        : "Disconnected";

  const handleScreenshot = async () => {
    if (!activeDevice || capturing) return;
    setCapturing(true);
    try {
      const res = await takeScreenshot(activeDevice.serial);
      pushToast({
        tone: "success",
        title: "Screenshot saved",
        message: `${res.widthPx} × ${res.heightPx}`,
        detail: res.savedPath,
      });
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Screenshot failed",
        message: norm.message,
      });
    } finally {
      setCapturing(false);
    }
  };

  const showTheaterToggle = activeView === "live" && isConnected;
  const showRefresh =
    activeView === "discovery" ||
    activeView === "system" ||
    activeView === "live" ||
    activeView === "settings";

  return (
    <header
      data-tauri-drag-region
      className="flex items-center justify-between gap-3 mb-2 shrink-0 min-h-[var(--toolbar-height)]"
    >
      {/* Left Floating Status Capsule */}
      <GlassPill className="px-3.5 gap-2.5 min-w-0">
        <span className="text-[13px] font-semibold tracking-tight text-fg-primary whitespace-nowrap">
          {VIEW_TITLE[activeView]}
        </span>
        <span
          className="w-px h-3.5 bg-border-default shrink-0"
          aria-hidden="true"
        />
        <span className="inline-flex items-center gap-1.5 text-[12px] text-fg-secondary whitespace-nowrap truncate tabular">
          <span
            className={`w-1.5 h-1.5 rounded-full shrink-0 ${statusDotClass}`}
            aria-hidden="true"
          />
          <span className="truncate">{statusLabel}</span>
        </span>
      </GlassPill>

      {/* Right Floating Action Capsule */}
      <GlassPill className="px-1.5 gap-0.5 shrink-0">
        {isConnected && (
          <button
            type="button"
            onClick={() => void handleScreenshot()}
            disabled={capturing}
            aria-label="Take screenshot"
            title="Take screenshot"
            className="pressable h-7 w-7 rounded-full inline-flex items-center justify-center text-fg-secondary hover:text-fg-primary hover:bg-hover cursor-pointer disabled:opacity-50"
          >
            <Camera className="w-3.5 h-3.5" strokeWidth={1.8} />
          </button>
        )}

        {showRefresh && (
          <button
            type="button"
            onClick={onRefresh}
            disabled={refreshing}
            aria-label={`Refresh (${formatShortcut("R")})`}
            title={`Refresh (${formatShortcut("R")})`}
            className="pressable h-7 w-7 rounded-full inline-flex items-center justify-center text-fg-secondary hover:text-fg-primary hover:bg-hover cursor-pointer disabled:opacity-50"
          >
            <RefreshCw
              className={`w-3.5 h-3.5 ${refreshing ? "animate-spin" : ""}`}
              strokeWidth={1.8}
            />
          </button>
        )}

        <button
          type="button"
          onClick={onConnectClick}
          aria-label="Connect or pair a TV"
          title="Connect or pair a TV"
          className="pressable h-7 w-7 rounded-full inline-flex items-center justify-center text-fg-secondary hover:text-fg-primary hover:bg-hover cursor-pointer"
        >
          <Plus className="w-4 h-4" strokeWidth={1.85} />
        </button>

        {showTheaterToggle && (
          <button
            type="button"
            onClick={onToggleTheater}
            aria-label={
              theaterMode
                ? `Exit Expanded Stream (${formatShortcut("F", true)})`
                : `Expand Stream (${formatShortcut("F", true)})`
            }
            aria-pressed={theaterMode}
            title={
              theaterMode
                ? `Show Sidebar (${formatShortcut("F", true)})`
                : `Expand Stream (${formatShortcut("F", true)})`
            }
            className={`pressable h-7 w-7 rounded-full inline-flex items-center justify-center cursor-pointer transition-colors duration-140 ${
              theaterMode
                ? "bg-nav-active text-fg-primary"
                : "text-fg-secondary hover:text-fg-primary hover:bg-hover"
            }`}
          >
            {theaterMode ? (
              <Minimize2 className="w-3.5 h-3.5" strokeWidth={1.85} />
            ) : (
              <Maximize2 className="w-3.5 h-3.5" strokeWidth={1.85} />
            )}
          </button>
        )}

        <span
          className="w-px h-3.5 bg-border-default mx-0.5 shrink-0"
          aria-hidden="true"
        />

        <button
          type="button"
          onClick={onToggleRemote}
          aria-label={`Toggle Remote Drawer (${formatShortcut("/")})`}
          aria-pressed={remoteOpen}
          title={`Toggle Remote (${formatShortcut("/")})`}
          className={`pressable h-7 px-2.5 rounded-full inline-flex items-center gap-1.5 text-[12px] font-medium cursor-pointer transition-colors duration-140 ${
            remoteOpen
              ? "bg-accent text-accent-on-solid"
              : "text-fg-primary hover:bg-hover"
          }`}
        >
          <SlidersHorizontal className="w-3.5 h-3.5" strokeWidth={1.85} />
          <span>Remote</span>
        </button>
      </GlassPill>
    </header>
  );
}
