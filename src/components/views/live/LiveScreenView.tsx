import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import {
  Camera,
  Pause,
  Play,
  RefreshCw,
  ShieldAlert,
  Tv,
  X,
} from "lucide-react";
import { useDevice } from "../../../hooks/useDevice.tsx";
import { usePreview } from "../../../hooks/usePreview.tsx";
import { useToast } from "../../../hooks/useToast.tsx";
import { formatDeviceLabel } from "../../../lib/format.ts";
import {
  normalizeIpcError,
  sendSwipe,
  sendTap,
  takeScreenshot,
} from "../../../lib/ipc.ts";
import { Badge } from "../../ui/Badge.tsx";
import { Button } from "../../ui/Button.tsx";
import { Kbd } from "../../ui/Kbd.tsx";
import { SegmentedControl } from "../../ui/SegmentedControl.tsx";
import { CompactTelemetryStrip } from "./CompactTelemetryStrip.tsx";

interface LiveScreenViewProps {
  theaterMode: boolean;
  onOpenSystem: () => void;
  onOpenOptimize: () => void;
}

interface DragStart {
  x: number;
  y: number;
  clientX: number;
  clientY: number;
  timeMs: number;
}

export function LiveScreenView({
  theaterMode,
  onOpenSystem,
  onOpenOptimize,
}: LiveScreenViewProps) {
  const { activeDevice, savedDevices, telemetry } = useDevice();
  const {
    previewState,
    activeMode,
    preferredMode,
    fps,
    resolution,
    statusMessage,
    isDrmBlocked,
    hasFrame,
    paused,
    setPreferredMode,
    togglePaused,
    restartPreview,
    registerCanvas,
  } = usePreview();
  const { pushToast } = useToast();

  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const dragRef = useRef<DragStart | null>(null);
  const [capturing, setCapturing] = useState(false);
  const [drmDismissed, setDrmDismissed] = useState(false);

  useEffect(() => {
    return registerCanvas(canvasRef.current);
  }, [registerCanvas]);

  useEffect(() => {
    if (!isDrmBlocked) {
      setDrmDismissed(false);
    }
  }, [isDrmBlocked]);

  const matchedSaved = activeDevice
    ? savedDevices.find(
        (s) =>
          activeDevice.host === s.host &&
          (activeDevice.port ?? 5555) === s.port
      )
    : undefined;

  const displayName =
    matchedSaved?.nickname ||
    formatDeviceLabel(
      telemetry?.props.model ?? activeDevice?.model,
      activeDevice?.host ?? "Connected TV"
    );

  // Actual TV coordinate space for tap/swipe mapping
  const targetWidth =
    telemetry?.display?.overrideWidthPx ??
    telemetry?.display?.widthPx ??
    resolution?.width ??
    1920;
  const targetHeight =
    telemetry?.display?.overrideHeightPx ??
    telemetry?.display?.heightPx ??
    resolution?.height ??
    1080;

  const mapPointerToTv = (
    clientX: number,
    clientY: number
  ): { x: number; y: number } | null => {
    const canvas = canvasRef.current;
    if (!canvas) return null;
    const rect = canvas.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return null;

    // Account for aspect-preserving fit inside canvas box
    const contentW = canvas.width > 0 ? canvas.width : targetWidth;
    const contentH = canvas.height > 0 ? canvas.height : targetHeight;
    const contentAspect = contentW / contentH;
    const boxAspect = rect.width / rect.height;

    let drawW = rect.width;
    let drawH = rect.height;
    let offsetX = 0;
    let offsetY = 0;

    if (boxAspect > contentAspect) {
      drawW = rect.height * contentAspect;
      offsetX = (rect.width - drawW) / 2;
    } else if (boxAspect < contentAspect) {
      drawH = rect.width / contentAspect;
      offsetY = (rect.height - drawH) / 2;
    }

    const relX = (clientX - rect.left - offsetX) / drawW;
    const relY = (clientY - rect.top - offsetY) / drawH;
    if (relX < 0 || relX > 1 || relY < 0 || relY > 1) return null;

    return {
      x: Math.round(relX * targetWidth),
      y: Math.round(relY * targetHeight),
    };
  };

  const handlePointerDown = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    if (e.button !== 0 || !activeDevice) return;
    const pt = mapPointerToTv(e.clientX, e.clientY);
    if (!pt) return;
    dragRef.current = {
      x: pt.x,
      y: pt.y,
      clientX: e.clientX,
      clientY: e.clientY,
      timeMs: performance.now(),
    };
  };

  const handlePointerUp = (e: ReactPointerEvent<HTMLCanvasElement>) => {
    const start = dragRef.current;
    dragRef.current = null;
    if (!start || !activeDevice) return;

    const end = mapPointerToTv(e.clientX, e.clientY);
    if (!end) return;

    const distPx = Math.hypot(
      e.clientX - start.clientX,
      e.clientY - start.clientY
    );
    const elapsedMs = Math.max(
      80,
      Math.min(1200, Math.round(performance.now() - start.timeMs))
    );

    if (distPx >= 10) {
      void sendSwipe(
        start.x,
        start.y,
        end.x,
        end.y,
        elapsedMs,
        activeDevice.serial
      ).catch((err) => {
        const norm = normalizeIpcError(err);
        pushToast({
          tone: "error",
          title: "Swipe failed",
          message: norm.message,
        });
      });
    } else {
      void sendTap(end.x, end.y, activeDevice.serial).catch((err) => {
        const norm = normalizeIpcError(err);
        pushToast({
          tone: "error",
          title: "Tap failed",
          message: norm.message,
        });
      });
    }
  };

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

  const isFallback = activeMode === "screencap_fallback" || previewState === "fallback";
  const pillLabel = paused
    ? "Paused"
    : previewState === "starting"
      ? "Starting…"
      : previewState === "error"
        ? "Preview error"
        : isFallback
          ? fps !== null
            ? `Fallback (PNG) · ${fps.toFixed(1)} FPS`
            : "Fallback (PNG)"
          : fps !== null
            ? `Live · ${Math.round(fps)} FPS`
            : "Live";

  const pillTone = paused
    ? "neutral"
    : previewState === "error"
      ? "protected"
      : isFallback || isDrmBlocked
        ? "caution"
        : "safe";

  return (
    <div className="h-full w-full flex flex-col items-center justify-center px-4 sm:px-6 py-3 gap-3">
      <div
        className={`w-full flex flex-col gap-2.5 ${
          theaterMode ? "max-w-[1280px]" : "max-w-[var(--stream-hero-max-width)]"
        }`}
      >
        {/* Flat Hero 16:9 Stream Stage — strictly ZERO glass blur over video */}
        <div
          className="w-full aspect-video rounded-[var(--radius-lg)] bg-screen-stage relative overflow-hidden flex items-center justify-center"
          style={{ boxShadow: "var(--shadow-screen-hero)" }}
        >
          <canvas
            ref={canvasRef}
            onPointerDown={handlePointerDown}
            onPointerUp={handlePointerUp}
            onPointerCancel={() => {
              dragRef.current = null;
            }}
            aria-label={`Live screen stream of ${displayName}. Click to tap or drag to swipe.`}
            className={`w-full h-full object-contain touch-none select-none ${
              hasFrame ? "opacity-100 cursor-pointer" : "opacity-0"
            } transition-opacity duration-200`}
          />

          {/* Top-left subtle identity + live status pill */}
          <div className="absolute top-3 left-3.5 flex items-center gap-2 pointer-events-none">
            <Badge tone={pillTone} dot>
              <span className="tabular">{pillLabel}</span>
            </Badge>
            <span className="text-[11px] font-medium text-white/80 drop-shadow-sm hidden sm:inline">
              {displayName}
            </span>
          </div>

          {/* Waiting / Paused / Error empty stage */}
          {!hasFrame && (
            <div className="absolute inset-0 flex flex-col items-center justify-center px-6 text-center pointer-events-none">
              <div className="w-11 h-11 rounded-[var(--radius-lg)] bg-white/[0.06] border border-white/[0.10] flex items-center justify-center text-white/75 mb-3">
                <Tv className="w-5 h-5" strokeWidth={1.6} />
              </div>
              <h1 className="text-[15px] font-semibold tracking-tight text-white/92">
                {paused
                  ? "Screen preview paused"
                  : previewState === "error"
                    ? "Could not start live preview"
                    : "Connecting to TV screen…"}
              </h1>
              <p className="mt-1 text-[12px] leading-relaxed text-white/60 max-w-[400px]">
                {statusMessage ??
                  (paused
                    ? "Press Resume below to restart mirroring. Remote buttons stay active."
                    : "Launching scrcpy H.264 stream with automatic PNG snapshot fallback.")}
              </p>
              {(paused || previewState === "error") && (
                <div className="mt-3.5 pointer-events-auto flex items-center gap-2">
                  <Button
                    variant="primary"
                    size="sm"
                    onClick={() => void restartPreview()}
                  >
                    <RefreshCw className="w-3.5 h-3.5" strokeWidth={1.8} />
                    {paused ? "Resume Preview" : "Retry"}
                  </Button>
                </div>
              )}
            </div>
          )}

          {/* Quiet DRM Protected Content Overlay */}
          {isDrmBlocked && !drmDismissed && (
            <div
              role="status"
              className="absolute bottom-3 left-1/2 -translate-x-1/2 w-[calc(100%-24px)] max-w-[460px] rounded-[var(--radius-md)] bg-black/75 border border-white/15 px-3.5 py-2.5 flex items-start gap-2.5 text-left"
            >
              <ShieldAlert
                className="w-4 h-4 text-caution-dot shrink-0 mt-0.5"
                strokeWidth={1.9}
              />
              <div className="min-w-0 flex-1">
                <div className="text-[12px] font-semibold text-white">
                  DRM Protected Content
                </div>
                <p className="mt-0.5 text-[11px] leading-snug text-white/75">
                  Streaming apps like Netflix, Prime Video, or Disney+ block screen capture — this isn&apos;t a bug. Remote keys and text input continue to work.
                </p>
              </div>
              <button
                type="button"
                onClick={() => setDrmDismissed(true)}
                aria-label="Dismiss protected content notice"
                className="shrink-0 p-1 rounded-full text-white/60 hover:text-white hover:bg-white/10 cursor-pointer"
              >
                <X className="w-3.5 h-3.5" strokeWidth={1.8} />
              </button>
            </div>
          )}
        </div>

        {/* Stage Action Bar: Mode Toggle · Pause/Resume · Screenshot */}
        <div className="flex items-center justify-between gap-2 flex-wrap px-0.5">
          <div className="flex items-center gap-2">
            <SegmentedControl
              size="sm"
              ariaLabel="Preview stream mode"
              value={preferredMode === "screencap_fallback" ? "screencap_fallback" : "auto"}
              onChange={(val) => setPreferredMode(val)}
              options={[
                { value: "auto", label: "Auto scrcpy" },
                { value: "screencap_fallback", label: "PNG" },
              ]}
            />
            {isFallback && preferredMode !== "screencap_fallback" && (
              <button
                type="button"
                onClick={() => void restartPreview("auto")}
                className="text-[11px] font-medium text-accent hover:text-accent-hover cursor-pointer"
              >
                Retry H.264
              </button>
            )}
          </div>

          <div className="flex items-center gap-1.5">
            <Button variant="solid" size="sm" onClick={togglePaused}>
              {paused ? (
                <Play className="w-3.5 h-3.5" strokeWidth={1.85} />
              ) : (
                <Pause className="w-3.5 h-3.5" strokeWidth={1.85} />
              )}
              {paused ? "Resume" : "Pause"}
            </Button>
            <Button
              variant="solid"
              size="sm"
              disabled={capturing}
              onClick={() => void handleScreenshot()}
            >
              <Camera className="w-3.5 h-3.5" strokeWidth={1.8} />
              {capturing ? "Saving…" : "Screenshot"}
            </Button>
          </div>
        </div>

        {/* Single-line OrbStack Telemetry Strip */}
        <CompactTelemetryStrip
          onOpenSystem={onOpenSystem}
          onOpenOptimize={onOpenOptimize}
        />

        {/* Quiet Shortcut Hint Row */}
        <div className="flex items-center justify-between gap-3 px-1 flex-wrap text-[11px] text-fg-tertiary">
          <div className="inline-flex items-center gap-1.5 flex-wrap">
            <Kbd>← → ↑ ↓</Kbd>
            <Kbd>Enter</Kbd>
            <Kbd>Esc</Kbd>
            <Kbd>Space</Kbd>
            <span className="ml-1">Click to tap · drag to swipe</span>
          </div>
          <span>
            <Kbd>[</Kbd> <Kbd>]</Kbd> Vol · <Kbd>M</Kbd> Mute
          </span>
        </div>
      </div>
    </div>
  );
}
