import { AlertTriangle } from "lucide-react";
import { useDevice } from "../../../hooks/useDevice.tsx";
import {
  formatCompactBytes,
  formatDeviceLabel,
  formatEndpoint,
} from "../../../lib/format.ts";
import { SegmentedBar } from "../../ui/SegmentedBar.tsx";
import { Skeleton } from "../../ui/Skeleton.tsx";

interface CompactTelemetryStripProps {
  onOpenSystem: () => void;
  onOpenOptimize: () => void;
}

export function CompactTelemetryStrip({
  onOpenSystem,
  onOpenOptimize,
}: CompactTelemetryStripProps) {
  const { activeDevice, savedDevices, telemetry, telemetryLoading } =
    useDevice();

  if (!activeDevice) return null;

  const matchedSaved = savedDevices.find(
    (s) =>
      activeDevice.host === s.host && (activeDevice.port ?? 5555) === s.port
  );

  const modelTitle =
    matchedSaved?.nickname ||
    formatDeviceLabel(
      telemetry?.props.model ?? activeDevice.model,
      activeDevice.host ?? activeDevice.serial
    );

  const endpoint = formatEndpoint(
    activeDevice.host,
    activeDevice.port,
    activeDevice.serial
  );

  const ramPercent = telemetry?.memory.ramUsedPercent ?? 0;
  const storagePercent = telemetry?.storage.usedPercent ?? 0;
  const lowSpace = telemetry?.storage.lowSpaceWarning ?? false;

  return (
    <div className="w-full bg-surface border border-border-default rounded-[var(--radius-lg)] px-4 py-2.5 flex flex-wrap items-center justify-between gap-x-5 gap-y-2">
      {/* Left: Device identity + mono meta */}
      <button
        type="button"
        onClick={onOpenSystem}
        className="min-w-0 text-left hover:opacity-80 transition-opacity cursor-pointer"
      >
        <div className="flex items-center gap-2 flex-wrap">
          <span className="text-[13px] font-semibold text-fg-primary truncate">
            {modelTitle}
          </span>
          <span className="text-[11px] font-mono text-fg-tertiary tabular">
            {telemetry
              ? `Android ${telemetry.props.androidRelease} · ${telemetry.props.primaryAbi} · ${endpoint}`
              : endpoint}
          </span>
        </div>
      </button>

      {/* Right: Inline tabular meters */}
      <div className="flex items-center gap-4 shrink-0">
        {!telemetry && telemetryLoading ? (
          <>
            <Skeleton className="h-3.5 w-28" />
            <Skeleton className="h-3.5 w-28" />
          </>
        ) : telemetry ? (
          <>
            {/* RAM meter */}
            <div className="flex items-center gap-2">
              <span className="text-[11px] font-medium text-fg-tertiary">
                RAM
              </span>
              <div className="w-14">
                <SegmentedBar
                  height="sm"
                  ariaLabel={`Memory usage ${Math.round(ramPercent)} percent`}
                  totalPercent={ramPercent}
                  segments={[
                    {
                      valuePercent: ramPercent,
                      color: ramPercent >= 90 ? "caution" : "primary",
                      label: "used",
                    },
                  ]}
                />
              </div>
              <span className="text-[11px] font-mono text-fg-secondary tabular whitespace-nowrap">
                {formatCompactBytes(telemetry.memory.ramUsedBytes)}/
                {formatCompactBytes(telemetry.memory.ramTotalBytes)}
              </span>
            </div>

            {/* /data storage meter */}
            <button
              type="button"
              onClick={lowSpace ? onOpenOptimize : onOpenSystem}
              className="flex items-center gap-2 cursor-pointer hover:opacity-85 transition-opacity"
              title={
                lowSpace
                  ? "Low storage space on /data — click to open Optimize"
                  : "View storage details"
              }
            >
              <span
                className={`inline-flex items-center gap-1 text-[11px] font-medium ${
                  lowSpace ? "text-caution-fg" : "text-fg-tertiary"
                }`}
              >
                {lowSpace && (
                  <AlertTriangle className="w-3 h-3" strokeWidth={2} />
                )}
                /data
              </span>
              <div className="w-14">
                <SegmentedBar
                  height="sm"
                  ariaLabel={`Storage usage ${Math.round(storagePercent)} percent`}
                  totalPercent={storagePercent}
                  segments={[
                    {
                      valuePercent: storagePercent,
                      color: lowSpace ? "caution" : "primary",
                      label: "used",
                    },
                  ]}
                />
              </div>
              <span
                className={`text-[11px] font-mono tabular whitespace-nowrap ${
                  lowSpace ? "text-caution-fg font-medium" : "text-fg-secondary"
                }`}
              >
                {formatCompactBytes(telemetry.storage.availableBytes)} free
              </span>
            </button>
          </>
        ) : (
          <span className="text-[11px] text-fg-tertiary">
            Telemetry unavailable
          </span>
        )}
      </div>
    </div>
  );
}
