import { useState, type FormEvent } from "react";
import { AlertCircle, KeyRound } from "lucide-react";
import { isValidHost, parsePort } from "../../../lib/format.ts";
import type { ConnectionMode } from "../../../types/ipc.ts";
import { Button } from "../../ui/Button.tsx";
import { HairlinePanel } from "../../ui/HairlinePanel.tsx";
import { SegmentedControl } from "../../ui/SegmentedControl.tsx";

interface ManualConnectRowProps {
  onConnect: (host: string, port: number, mode: ConnectionMode) => Promise<void>;
  onOpenPairing: (host: string, port: number | null) => void;
  connecting: boolean;
}

export function ManualConnectRow({
  onConnect,
  onOpenPairing,
  connecting,
}: ManualConnectRowProps) {
  const [host, setHost] = useState("");
  const [port, setPort] = useState("5555");
  const [mode, setMode] = useState<ConnectionMode>("legacy_tcp");
  const [error, setError] = useState<string | null>(null);

  const endpoint = /^(?:\[([^\]]+)\]|([^:]+)):(\d{1,5})$/.exec(host.trim());
  const address = endpoint?.[1] ?? endpoint?.[2] ?? host.trim();
  const connectionPort = parsePort(endpoint?.[3] ?? port);

  const handleModeChange = (next: ConnectionMode) => {
    setMode(next);
    setError(null);
    setPort(next === "legacy_tcp" ? "5555" : "");
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setError(null);
    const trimmedHost = address;
    const parsedPort = connectionPort;

    if (!isValidHost(trimmedHost)) {
      setError("Enter a valid IPv4 address, IPv6 address, or hostname.");
      return;
    }
    if (!parsedPort) {
      setError("Enter a valid port between 1 and 65535.");
      return;
    }

    await onConnect(trimmedHost, parsedPort, mode);
  };

  return (
    <HairlinePanel className="overflow-visible">
      <div className="px-4 py-3 flex items-center justify-between gap-3 flex-wrap">
        <div>
          <h3 className="text-[13px] font-semibold text-fg-primary">
            Connect manually by IP
          </h3>
          <p className="text-[12px] text-fg-secondary mt-0.5">
            Enter the TV address, or paste its IP and port together.
          </p>
        </div>
        <SegmentedControl
          size="sm"
          ariaLabel="Connection mode"
          value={mode}
          onChange={handleModeChange}
          options={[
            { value: "legacy_tcp", label: "Legacy TCP" },
            { value: "wireless_tls", label: "Wireless Debugging" },
          ]}
        />
      </div>

      <form
        onSubmit={(e) => void handleSubmit(e)}
        className="px-4 py-3 flex flex-col gap-2.5"
      >
        <div className="flex items-center gap-2 flex-wrap sm:flex-nowrap">
          <label htmlFor="manual-host" className="sr-only">
            TV IP address or hostname
          </label>
          <input
            id="manual-host"
            type="text"
            value={host}
            onChange={(e) => {
              setHost(e.target.value);
              setError(null);
            }}
            onBlur={() => {
              if (endpoint?.[3]) {
                setHost(address);
                setPort(endpoint[3]);
              }
            }}
            placeholder="192.168.1.42"
            className="flex-1 min-w-[160px] h-8 px-3 rounded-[var(--radius-sm)] bg-input border border-border-default focus:border-border-focus font-mono text-[13px] text-fg-primary placeholder:text-fg-tertiary tabular"
          />

          <label htmlFor="manual-port" className="sr-only">
            Port
          </label>
          <input
            id="manual-port"
            type="text"
            inputMode="numeric"
            value={port}
            onChange={(e) => {
              setPort(e.target.value.replace(/\D/g, ""));
              setError(null);
            }}
            placeholder={mode === "legacy_tcp" ? "5555" : "Connect port"}
            className="w-[88px] h-8 px-2.5 rounded-[var(--radius-sm)] bg-input border border-border-default focus:border-border-focus font-mono text-[13px] text-fg-primary placeholder:text-fg-tertiary tabular"
          />

          <Button
            variant="primary"
            type="submit"
            disabled={connecting}
            className="shrink-0"
          >
            {connecting ? "Connecting…" : "Connect"}
          </Button>
        </div>

        <div className="flex items-center justify-between gap-2 flex-wrap">
          {error ? (
            <span
              role="alert"
              className="inline-flex items-center gap-1.5 text-[12px] text-protected-fg"
            >
              <AlertCircle className="w-3.5 h-3.5 shrink-0" strokeWidth={1.8} />
              {error}
            </span>
          ) : (
            <span className="text-[11px] text-fg-tertiary">
              {mode === "legacy_tcp"
                ? "Default port is 5555 for Android TV network debugging."
                : "Use the port on the main Wireless debugging screen. Pair first on a new TV."}
            </span>
          )}

          <button
            type="button"
            disabled={connecting}
            onClick={() => onOpenPairing(address, mode === "wireless_tls" ? connectionPort : null)}
            className="inline-flex items-center gap-1 text-[12px] font-medium text-accent hover:text-accent-hover cursor-pointer"
          >
            <KeyRound className="w-3.5 h-3.5" strokeWidth={1.8} />
            Pair with code…
          </button>
        </div>
      </form>
    </HairlinePanel>
  );
}
