import { AlertTriangle } from "lucide-react";
import { formatBytes } from "../../../lib/format.ts";
import type { ActiveConnection, DeviceTelemetry } from "../../../types/ipc.ts";
import { Badge } from "../../ui/Badge.tsx";
import { HairlinePanel } from "../../ui/HairlinePanel.tsx";
import { SegmentedBar } from "../../ui/SegmentedBar.tsx";

interface TelemetryPanelProps {
  connection: ActiveConnection | null;
  telemetry: DeviceTelemetry;
  onOpenOptimize: () => void;
}

export function TelemetryPanel({
  connection,
  telemetry,
  onOpenOptimize,
}: TelemetryPanelProps) {
  const { props, memory, storage, display } = telemetry;

  const swapUsedPercent =
    memory.swapTotalBytes > 0
      ? Math.min(100, (memory.swapUsedBytes / memory.swapTotalBytes) * 100)
      : 0;

  const ramAvailablePercent =
    memory.ramTotalBytes > 0
      ? Math.max(0, (memory.ramAvailableBytes / memory.ramTotalBytes) * 100)
      : 0;

  const lowSpace = storage.lowSpaceWarning;

  return (
    <HairlinePanel>
      {/* Memory & Swap Row */}
      <div className="px-4 py-3.5 flex flex-col gap-2">
        <div className="flex items-center justify-between gap-3 flex-wrap">
          <div className="flex items-center gap-2">
            <span className="text-[13px] font-semibold text-fg-primary">
              Memory & Swap
            </span>
            <Badge
              tone={memory.ramUsedPercent >= 90 ? "caution" : "neutral"}
            >
              {Math.round(memory.ramUsedPercent)}%
            </Badge>
          </div>
          <span className="text-[12px] font-mono text-fg-secondary tabular">
            {formatBytes(memory.ramUsedBytes)} /{" "}
            {formatBytes(memory.ramTotalBytes)}
            {memory.swapTotalBytes > 0
              ? ` · Swap ${formatBytes(memory.swapUsedBytes)} / ${formatBytes(
                  memory.swapTotalBytes
                )}`
              : ""}
          </span>
        </div>

        <SegmentedBar
          ariaLabel={`Memory usage ${Math.round(memory.ramUsedPercent)} percent`}
          totalPercent={memory.ramUsedPercent}
          segments={[
            {
              valuePercent: memory.ramUsedPercent,
              color: memory.ramUsedPercent >= 90 ? "caution" : "primary",
              label: "active",
            },
            {
              valuePercent: ramAvailablePercent * 0.25,
              color: "secondary",
              label: "cached",
            },
          ]}
        />

        <div className="flex items-center justify-between gap-3 flex-wrap text-[11px] text-fg-tertiary">
          <div className="flex items-center gap-3">
            <span className="inline-flex items-center gap-1.5">
              <span
                className="w-2 h-2 rounded-full"
                style={{ backgroundColor: "var(--color-meter-primary)" }}
              />
              In use ({formatBytes(memory.ramUsedBytes)})
            </span>
            <span className="inline-flex items-center gap-1.5">
              <span
                className="w-2 h-2 rounded-full"
                style={{ backgroundColor: "var(--color-meter-secondary)" }}
              />
              Available ({formatBytes(memory.ramAvailableBytes)})
            </span>
          </div>
          {memory.swapTotalBytes > 0 && (
            <span className="font-mono tabular">
              Swap {Math.round(swapUsedPercent)}% used
            </span>
          )}
        </div>
      </div>

      {/* Internal Storage (/data) Row */}
      <div className="px-4 py-3.5 flex flex-col gap-2">
        <div className="flex items-center justify-between gap-3 flex-wrap">
          <div className="flex items-center gap-2">
            <span className="text-[13px] font-semibold text-fg-primary">
              Internal Storage
            </span>
            <span className="text-[11px] font-mono text-fg-tertiary">
              {storage.mountPoint}
            </span>
            {lowSpace && (
              <Badge tone="caution">
                <AlertTriangle className="w-3 h-3" strokeWidth={2} />
                Low space
              </Badge>
            )}
          </div>
          <span className="text-[12px] font-mono text-fg-secondary tabular">
            {formatBytes(storage.usedBytes)} / {formatBytes(storage.totalBytes)} ·{" "}
            <span className={lowSpace ? "text-caution-fg font-semibold" : ""}>
              {formatBytes(storage.availableBytes)} free
            </span>
          </span>
        </div>

        <SegmentedBar
          ariaLabel={`Internal storage ${Math.round(storage.usedPercent)} percent used`}
          totalPercent={storage.usedPercent}
          segments={[
            {
              valuePercent: storage.usedPercent,
              color:
                storage.usedPercent >= 95
                  ? "danger"
                  : lowSpace
                    ? "caution"
                    : "primary",
              label: "storage-used",
            },
          ]}
        />

        {lowSpace ? (
          <div className="flex items-center justify-between gap-3 flex-wrap px-3 py-2 rounded-[var(--radius-sm)] bg-caution-bg border border-caution-border text-[12px] text-caution-fg mt-0.5">
            <span>
              Storage is below 500 MB free or above 90% full. Sideloading apps may fail until space is reclaimed.
            </span>
            <button
              type="button"
              onClick={onOpenOptimize}
              className="font-semibold underline underline-offset-2 cursor-pointer whitespace-nowrap"
            >
              Clean cache (M3)
            </button>
          </div>
        ) : (
          <div className="flex items-center justify-between text-[11px] text-fg-tertiary">
            <span>Healthy headroom for apps and updates.</span>
            <span className="font-mono tabular">
              {Math.round(storage.usedPercent)}% used
            </span>
          </div>
        )}
      </div>

      {/* Display & ABIs & Build Row */}
      <div className="px-4 py-3.5 grid grid-cols-1 sm:grid-cols-2 gap-4">
        <div className="flex flex-col gap-1">
          <span className="text-[11px] font-medium text-fg-tertiary uppercase tracking-wide">
            Display
          </span>
          {display ? (
            <div className="text-[13px] font-medium text-fg-primary tabular">
              {display.widthPx} × {display.heightPx}
              {display.densityDpi ? (
                <span className="text-fg-secondary font-normal">
                  {" "}
                  · {display.densityDpi} dpi
                </span>
              ) : null}
              {display.overrideWidthPx && display.overrideHeightPx ? (
                <div className="text-[11px] font-mono text-fg-tertiary mt-0.5">
                  Override: {display.overrideWidthPx} ×{" "}
                  {display.overrideHeightPx}
                </div>
              ) : null}
            </div>
          ) : (
            <span className="text-[13px] text-fg-tertiary">Unavailable</span>
          )}
        </div>

        <div className="flex flex-col gap-1">
          <span className="text-[11px] font-medium text-fg-tertiary uppercase tracking-wide">
            CPU Architecture (ABI)
          </span>
          <div className="flex items-center gap-1.5 flex-wrap">
            <Badge tone="info">
              <span className="font-mono">{props.primaryAbi}</span>
            </Badge>
            {props.supportedAbis
              .filter((abi) => abi !== props.primaryAbi)
              .map((abi) => (
                <Badge key={abi} tone="neutral">
                  <span className="font-mono">{abi}</span>
                </Badge>
              ))}
          </div>
        </div>

        <div className="flex flex-col gap-1">
          <span className="text-[11px] font-medium text-fg-tertiary uppercase tracking-wide">
            Identity
          </span>
          <div className="text-[12px] text-fg-primary">
            {props.manufacturer} {props.model}
          </div>
          <div className="text-[11px] font-mono text-fg-tertiary">
            Brand: {props.brand} · Device: {props.device}
          </div>
        </div>

        <div className="flex flex-col gap-1">
          <span className="text-[11px] font-medium text-fg-tertiary uppercase tracking-wide">
            System Build
          </span>
          <div className="text-[12px] text-fg-primary tabular">
            Android {props.androidRelease} (SDK {props.sdkInt})
          </div>
          <div className="text-[11px] font-mono text-fg-tertiary truncate">
            {props.buildDisplay ??
              (connection?.mode === "wireless_tls"
                ? "Wireless Debugging (TLS)"
                : "Legacy TCP :5555")}
          </div>
        </div>
      </div>
    </HairlinePanel>
  );
}
