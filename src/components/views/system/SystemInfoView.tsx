import { useState } from "react";
import { AlertCircle, PlugZap, RefreshCw, Unplug } from "lucide-react";
import { useDevice } from "../../../hooks/useDevice.tsx";
import { useToast } from "../../../hooks/useToast.tsx";
import { normalizeIpcError } from "../../../lib/ipc.ts";
import { Badge } from "../../ui/Badge.tsx";
import { Button } from "../../ui/Button.tsx";
import { HairlinePanel, HairlineRow } from "../../ui/HairlinePanel.tsx";
import { Skeleton } from "../../ui/Skeleton.tsx";
import { DeviceIdentityHeader } from "./DeviceIdentityHeader.tsx";
import { TelemetryPanel } from "./TelemetryPanel.tsx";

interface SystemInfoViewProps {
  onGoToDiscovery: () => void;
  onOpenOptimize: () => void;
}

export function SystemInfoView({
  onGoToDiscovery,
  onOpenOptimize,
}: SystemInfoViewProps) {
  const {
    inTauri,
    activeDevice,
    savedDevices,
    adbStatus,
    adbError,
    telemetry,
    telemetryLoading,
    telemetryError,
    refreshTelemetry,
    disconnectActive,
  } = useDevice();
  const { pushToast } = useToast();
  const [disconnecting, setDisconnecting] = useState(false);

  const isConnected = activeDevice?.state === "device";
  const matchedSaved = activeDevice
    ? savedDevices.find(
        (s) =>
          activeDevice.host === s.host &&
          (activeDevice.port ?? 5555) === s.port
      )
    : undefined;

  const handleDisconnect = async () => {
    setDisconnecting(true);
    try {
      await disconnectActive(activeDevice?.serial);
      onGoToDiscovery();
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Disconnect failed",
        message: norm.message,
      });
    } finally {
      setDisconnecting(false);
    }
  };

  if (!isConnected) {
    return (
      <div className="w-full max-w-[var(--content-max-width)] mx-auto px-4 sm:px-6 py-8">
        <HairlinePanel>
          <div className="px-6 py-10 flex flex-col items-center text-center gap-2.5">
            <div className="w-10 h-10 rounded-full bg-surface-muted flex items-center justify-center text-fg-tertiary">
              <PlugZap className="w-5 h-5" strokeWidth={1.75} />
            </div>
            <h1 className="text-[16px] font-semibold text-fg-primary">
              No TV connected
            </h1>
            <p className="text-[13px] text-fg-secondary max-w-[380px] leading-snug">
              Connect an Android TV or Google TV to inspect hardware identity,
              memory, storage health, and supported CPU ABIs.
            </p>
            <div className="mt-2">
              <Button variant="primary" onClick={onGoToDiscovery}>
                Connect or Pair a TV
              </Button>
            </div>
          </div>
        </HairlinePanel>
      </div>
    );
  }

  return (
    <div className="w-full max-w-[var(--content-max-width)] mx-auto px-4 sm:px-6 py-6 flex flex-col gap-5">
      <DeviceIdentityHeader
        connection={activeDevice}
        telemetry={telemetry}
        nickname={matchedSaved?.nickname}
      />

      {telemetryError && (
        <div
          role="alert"
          className="flex items-center justify-between gap-3 px-3.5 py-2.5 rounded-[var(--radius-md)] bg-caution-bg border border-caution-border text-[12px] text-caution-fg"
        >
          <span className="inline-flex items-center gap-2">
            <AlertCircle className="w-4 h-4 shrink-0" strokeWidth={1.8} />
            {telemetryError.message}
          </span>
          <Button
            variant="solid"
            size="sm"
            onClick={() => void refreshTelemetry(false)}
          >
            <RefreshCw className="w-3.5 h-3.5" strokeWidth={1.8} />
            Retry
          </Button>
        </div>
      )}

      {telemetry ? (
        <TelemetryPanel
          connection={activeDevice}
          telemetry={telemetry}
          onOpenOptimize={onOpenOptimize}
        />
      ) : telemetryLoading ? (
        <HairlinePanel>
          <div className="px-4 py-4 flex flex-col gap-2.5">
            <Skeleton className="h-4 w-36" />
            <Skeleton className="h-2 w-full" />
          </div>
          <div className="px-4 py-4 flex flex-col gap-2.5">
            <Skeleton className="h-4 w-32" />
            <Skeleton className="h-2 w-full" />
          </div>
          <div className="px-4 py-4 grid grid-cols-2 gap-4">
            <Skeleton className="h-10 w-full" />
            <Skeleton className="h-10 w-full" />
          </div>
        </HairlinePanel>
      ) : null}

      {/* ADB Engine & Connection Row */}
      <HairlinePanel>
        <HairlineRow>
          <div className="min-w-0 flex-1">
            <div className="flex items-center gap-2 flex-wrap">
              <span className="text-[13px] font-semibold text-fg-primary">
                ADB Engine
              </span>
              {adbStatus ? (
                <>
                  <Badge tone={adbStatus.serverRunning ? "safe" : "caution"} dot>
                    {adbStatus.serverRunning ? "Server running" : "Idle"}
                  </Badge>
                  <Badge tone="neutral">
                    {adbStatus.source === "bundled" ? "Bundled" : "System PATH"}
                  </Badge>
                </>
              ) : (
                <Badge tone="protected">
                  {inTauri ? adbError?.code ?? "Unavailable" : "Browser Preview"}
                </Badge>
              )}
            </div>
            <div className="mt-1 text-[11px] font-mono text-fg-tertiary truncate">
              {adbStatus
                ? `v${adbStatus.version} · ${adbStatus.path}`
                : adbError?.message ?? "Desktop bridge not active"}
            </div>
          </div>

          <Button
            variant="danger"
            size="sm"
            disabled={disconnecting}
            onClick={() => void handleDisconnect()}
          >
            <Unplug className="w-3.5 h-3.5" strokeWidth={1.8} />
            {disconnecting ? "Disconnecting…" : "Disconnect TV"}
          </Button>
        </HairlineRow>
      </HairlinePanel>
    </div>
  );
}
