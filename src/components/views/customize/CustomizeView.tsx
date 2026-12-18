import { useCallback, useEffect, useState, type FormEvent } from "react";
import {
  Image as ImageIcon,
  LayoutTemplate,
  Link2,
  RefreshCw,
  RotateCcw,
  Send,
} from "lucide-react";
import { useDevice } from "../../../hooks/useDevice.tsx";
import { useToast } from "../../../hooks/useToast.tsx";
import { pickImageFile } from "../../../lib/dialogs.ts";
import {
  isTauriEnvironment,
  launchDeepLink,
  listLaunchers,
  normalizeIpcError,
  restoreDefaultLauncher,
  setDefaultLauncher,
  setScreensaverOrWallpaper,
} from "../../../lib/ipc.ts";
import type { LauncherApp, WallpaperMode } from "../../../types/ipc.ts";
import { Badge } from "../../ui/Badge.tsx";
import { Button } from "../../ui/Button.tsx";
import { HairlinePanel, HairlineRow } from "../../ui/HairlinePanel.tsx";
import { SegmentedControl } from "../../ui/SegmentedControl.tsx";
import { Skeleton } from "../../ui/Skeleton.tsx";

export function CustomizeView({
  onGoToDiscovery,
}: {
  onGoToDiscovery: () => void;
}) {
  const { activeDevice, telemetry } = useDevice();
  const { pushToast } = useToast();
  const inTauri = isTauriEnvironment();

  const isConnected = activeDevice?.state === "device";
  const activeSerial = isConnected ? activeDevice.serial : null;

  // Launchers
  const [launchers, setLaunchers] = useState<LauncherApp[]>([]);
  const [launchersLoading, setLaunchersLoading] = useState(false);
  const [launcherBusy, setLauncherBusy] = useState<string | null>(null);

  // Wallpaper / Screensaver
  const [imagePath, setImagePath] = useState<string | null>(null);
  const [wallpaperMode, setWallpaperMode] =
    useState<WallpaperMode>("wallpaper");
  const [sendingWallpaper, setSendingWallpaper] = useState(false);
  const [wallpaperNote, setWallpaperNote] = useState<string | null>(null);

  // Deep-link beam
  const [uri, setUri] = useState("");
  const [preferSmarttube, setPreferSmarttube] = useState(true);
  const [beaming, setBeaming] = useState(false);

  const loadLaunchers = useCallback(async () => {
    if (!inTauri || !activeSerial) return;
    setLaunchersLoading(true);
    try {
      const list = await listLaunchers(activeSerial);
      setLaunchers(list);
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "warning",
        title: "Could not load launchers",
        message: norm.message,
      });
    } finally {
      setLaunchersLoading(false);
    }
  }, [activeSerial, inTauri, pushToast]);

  useEffect(() => {
    void loadLaunchers();
  }, [loadLaunchers]);

  const handleSetLauncher = async (pkg: string) => {
    if (!activeSerial) return;
    setLauncherBusy(pkg);
    try {
      const res = await setDefaultLauncher(pkg, activeSerial);
      pushToast({
        tone: "success",
        title: "Default launcher updated",
        message: res.activeDefault,
      });
      await loadLaunchers();
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Could not switch launcher",
        message: norm.message,
      });
    } finally {
      setLauncherBusy(null);
    }
  };

  const handleRestoreLauncher = async () => {
    if (!activeSerial) return;
    setLauncherBusy("__restore__");
    try {
      const res = await restoreDefaultLauncher(activeSerial);
      pushToast({
        tone: "success",
        title: "Launcher restored",
        message: res.activeDefault,
      });
      await loadLaunchers();
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Could not restore launcher",
        message: norm.message,
      });
    } finally {
      setLauncherBusy(null);
    }
  };

  const handlePickImage = async () => {
    const path = await pickImageFile();
    if (path) {
      setImagePath(path);
      setWallpaperNote(null);
    }
  };

  const handleSendWallpaper = async () => {
    if (!activeSerial || !imagePath || sendingWallpaper) return;
    setSendingWallpaper(true);
    setWallpaperNote(null);
    try {
      const res = await setScreensaverOrWallpaper(
        imagePath,
        wallpaperMode,
        activeSerial
      );
      setWallpaperNote(res.message);
      pushToast({
        tone: "success",
        title: "Image sent to TV",
        message: res.message,
      });
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Failed to push image",
        message: norm.message,
      });
    } finally {
      setSendingWallpaper(false);
    }
  };

  const handleBeam = async (e: FormEvent) => {
    e.preventDefault();
    const trimmed = uri.trim();
    if (!activeSerial || !trimmed || beaming) return;
    setBeaming(true);
    try {
      await launchDeepLink(trimmed, preferSmarttube, activeSerial);
      pushToast({
        tone: "success",
        title: "Link beamed to TV",
      });
      setUri("");
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Could not open link on TV",
        message: norm.message,
      });
    } finally {
      setBeaming(false);
    }
  };

  const resLabel = telemetry?.display
    ? `${telemetry.display.overrideWidthPx ?? telemetry.display.widthPx} × ${
        telemetry.display.overrideHeightPx ?? telemetry.display.heightPx
      }`
    : "1920 × 1080";

  const selectedImageName = imagePath
    ? imagePath.split(/[\\/]/).pop() ?? imagePath
    : null;

  return (
    <div className="w-full max-w-[720px] mx-auto px-4 sm:px-6 py-6 flex flex-col gap-6">
      <div className="flex items-start justify-between gap-4">
        <div>
          <h1 className="text-[20px] font-semibold tracking-tight text-fg-primary">
            Customize & Beam
          </h1>
          <p className="mt-1 text-[13px] text-fg-secondary">
            Switch your default HOME launcher, send 16:9 wallpapers, or beam links straight to the TV.
          </p>
        </div>
        {!isConnected && (
          <Button variant="primary" size="sm" onClick={onGoToDiscovery}>
            Connect TV
          </Button>
        )}
      </div>

      {/* Launchers */}
      <section className="flex flex-col gap-2">
        <div className="flex items-center justify-between px-0.5">
          <h2 className="text-[12px] font-semibold uppercase tracking-wide text-fg-tertiary inline-flex items-center gap-1.5">
            <LayoutTemplate className="w-3.5 h-3.5" strokeWidth={1.8} />
            Default HOME Launcher
          </h2>
          <div className="flex items-center gap-1.5">
            <Button
              variant="ghost"
              size="sm"
              disabled={!isConnected || launcherBusy !== null}
              onClick={() => void handleRestoreLauncher()}
            >
              <RotateCcw className="w-3.5 h-3.5" strokeWidth={1.8} />
              Restore Previous
            </Button>
            <Button
              variant="ghost"
              size="icon"
              aria-label="Refresh launchers"
              disabled={!isConnected || launchersLoading}
              onClick={() => void loadLaunchers()}
            >
              <RefreshCw
                className={`w-3.5 h-3.5 ${launchersLoading ? "animate-spin" : ""}`}
                strokeWidth={1.8}
              />
            </Button>
          </div>
        </div>

        <HairlinePanel>
          {launchersLoading && launchers.length === 0 ? (
            <div className="p-4 flex flex-col gap-2.5">
              <Skeleton className="h-9 w-full" />
              <Skeleton className="h-9 w-full" />
            </div>
          ) : launchers.length === 0 ? (
            <div className="px-4 py-6 text-center text-[13px] text-fg-secondary">
              {isConnected
                ? "No HOME launcher activities detected."
                : "Connect a TV to inspect installed launchers."}
            </div>
          ) : (
            launchers.map((launcher) => (
              <HairlineRow key={launcher.activityComponent} interactive>
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="text-[13px] font-medium text-fg-primary truncate">
                      {launcher.label}
                    </span>
                    {launcher.isDefault && (
                      <Badge tone="safe" dot>
                        Active
                      </Badge>
                    )}
                    {launcher.isStock && (
                      <Badge tone="neutral">Stock</Badge>
                    )}
                  </div>
                  <div className="mt-0.5 text-[11px] font-mono text-fg-tertiary truncate">
                    {launcher.activityComponent}
                  </div>
                </div>
                <Button
                  variant={launcher.isDefault ? "solid" : "primary"}
                  size="sm"
                  disabled={
                    launcher.isDefault || launcherBusy !== null
                  }
                  onClick={() =>
                    void handleSetLauncher(launcher.packageName)
                  }
                >
                  {launcherBusy === launcher.packageName
                    ? "Switching…"
                    : launcher.isDefault
                      ? "Current"
                      : "Set Default"}
                </Button>
              </HairlineRow>
            ))
          )}
        </HairlinePanel>
      </section>

      {/* Wallpaper / Screensaver Studio */}
      <section className="flex flex-col gap-2">
        <div className="flex items-center justify-between px-0.5">
          <h2 className="text-[12px] font-semibold uppercase tracking-wide text-fg-tertiary inline-flex items-center gap-1.5">
            <ImageIcon className="w-3.5 h-3.5" strokeWidth={1.8} />
            Wallpaper & Screensaver
          </h2>
          <Badge tone="info">
            <span className="font-mono">{resLabel}</span>
          </Badge>
        </div>

        <HairlinePanel>
          <div className="p-4 flex flex-col gap-3">
            <div className="flex items-center justify-between gap-2 flex-wrap">
              <SegmentedControl<WallpaperMode>
                size="sm"
                ariaLabel="Wallpaper target mode"
                value={wallpaperMode}
                onChange={setWallpaperMode}
                options={[
                  { value: "wallpaper", label: "Wallpaper" },
                  { value: "screensaver", label: "Screensaver" },
                ]}
              />
              <Button
                variant="solid"
                size="sm"
                disabled={!inTauri}
                onClick={() => void handlePickImage()}
              >
                Choose Image…
              </Button>
            </div>

            {selectedImageName ? (
              <div className="w-full rounded-[var(--radius-md)] border border-border-default bg-surface-muted/60 px-4 py-3.5 flex items-center gap-3">
                <div className="w-10 h-10 rounded-[var(--radius-sm)] bg-accent-subtle border border-accent-border flex items-center justify-center text-accent shrink-0">
                  <ImageIcon className="w-5 h-5" strokeWidth={1.75} />
                </div>
                <div className="min-w-0 flex-1">
                  <div className="text-[13px] font-medium text-fg-primary truncate">
                    {selectedImageName}
                  </div>
                  <div className="mt-0.5 text-[11px] font-mono text-fg-tertiary truncate">
                    {imagePath}
                  </div>
                </div>
                <Badge tone="neutral">16:9 crop</Badge>
              </div>
            ) : (
              <div className="w-full aspect-video max-h-[180px] rounded-[var(--radius-md)] border border-dashed border-border-strong bg-surface-muted/40 flex flex-col items-center justify-center text-center px-4">
                <ImageIcon
                  className="w-5 h-5 text-fg-tertiary mb-1.5"
                  strokeWidth={1.6}
                />
                <span className="text-[12px] text-fg-secondary">
                  Select a PNG, JPEG, or WebP image (center-cropped to 16:9).
                </span>
              </div>
            )}

            <div className="flex items-center justify-between gap-3 flex-wrap">
              <span className="text-[11px] text-fg-tertiary">
                Stock Google TV ignores direct wallpaper APIs; third-party launchers like Projectivy or FLauncher display it natively.
              </span>
              <Button
                variant="primary"
                size="sm"
                disabled={!isConnected || !imagePath || sendingWallpaper}
                onClick={() => void handleSendWallpaper()}
              >
                {sendingWallpaper ? "Sending…" : "Send to TV"}
              </Button>
            </div>

            {wallpaperNote && (
              <div className="rounded-[var(--radius-sm)] bg-info-bg border border-info-border px-3 py-2 text-[12px] text-info-fg">
                {wallpaperNote}
              </div>
            )}
          </div>
        </HairlinePanel>
      </section>

      {/* URL Deep-Link Beam */}
      <section className="flex flex-col gap-2">
        <h2 className="text-[12px] font-semibold uppercase tracking-wide text-fg-tertiary px-0.5 inline-flex items-center gap-1.5">
          <Link2 className="w-3.5 h-3.5" strokeWidth={1.8} />
          Beam Link to TV
        </h2>
        <HairlinePanel>
          <form
            onSubmit={(e) => void handleBeam(e)}
            className="p-4 flex flex-col gap-2.5"
          >
            <div className="flex items-center gap-2">
              <input
                type="url"
                value={uri}
                onChange={(e) => setUri(e.target.value)}
                placeholder="https://youtube.com/watch?v=…"
                className="flex-1 min-w-0 h-8 px-3 rounded-[var(--radius-sm)] bg-input border border-border-default text-[13px] font-mono text-fg-primary placeholder:text-fg-tertiary"
              />
              <Button
                variant="primary"
                size="sm"
                type="submit"
                disabled={!isConnected || beaming || uri.trim().length === 0}
              >
                <Send className="w-3.5 h-3.5" strokeWidth={1.8} />
                {beaming ? "Beaming…" : "Beam to TV"}
              </Button>
            </div>
            <label className="inline-flex items-center gap-2 text-[12px] text-fg-secondary cursor-pointer">
              <input
                type="checkbox"
                checked={preferSmarttube}
                onChange={(e) => setPreferSmarttube(e.target.checked)}
                className="rounded accent-[var(--color-accent)]"
              />
              <span>Route YouTube links to SmartTube when installed</span>
            </label>
          </form>
        </HairlinePanel>
      </section>
    </div>
  );
}
