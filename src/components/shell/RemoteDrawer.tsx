import { useEffect, useRef, useState, type FormEvent } from "react";
import {
  ArrowUpRight,
  CornerUpLeft,
  Home,
  Menu,
  Play,
  Power,
  Send,
  Tv,
  Volume1,
  Volume2,
  VolumeX,
  X,
} from "lucide-react";
import { useDevice } from "../../hooks/useDevice.tsx";
import { usePreview } from "../../hooks/usePreview.tsx";
import { useToast } from "../../hooks/useToast.tsx";
import { formatDeviceLabel } from "../../lib/format.ts";
import {
  normalizeIpcError,
  sendKeyEvent,
  sendTextInput,
} from "../../lib/ipc.ts";
import type { NavView, RemoteKeyName } from "../../types/ipc.ts";
import { GlassPanel } from "../ui/GlassPanel.tsx";
import { DpadControl, type DpadDirection } from "./DpadControl.tsx";

interface RemoteDrawerProps {
  open: boolean;
  onClose: () => void;
  activeView: NavView;
  onJumpToLive: () => void;
}

const DPAD_KEY_MAP: Record<DpadDirection, RemoteKeyName> = {
  up: "UP",
  down: "DOWN",
  left: "LEFT",
  right: "RIGHT",
  ok: "OK",
};

function hasNonAsciiOrControl(value: string): boolean {
  for (let i = 0; i < value.length; i += 1) {
    const code = value.charCodeAt(i);
    if (code < 0x20 || code > 0x7e) {
      return true;
    }
  }
  return false;
}

export function RemoteDrawer({
  open,
  onClose,
  activeView,
  onJumpToLive,
}: RemoteDrawerProps) {
  const { activeDevice, telemetry } = useDevice();
  const { hasFrame, registerCanvas, fps, activeMode } = usePreview();
  const { pushToast } = useToast();

  const pipCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const [text, setText] = useState("");
  const [textError, setTextError] = useState<string | null>(null);
  const [sendingText, setSendingText] = useState(false);

  const isConnected = activeDevice?.state === "device";

  // Smart non-duplicating rule: hide mini PiP on Live Screen
  const showMiniPip = isConnected && activeView !== "live";

  useEffect(() => {
    if (!showMiniPip || !open) return;
    return registerCanvas(pipCanvasRef.current);
  }, [showMiniPip, open, registerCanvas]);

  const tvName = formatDeviceLabel(
    telemetry?.props.model ?? activeDevice?.model,
    activeDevice?.host ?? "Connected TV"
  );

  const fireKey = (key: RemoteKeyName) => {
    if (!isConnected || !activeDevice) return;
    void sendKeyEvent(key, activeDevice.serial).catch((err) => {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: `Key ${key} failed`,
        message: norm.message,
      });
    });
  };

  const handleDpad = (dir: DpadDirection) => {
    fireKey(DPAD_KEY_MAP[dir]);
  };

  const handleSendText = async (e: FormEvent) => {
    e.preventDefault();
    setTextError(null);
    const value = text;
    if (!value.trim() || !isConnected || !activeDevice) return;

    if (hasNonAsciiOrControl(value)) {
      setTextError("Only plain printable ASCII characters are supported over ADB text input.");
      return;
    }

    setSendingText(true);
    try {
      await sendTextInput(value, activeDevice.serial);
      setText("");
      pushToast({
        tone: "success",
        title: "Text sent to TV",
        durationMs: 2200,
      });
    } catch (err) {
      const norm = normalizeIpcError(err);
      setTextError(norm.message);
    } finally {
      setSendingText(false);
    }
  };

  return (
    <aside
      aria-label="TV Remote drawer"
      aria-hidden={!open}
      style={{
        width: open ? "var(--drawer-width)" : 0,
        marginLeft: open ? "var(--shell-inset)" : 0,
        opacity: open ? 1 : 0,
        transition:
          "width var(--duration-drawer) var(--ease-out), margin-left var(--duration-drawer) var(--ease-out), opacity var(--duration-fast) var(--ease-standard)",
      }}
      className={`shrink-0 h-full overflow-hidden ${!open ? "pointer-events-none" : ""}`}
    >
      <GlassPanel className="h-full w-[var(--drawer-width)] flex flex-col justify-between p-3 overflow-y-auto scroll-pane">
        <div className="flex flex-col gap-3">
          {/* Drawer Header */}
          <div className="flex items-center justify-between px-0.5">
            <span className="text-[13px] font-semibold tracking-tight text-fg-primary">
              Remote
            </span>
            <button
              type="button"
              onClick={onClose}
              aria-label="Close remote drawer"
              className="pressable h-6 w-6 rounded-full inline-flex items-center justify-center text-fg-tertiary hover:text-fg-primary hover:bg-hover cursor-pointer"
            >
              <X className="w-3.5 h-3.5" strokeWidth={1.85} />
            </button>
          </div>

          {/* Smart Non-Duplicating Mini Live PiP */}
          {showMiniPip && (
            <button
              type="button"
              onClick={onJumpToLive}
              className="pressable group w-full text-left rounded-[var(--radius-md)] overflow-hidden bg-screen-stage border border-border-default relative aspect-video cursor-pointer animate-fade-in"
              aria-label="Open Live Screen view"
            >
              <canvas
                ref={pipCanvasRef}
                className={`w-full h-full object-contain ${
                  hasFrame ? "opacity-100" : "opacity-0"
                }`}
              />
              {!hasFrame && (
                <div className="absolute inset-0 flex flex-col items-center justify-center gap-1 px-2 text-center">
                  <Tv
                    className="w-4 h-4 text-white/60 group-hover:text-white/90 transition-colors"
                    strokeWidth={1.75}
                  />
                  <span className="text-[11px] font-medium text-white/85 truncate max-w-full">
                    {tvName}
                  </span>
                </div>
              )}
              <div className="absolute bottom-1.5 left-1.5 h-4 px-1.5 rounded-full bg-black/60 text-white/90 inline-flex items-center gap-1 text-[10px] font-mono tabular">
                <span className="w-1.5 h-1.5 rounded-full bg-safe-dot" />
                {fps !== null
                  ? `${Math.round(fps)} fps`
                  : activeMode === "screencap_fallback"
                    ? "PNG"
                    : "Live"}
              </div>
              <div className="absolute top-1.5 right-1.5 h-5 px-1.5 rounded-full bg-black/60 text-white/90 inline-flex items-center gap-0.5 text-[10px] font-medium opacity-85 group-hover:opacity-100 transition-opacity">
                <span>Expand</span>
                <ArrowUpRight className="w-2.5 h-2.5" strokeWidth={2} />
              </div>
            </button>
          )}

          {/* Disconnected Hint */}
          {!isConnected && (
            <div className="px-2.5 py-2 rounded-[var(--radius-sm)] bg-surface-muted/80 border border-border-subtle text-[11px] leading-snug text-fg-secondary">
              Connect a TV to activate D-pad, media keys, and text input.
            </div>
          )}

          {/* Raised Solid Anodized D-Pad */}
          <div className="py-1">
            <DpadControl onPress={handleDpad} disabled={!isConnected} />
          </div>

          {/* 2×4 Tactile Utility Buttons */}
          <div className="grid grid-cols-2 gap-1.5">
            <RemoteKeyButton
              label="Back"
              icon={<CornerUpLeft className="w-3.5 h-3.5" strokeWidth={1.8} />}
              disabled={!isConnected}
              onClick={() => fireKey("BACK")}
            />
            <RemoteKeyButton
              label="Home"
              icon={<Home className="w-3.5 h-3.5" strokeWidth={1.8} />}
              disabled={!isConnected}
              onClick={() => fireKey("HOME")}
            />
            <RemoteKeyButton
              label="Menu"
              icon={<Menu className="w-3.5 h-3.5" strokeWidth={1.8} />}
              disabled={!isConnected}
              onClick={() => fireKey("MENU")}
            />
            <RemoteKeyButton
              label="Play/Pause"
              icon={<Play className="w-3.5 h-3.5" strokeWidth={1.8} />}
              disabled={!isConnected}
              onClick={() => fireKey("PLAY_PAUSE")}
            />
            <RemoteKeyButton
              label="Vol −"
              icon={<Volume1 className="w-3.5 h-3.5" strokeWidth={1.8} />}
              disabled={!isConnected}
              onClick={() => fireKey("VOL_DOWN")}
            />
            <RemoteKeyButton
              label="Vol +"
              icon={<Volume2 className="w-3.5 h-3.5" strokeWidth={1.8} />}
              disabled={!isConnected}
              onClick={() => fireKey("VOL_UP")}
            />
            <RemoteKeyButton
              label="Mute"
              icon={<VolumeX className="w-3.5 h-3.5" strokeWidth={1.8} />}
              disabled={!isConnected}
              onClick={() => fireKey("MUTE")}
            />
            <RemoteKeyButton
              label="Power"
              icon={<Power className="w-3.5 h-3.5" strokeWidth={1.8} />}
              disabled={!isConnected}
              onClick={() => fireKey("POWER")}
            />
          </div>
        </div>

        {/* Bottom Text Input */}
        <form
          onSubmit={(e) => void handleSendText(e)}
          className="pt-3 mt-3 border-t border-border-subtle"
        >
          <label htmlFor="remote-text-input" className="sr-only">
            Send text to TV
          </label>
          <div className="flex items-center gap-1.5">
            <input
              id="remote-text-input"
              type="text"
              value={text}
              onChange={(e) => {
                setText(e.target.value);
                if (textError) setTextError(null);
              }}
              disabled={!isConnected || sendingText}
              placeholder="Send text to TV…"
              className="flex-1 min-w-0 h-8 px-2.5 rounded-[var(--radius-sm)] bg-control-solid border border-control-border text-[12px] text-fg-primary placeholder:text-fg-tertiary disabled:opacity-50"
            />
            <button
              type="submit"
              disabled={!isConnected || sendingText || text.trim().length === 0}
              aria-label="Send text"
              className="pressable shrink-0 h-8 w-8 rounded-[var(--radius-sm)] bg-accent text-accent-on-solid inline-flex items-center justify-center hover:bg-accent-hover cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed"
            >
              <Send className="w-3.5 h-3.5" strokeWidth={2} />
            </button>
          </div>
          {textError && (
            <p
              role="alert"
              className="mt-1.5 text-[11px] leading-snug text-protected-fg"
            >
              {textError}
            </p>
          )}
        </form>
      </GlassPanel>
    </aside>
  );
}

interface RemoteKeyButtonProps {
  label: string;
  icon: React.ReactNode;
  disabled: boolean;
  onClick: () => void;
}

function RemoteKeyButton({
  label,
  icon,
  disabled,
  onClick,
}: RemoteKeyButtonProps) {
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={onClick}
      className="remote-btn h-8 px-2 rounded-[var(--radius-sm)] inline-flex items-center justify-center gap-1 text-[11px] font-medium text-fg-primary cursor-pointer disabled:opacity-40 disabled:cursor-not-allowed whitespace-nowrap"
    >
      <span className="text-fg-secondary shrink-0">{icon}</span>
      <span className="truncate">{label}</span>
    </button>
  );
}
