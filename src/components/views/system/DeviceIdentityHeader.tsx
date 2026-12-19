import { Check, Copy } from "lucide-react";
import { useState } from "react";
import { useToast } from "../../../hooks/useToast.tsx";
import {
  copyToClipboard,
  formatDeviceLabel,
  formatEndpoint,
  formatRelativeTime,
} from "../../../lib/format.ts";
import type { ActiveConnection, DeviceTelemetry } from "../../../types/ipc.ts";
import { Badge } from "../../ui/Badge.tsx";
import { Button } from "../../ui/Button.tsx";

interface DeviceIdentityHeaderProps {
  connection: ActiveConnection | null;
  telemetry: DeviceTelemetry | null;
  nickname?: string | undefined;
}

export function DeviceIdentityHeader({
  connection,
  telemetry,
  nickname,
}: DeviceIdentityHeaderProps) {
  const { pushToast } = useToast();
  const [copied, setCopied] = useState(false);

  const modelName =
    nickname ||
    formatDeviceLabel(
      telemetry?.props.model ?? connection?.model,
      connection?.host ?? "Connected TV"
    );

  const endpoint = connection
    ? formatEndpoint(connection.host, connection.port, connection.serial)
    : null;

  const isConnected = connection?.state === "device";
  const isTls = connection?.mode === "wireless_tls";

  const handleCopy = async () => {
    if (!endpoint) return;
    const ok = await copyToClipboard(endpoint);
    if (ok) {
      setCopied(true);
      pushToast({ tone: "success", title: "Address copied", message: endpoint });
      window.setTimeout(() => setCopied(false), 1800);
    }
  };

  return (
    <div className="pb-4 border-b border-border-default flex items-start justify-between gap-4 flex-wrap">
      <div className="min-w-0">
        <div className="flex items-center gap-2.5 flex-wrap">
          <h1 className="text-[20px] font-semibold tracking-tight leading-tight text-fg-primary">
            {modelName}
          </h1>
          <Badge tone={isConnected ? "safe" : "caution"} dot>
            {isConnected ? "Connected" : connection?.state ?? "Disconnected"}
          </Badge>
          {connection && (
            <Badge tone={isTls ? "info" : "neutral"}>
              {isTls ? "Encrypted TLS" : "Legacy TCP :5555"}
            </Badge>
          )}
        </div>

        <div className="mt-1.5 flex items-center gap-2 flex-wrap text-[12px] text-fg-secondary">
          {telemetry ? (
            <>
              <span>
                {telemetry.props.manufacturer} · {telemetry.props.brand} ·{" "}
                <span className="font-mono text-fg-tertiary">
                  {telemetry.props.device}
                </span>
              </span>
              <span className="text-border-strong" aria-hidden="true">
                |
              </span>
              <span className="font-mono text-[11px] text-fg-tertiary tabular">
                Android {telemetry.props.androidRelease} · SDK{" "}
                {telemetry.props.sdkInt} · {telemetry.props.primaryAbi}
                {telemetry.props.securityPatch
                  ? ` · Patch ${telemetry.props.securityPatch}`
                  : ""}
              </span>
            </>
          ) : (
            <span className="font-mono text-[11px] text-fg-tertiary tabular">
              {endpoint ?? "No device selected"}
            </span>
          )}
        </div>
      </div>

      <div className="flex items-center gap-2 shrink-0">
        {telemetry && (
          <span className="text-[11px] text-fg-tertiary tabular">
            Updated {formatRelativeTime(telemetry.collectedAtIso)}
          </span>
        )}
        {endpoint && (
          <Button variant="solid" size="sm" onClick={() => void handleCopy()}>
            {copied ? (
              <Check className="w-3.5 h-3.5 text-safe-dot" strokeWidth={2} />
            ) : (
              <Copy className="w-3.5 h-3.5" strokeWidth={1.75} />
            )}
            <span className="font-mono text-[11px] tabular">{endpoint}</span>
          </Button>
        )}
      </div>
    </div>
  );
}
