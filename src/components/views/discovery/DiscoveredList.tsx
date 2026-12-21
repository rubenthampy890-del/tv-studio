import { Info, RefreshCw, Tv, WifiOff } from "lucide-react";
import { useDevice } from "../../../hooks/useDevice.tsx";
import { formatDeviceLabel, formatEndpoint } from "../../../lib/format.ts";
import type { DiscoveredDevice } from "../../../types/ipc.ts";
import { Badge } from "../../ui/Badge.tsx";
import { Button } from "../../ui/Button.tsx";
import { HairlinePanel, HairlineRow } from "../../ui/HairlinePanel.tsx";
import { Skeleton } from "../../ui/Skeleton.tsx";

interface DiscoveredListProps {
  onPairDevice: (device: DiscoveredDevice, matchingConnectPort: number | null) => void;
  onConnectDevice: (device: DiscoveredDevice) => Promise<void>;
  connectingEndpoint: string | null;
}

export function DiscoveredList({
  onPairDevice,
  onConnectDevice,
  connectingEndpoint,
}: DiscoveredListProps) {
  const {
    inTauri,
    discoveredDevices,
    liveDevices,
    discoverySubnet,
    discoveryWarnings,
    discoveryDurationMs,
    scanning,
    startDiscovery,
  } = useDevice();

  // Deduplicate pairing & connect entries cleanly while remembering connect port for pairing
  const connectPortByHost = new Map<string, number>();
  for (const dev of discoveredDevices) {
    if (dev.source === "mdns_connect") {
      connectPortByHost.set(dev.host, dev.port);
    }
  }

  return (
    <section className="flex flex-col gap-2">
      <div className="flex items-center justify-between gap-2 px-0.5">
        <div className="flex items-center gap-2 min-w-0">
          <h2 className="text-[13px] font-semibold text-fg-primary">
            Discovered on Wi-Fi
          </h2>
          {scanning && (
            <span className="inline-flex items-center gap-1.5 text-[11px] text-fg-tertiary">
              <span className="w-1.5 h-1.5 rounded-full bg-accent animate-pulse-soft" />
              Scanning…
            </span>
          )}
          {!scanning && discoverySubnet && (
            <span className="text-[11px] font-mono text-fg-tertiary truncate tabular">
              {discoverySubnet.cidr}
              {discoveryDurationMs !== null ? ` · ${(discoveryDurationMs / 1000).toFixed(1)}s` : ""}
            </span>
          )}
        </div>
        <Button
          variant="ghost"
          size="sm"
          disabled={scanning}
          onClick={() => void startDiscovery()}
        >
          <RefreshCw
            className={`w-3.5 h-3.5 ${scanning ? "animate-spin" : ""}`}
            strokeWidth={1.8}
          />
          {scanning ? "Scanning" : "Scan Again"}
        </Button>
      </div>

      {discoveryWarnings.length > 0 && (
        <div
          role="status"
          className="flex items-start gap-2 px-3 py-2.5 rounded-[var(--radius-md)] bg-info-bg border border-info-border text-[12px] text-info-fg"
        >
          <Info className="w-4 h-4 shrink-0 mt-0.5" strokeWidth={1.8} />
          <div className="flex flex-col gap-0.5">
            {discoveryWarnings.map((warning, idx) => (
              <span key={idx}>{warning}</span>
            ))}
          </div>
        </div>
      )}

      <HairlinePanel>
        {scanning && discoveredDevices.length === 0 && (
          <>
            <HairlineRow>
              <div className="flex items-center gap-3 flex-1 min-w-0">
                <Skeleton className="w-8 h-8 rounded-[8px] shrink-0" />
                <div className="flex flex-col gap-1.5 flex-1">
                  <Skeleton className="h-3.5 w-44" />
                  <Skeleton className="h-3 w-28" />
                </div>
              </div>
              <Skeleton className="h-7 w-20 rounded-[8px]" />
            </HairlineRow>
            <HairlineRow>
              <div className="flex items-center gap-3 flex-1 min-w-0">
                <Skeleton className="w-8 h-8 rounded-[8px] shrink-0" />
                <div className="flex flex-col gap-1.5 flex-1">
                  <Skeleton className="h-3.5 w-36" />
                  <Skeleton className="h-3 w-24" />
                </div>
              </div>
              <Skeleton className="h-7 w-20 rounded-[8px]" />
            </HairlineRow>
          </>
        )}

        {!scanning && discoveredDevices.length === 0 && !liveDevices.some((d) => d.state === "device") && (
          <div className="px-4 py-7 flex flex-col items-center text-center gap-2">
            <div className="w-9 h-9 rounded-full bg-surface-muted flex items-center justify-center text-fg-tertiary">
              <WifiOff className="w-4 h-4" strokeWidth={1.75} />
            </div>
            <div className="text-[13px] font-medium text-fg-primary">
              {inTauri
                ? "No TVs discovered yet"
                : "Running in standalone browser preview"}
            </div>
            <p className="text-[12px] text-fg-secondary max-w-[380px] leading-snug">
              {inTauri
                ? "Enable network debugging on the TV and allow local network access for TV Studio. Check that both devices are on the same network, then try the TV’s IP address above."
                : "Open the TV Studio desktop app to scan your local Wi-Fi and connect to Android TV or Google TV devices."}
            </p>
            <div className="mt-1">
              <Button
                variant="solid"
                size="sm"
                onClick={() => void startDiscovery()}
                disabled={!inTauri}
              >
                <RefreshCw className="w-3.5 h-3.5" strokeWidth={1.8} />
                Scan Again
              </Button>
            </div>
          </div>
        )}

        {discoveredDevices.map((dev) => {
          const endpoint = formatEndpoint(dev.host, dev.port);
          const isWireless = dev.suggestedMode === "wireless_tls";
          const isPairingService = dev.source === "mdns_pairing";
          const title = formatDeviceLabel(
            dev.modelHint ?? dev.serviceName,
            dev.host
          );
          const isBusy = connectingEndpoint === endpoint;

          return (
            <HairlineRow key={`${dev.source}:${endpoint}`} interactive>
              <div className="flex items-center gap-3 min-w-0 flex-1">
                <div className="w-8 h-8 rounded-[var(--radius-sm)] bg-surface-muted border border-border-subtle flex items-center justify-center text-fg-secondary shrink-0">
                  <Tv className="w-4 h-4" strokeWidth={1.75} />
                </div>
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2 flex-wrap">
                    <span className="text-[13px] font-medium text-fg-primary truncate">
                      {title}
                    </span>
                    <Badge tone={isWireless ? "info" : "caution"}>
                      {isWireless
                        ? isPairingService
                          ? "Pairing code"
                          : "Wireless debugging"
                        : "Network debugging"}
                    </Badge>
                  </div>
                  <div className="mt-0.5 flex items-center gap-2 text-[11px] font-mono text-fg-tertiary tabular">
                    <span>{endpoint}</span>
                    {dev.latencyMs !== null && (
                      <>
                        <span aria-hidden="true">·</span>
                        <span>{dev.latencyMs}ms</span>
                      </>
                    )}
                  </div>
                </div>
              </div>

              <div className="flex gap-2 shrink-0">
                {isWireless && (
                  <Button
                    variant={isPairingService ? "primary" : "solid"}
                    size="sm"
                    disabled={connectingEndpoint !== null}
                    onClick={() =>
                      onPairDevice(dev, connectPortByHost.get(dev.host) ?? null)
                    }
                  >
                    {isPairingService ? "Pair TV" : "Pair"}
                  </Button>
                )}
                {!isPairingService && (
                  <Button
                    variant="primary"
                    size="sm"
                    disabled={connectingEndpoint !== null}
                    onClick={() => void onConnectDevice(dev)}
                  >
                    {isBusy ? "Connecting…" : "Connect"}
                  </Button>
                )}
              </div>
            </HairlineRow>
          );
        })}
      </HairlinePanel>
    </section>
  );
}
