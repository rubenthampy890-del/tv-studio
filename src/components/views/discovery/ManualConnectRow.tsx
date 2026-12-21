import { useState, type FormEvent } from "react";
import { ChevronDown, KeyRound } from "lucide-react";
import { isValidHost, parsePort } from "../../../lib/format.ts";
import type { ConnectionMode } from "../../../types/ipc.ts";
import { Button } from "../../ui/Button.tsx";
import { HairlinePanel } from "../../ui/HairlinePanel.tsx";

interface ManualConnectRowProps {
  onConnect: (host: string, port: number, mode: ConnectionMode) => Promise<void>;
  onOpenPairing: (host: string, port: number | null) => void;
  connecting: boolean;
}

export function ManualConnectRow({ onConnect, onOpenPairing, connecting }: ManualConnectRowProps) {
  const [host, setHost] = useState("");
  const [port, setPort] = useState("");
  const [advanced, setAdvanced] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const endpoint = /^(?:\[([^\]]+)\]|([^:]+)):(\d{1,5})$/.exec(host.trim());
  const address = endpoint?.[1] ?? endpoint?.[2] ?? host.trim();
  const connectionPort = parsePort(endpoint?.[3] ?? (advanced && port ? port : "5555"));

  const handleSubmit = (e: FormEvent) => {
    e.preventDefault();
    if (connecting) return;
    if (!isValidHost(address)) {
      setError("Enter the IP address shown in the TV’s network settings.");
      return;
    }
    if (!connectionPort) {
      setError("Enter a port between 1 and 65535.");
      return;
    }
    setError(null);
    void onConnect(address, connectionPort, connectionPort === 5555 ? "legacy_tcp" : "wireless_tls");
  };

  return (
    <HairlinePanel>
      <form onSubmit={handleSubmit} className="px-4 py-4 flex flex-col gap-3">
        <label htmlFor="manual-host" className="text-[13px] font-semibold text-fg-primary">
          TV IP address
        </label>
        <div className="flex items-center gap-2">
          <input
            id="manual-host"
            type="text"
            value={host}
            disabled={connecting}
            onChange={(e) => { setHost(e.target.value); setError(null); }}
            placeholder="Enter TV IP address"
            className="flex-1 min-w-0 h-8 px-3 rounded-[var(--radius-sm)] bg-input border border-border-default font-mono text-[13px] text-fg-primary placeholder:text-fg-tertiary"
          />
          <Button variant="primary" type="submit" disabled={connecting}>
            {connecting ? "Connecting…" : "Connect"}
          </Button>
        </div>
        {error && <p role="alert" className="text-[12px] text-protected-fg">{error}</p>}
        <div className="flex items-center justify-between gap-2 flex-wrap text-[12px]">
          <p className="text-fg-secondary">If your TV asks to allow debugging, select Allow.</p>
          <button type="button" aria-expanded={advanced} disabled={connecting}
            onClick={() => { setAdvanced(!advanced); setError(null); }}
            className="inline-flex items-center gap-1 text-accent cursor-pointer">
            Advanced <ChevronDown className={advanced ? "w-4 h-4 rotate-180" : "w-4 h-4"} />
          </button>
        </div>
        {advanced && (
          <div className="border-t border-border-subtle pt-3 flex flex-col gap-2 text-[12px] text-fg-secondary">
            <div className="flex items-center gap-2 flex-wrap">
              <label htmlFor="manual-port">Connection port</label>
              <input id="manual-port" inputMode="numeric" placeholder="5555"
                disabled={connecting} value={endpoint?.[3] ?? port}
                onChange={(e) => {
                  if (endpoint) setHost(address);
                  setPort(e.target.value.replace(/\D/g, ""));
                  setError(null);
                }}
                className="w-24 h-8 px-2 rounded-[var(--radius-sm)] bg-input border border-border-default font-mono text-fg-primary" />
              <Button size="sm" className="ml-auto" disabled={connecting}
                onClick={() => onOpenPairing(address, connectionPort === 5555 ? null : connectionPort)}>
                <KeyRound className="w-3.5 h-3.5" /> Pair with code
              </Button>
            </div>
            <p>Use port 5555 for network debugging. For Wireless debugging, use the connection port on the TV. To get a code, select “Pair device with pairing code” on the TV first.</p>
          </div>
        )}
      </form>
    </HairlinePanel>
  );
}
