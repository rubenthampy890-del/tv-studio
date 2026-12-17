import { useCallback, useEffect, useState } from "react";
import { Gauge, RefreshCw, Sparkles, Trash2 } from "lucide-react";
import { useDevice } from "../../../hooks/useDevice.tsx";
import { useToast } from "../../../hooks/useToast.tsx";
import { formatBytes } from "../../../lib/format.ts";
import {
  getAnimationScales,
  normalizeIpcError,
  setAnimationScales,
  trimCaches,
} from "../../../lib/ipc.ts";
import type { AnimationScales, TrimCachesResult } from "../../../types/ipc.ts";
import { Badge } from "../../ui/Badge.tsx";
import { Button } from "../../ui/Button.tsx";
import { HairlinePanel, HairlineRow } from "../../ui/HairlinePanel.tsx";
import { SegmentedBar } from "../../ui/SegmentedBar.tsx";
import { SegmentedControl } from "../../ui/SegmentedControl.tsx";

type ScalePreset = "0" | "0.5" | "1" | "1.5";

export function OptimizeView({
  onGoToDiscovery,
}: {
  onGoToDiscovery: () => void;
}) {
  const { inTauri, activeDevice, telemetry, refreshTelemetry } = useDevice();
  const { pushToast } = useToast();

  const isConnected = activeDevice?.state === "device";
  const activeSerial = isConnected ? activeDevice.serial : null;

  const [scales, setScales] = useState<AnimationScales>({
    windowScale: 1,
    transitionScale: 1,
    animatorScale: 1,
  });
  const [loadingScales, setLoadingScales] = useState(false);
  const [savingScales, setSavingScales] = useState(false);
  const [trimming, setTrimming] = useState(false);
  const [lastTrim, setLastTrim] = useState<TrimCachesResult | null>(null);

  const loadScales = useCallback(async () => {
    if (!inTauri || !activeSerial) return;
    setLoadingScales(true);
    try {
      const current = await getAnimationScales(activeSerial);
      setScales(current);
    } catch {
      // Leave defaults silently if device rejects read
    } finally {
      setLoadingScales(false);
    }
  }, [activeSerial, inTauri]);

  useEffect(() => {
    void loadScales();
  }, [loadScales]);

  const applyScales = async (next: AnimationScales) => {
    setScales(next);
    if (!activeSerial) return;
    setSavingScales(true);
    try {
      const saved = await setAnimationScales(next, activeSerial);
      setScales(saved);
      pushToast({
        tone: "success",
        title: "Animation speed updated",
        message: `${saved.windowScale}× / ${saved.transitionScale}× / ${saved.animatorScale}×`,
      });
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Could not update animation speed",
        message: norm.message,
      });
    } finally {
      setSavingScales(false);
    }
  };

  const handlePreset = (preset: ScalePreset) => {
    const val = Number(preset);
    void applyScales({
      windowScale: val,
      transitionScale: val,
      animatorScale: val,
    });
  };

  const activePreset: ScalePreset =
    scales.windowScale === 0 &&
    scales.transitionScale === 0 &&
    scales.animatorScale === 0
      ? "0"
      : scales.windowScale === 0.5 &&
          scales.transitionScale === 0.5 &&
          scales.animatorScale === 0.5
        ? "0.5"
        : scales.windowScale === 1.5 &&
            scales.transitionScale === 1.5 &&
            scales.animatorScale === 1.5
          ? "1.5"
          : "1";

  const handleTrimCaches = async () => {
    if (!activeSerial || trimming) return;
    setTrimming(true);
    try {
      const res = await trimCaches(activeSerial);
      setLastTrim(res);
      await refreshTelemetry(true);
      pushToast({
        tone: "success",
        title: "App caches cleared",
        message:
          res.freedBytes > 0
            ? `Reclaimed ${formatBytes(res.freedBytes)}.`
            : "Caches trimmed. Free space updated.",
      });
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Cache cleanup failed",
        message: norm.message,
      });
    } finally {
      setTrimming(false);
    }
  };

  const storage = telemetry?.storage ?? null;

  return (
    <div className="w-full max-w-[720px] mx-auto px-4 sm:px-6 py-6 flex flex-col gap-6">
      <div className="flex items-start justify-between gap-4">
        <div>
          <h1 className="text-[20px] font-semibold tracking-tight text-fg-primary">
            Optimize
          </h1>
          <p className="mt-1 text-[13px] text-fg-secondary">
            Make TV menus feel snappier and reclaim internal cache space safely.
          </p>
        </div>
        {!isConnected && (
          <Button variant="primary" size="sm" onClick={onGoToDiscovery}>
            Connect TV
          </Button>
        )}
      </div>

      {/* Animation Speed */}
      <section className="flex flex-col gap-2">
        <div className="flex items-center justify-between px-0.5">
          <h2 className="text-[12px] font-semibold uppercase tracking-wide text-fg-tertiary inline-flex items-center gap-1.5">
            <Gauge className="w-3.5 h-3.5" strokeWidth={1.8} />
            Animation Speed
          </h2>
          {isConnected && (
            <Button
              variant="ghost"
              size="sm"
              disabled={loadingScales}
              onClick={() => void loadScales()}
            >
              <RefreshCw
                className={`w-3.5 h-3.5 ${loadingScales ? "animate-spin" : ""}`}
                strokeWidth={1.8}
              />
              Read current
            </Button>
          )}
        </div>

        <HairlinePanel>
          <HairlineRow className="flex-wrap">
            <div>
              <div className="text-[13px] font-medium text-fg-primary">
                Quick Preset
              </div>
              <p className="text-[12px] text-fg-secondary mt-0.5">
                Lower scales make D-pad navigation feel noticeably faster on older TVs.
              </p>
            </div>
            <SegmentedControl<ScalePreset>
              ariaLabel="Animation speed preset"
              value={activePreset}
              onChange={handlePreset}
              options={[
                { value: "0", label: "Off 0×" },
                { value: "0.5", label: "Snappy 0.5×" },
                { value: "1", label: "Default 1×" },
                { value: "1.5", label: "Smooth 1.5×" },
              ]}
            />
          </HairlineRow>

          <div className="px-4 py-3.5 flex flex-col gap-3">
            <ScaleSliderRow
              label="Window animation scale"
              value={scales.windowScale}
              disabled={!isConnected || savingScales}
              onChange={(v) => setScales((prev) => ({ ...prev, windowScale: v }))}
            />
            <ScaleSliderRow
              label="Transition animation scale"
              value={scales.transitionScale}
              disabled={!isConnected || savingScales}
              onChange={(v) =>
                setScales((prev) => ({ ...prev, transitionScale: v }))
              }
            />
            <ScaleSliderRow
              label="Animator duration scale"
              value={scales.animatorScale}
              disabled={!isConnected || savingScales}
              onChange={(v) =>
                setScales((prev) => ({ ...prev, animatorScale: v }))
              }
            />
            <div className="flex justify-end pt-1">
              <Button
                variant="solid"
                size="sm"
                disabled={!isConnected || savingScales}
                onClick={() => void applyScales(scales)}
              >
                <Sparkles className="w-3.5 h-3.5" strokeWidth={1.8} />
                {savingScales ? "Applying…" : "Apply Custom Scales"}
              </Button>
            </div>
          </div>
        </HairlinePanel>
      </section>

      {/* Storage Cache Cleaner */}
      <section className="flex flex-col gap-2">
        <h2 className="text-[12px] font-semibold uppercase tracking-wide text-fg-tertiary px-0.5">
          Storage Cache Cleaner
        </h2>
        <HairlinePanel>
          <div className="px-4 py-4 flex flex-col gap-3">
            <div className="flex items-start justify-between gap-3 flex-wrap">
              <div>
                <div className="flex items-center gap-2">
                  <span className="text-[13px] font-medium text-fg-primary">
                    Internal Storage (<span className="font-mono">/data</span>)
                  </span>
                  {storage?.lowSpaceWarning && (
                    <Badge tone="caution">Low space</Badge>
                  )}
                </div>
                <p className="text-[12px] text-fg-secondary mt-0.5">
                  Clears temporary app caches only — never signs you out or deletes apps, watchlists, or settings.
                </p>
              </div>
              <Button
                variant="primary"
                size="sm"
                disabled={!isConnected || trimming}
                onClick={() => void handleTrimCaches()}
              >
                <Trash2 className="w-3.5 h-3.5" strokeWidth={1.8} />
                {trimming ? "Cleaning…" : "Clean App Caches"}
              </Button>
            </div>

            {storage && (
              <div className="flex flex-col gap-1.5">
                <SegmentedBar
                  ariaLabel="Storage usage"
                  totalPercent={storage.usedPercent}
                  segments={[
                    {
                      valuePercent: storage.usedPercent,
                      color: storage.lowSpaceWarning ? "caution" : "primary",
                    },
                  ]}
                />
                <div className="flex items-center justify-between text-[11px] font-mono text-fg-tertiary tabular">
                  <span>
                    {formatBytes(storage.usedBytes)} /{" "}
                    {formatBytes(storage.totalBytes)} used
                  </span>
                  <span>{formatBytes(storage.availableBytes)} free</span>
                </div>
              </div>
            )}

            {lastTrim && (
              <div className="rounded-[var(--radius-sm)] bg-safe-bg border border-safe-border px-3 py-2 text-[12px] text-safe-fg tabular">
                {lastTrim.freedBytes > 0
                  ? `Reclaimed ${formatBytes(lastTrim.freedBytes)} (${formatBytes(lastTrim.availableBeforeBytes)} → ${formatBytes(lastTrim.availableAfterBytes)} free).`
                  : `Caches trimmed (${formatBytes(lastTrim.availableAfterBytes)} free).`}
              </div>
            )}
          </div>
        </HairlinePanel>
      </section>
    </div>
  );
}

function ScaleSliderRow({
  label,
  value,
  disabled,
  onChange,
}: {
  label: string;
  value: number;
  disabled: boolean;
  onChange: (val: number) => void;
}) {
  return (
    <div className="flex items-center gap-3">
      <span className="text-[12px] text-fg-secondary w-[180px] shrink-0">
        {label}
      </span>
      <input
        type="range"
        min={0}
        max={2}
        step={0.1}
        value={value}
        disabled={disabled}
        onChange={(e) => onChange(Number(e.target.value))}
        className="flex-1 accent-[var(--color-accent)] cursor-pointer disabled:opacity-50"
      />
      <span className="w-10 text-right font-mono text-[12px] text-fg-primary tabular">
        {value.toFixed(1)}×
      </span>
    </div>
  );
}
