import { useEffect, useRef, useState } from "react";
import { useDevice } from "../../../hooks/useDevice.tsx";
import { useToast } from "../../../hooks/useToast.tsx";
import { formatDeviceLabel, formatEndpoint } from "../../../lib/format.ts";
import { normalizeIpcError } from "../../../lib/ipc.ts";
import type {
  ConnectionMode,
  DiscoveredDevice,
  SavedDevice,
} from "../../../types/ipc.ts";
import { DiscoveredList } from "./DiscoveredList.tsx";
import { ManualConnectRow } from "./ManualConnectRow.tsx";
import { PairingModal } from "./PairingModal.tsx";
import { SavedDevicesList } from "./SavedDevicesList.tsx";
import { SetupGuideDisclosure } from "./SetupGuideDisclosure.tsx";
import { UnauthorizedModal } from "./UnauthorizedModal.tsx";

interface DiscoveryViewProps {
  onConnected: () => void;
}

export function DiscoveryView({ onConnected }: DiscoveryViewProps) {
  const {
    inTauri,
    activeDevice,
    liveDevices,
    switchActive,
    discoveredDevices,
    connect,
    reconnectSaved,
    startDiscovery,
  } = useDevice();
  const { pushToast } = useToast();

  const autoScannedRef = useRef(false);
  const [connectingEndpoint, setConnectingEndpoint] = useState<string | null>(
    null
  );
  const [reconnectingId, setReconnectingId] = useState<string | null>(null);

  const [pairingState, setPairingState] = useState<{
    open: boolean;
    host: string;
    pairingPort: number | null;
    connectPort: number | null;
    nickname: string;
  }>({
    open: false,
    host: "",
    pairingPort: null,
    connectPort: null,
    nickname: "",
  });

  const [unauthState, setUnauthState] = useState<{
    open: boolean;
    host: string;
    port: number;
    mode: ConnectionMode;
  }>({
    open: false,
    host: "",
    port: 5555,
    mode: "legacy_tcp",
  });

  // Trigger a single automatic Wi-Fi scan on mount inside Tauri
  useEffect(() => {
    if (!inTauri || autoScannedRef.current) return;
    if (discoveredDevices.length === 0) {
      autoScannedRef.current = true;
      void startDiscovery();
    }
  }, [inTauri, discoveredDevices.length, startDiscovery]);

  const handleConnect = async (
    host: string,
    port: number,
    mode: ConnectionMode,
    options?: {
      model?: string | null | undefined;
      nickname?: string | undefined;
    }
  ) => {
    const endpoint = formatEndpoint(host, port);
    setConnectingEndpoint(endpoint);
    try {
      const result = await connect(
        { host, port, mode, setActive: true },
        options
      );
      if (result.state === "unauthorized" || result.state === "authorizing") {
        setUnauthState({ open: true, host, port, mode });
        return;
      }
      if (result.success && result.state === "device") {
        pushToast({
          tone: "success",
          title: "Connected to TV",
          message: formatEndpoint(result.host, result.port),
        });
        onConnected();
      } else {
        pushToast({
          tone: "warning",
          title: "TV not ready yet",
          message: `TV is ${result.state}. Check the current port on the TV and scan again.`,
        });
      }
    } catch (err) {
      const norm = normalizeIpcError(err);
      if (norm.code === "DEVICE_UNAUTHORIZED") {
        setUnauthState({ open: true, host, port, mode });
        return;
      }
      pushToast({
        tone: "error",
        title: "Connection failed",
        message: norm.message,
        detail: norm.code,
      });
    } finally {
      setConnectingEndpoint(null);
    }
  };

  const handleDiscoveredPair = (
    dev: DiscoveredDevice,
    matchingConnectPort: number | null
  ) => {
    if (dev.source === "mdns_connect") {
      setPairingState({
        open: true,
        host: dev.host,
        pairingPort: null,
        connectPort: dev.port,
        nickname: formatDeviceLabel(dev.modelHint ?? dev.serviceName, ""),
      });
      return;
    }

    setPairingState({
      open: true,
      host: dev.host,
      pairingPort: dev.port,
      connectPort: matchingConnectPort,
      nickname: formatDeviceLabel(dev.modelHint ?? dev.serviceName, ""),
    });
  };

  const handleReconnectSaved = async (dev: SavedDevice) => {
    const isAlreadyActive =
      activeDevice?.state === "device" &&
      activeDevice.host === dev.host &&
      (activeDevice.port ?? 5555) === dev.port;

    if (isAlreadyActive) {
      onConnected();
      return;
    }

    setReconnectingId(dev.id);
    try {
      const res = await reconnectSaved(dev.id);
      if (res.state === "unauthorized" || res.state === "authorizing") {
        setUnauthState({
          open: true,
          host: dev.host,
          port: dev.port,
          mode: dev.lastMode,
        });
        return;
      }
      if (res.state !== "device") {
        throw new Error("TV is " + res.state + ". Check the current connection port on the TV.");
      }
      pushToast({
        tone: "success",
        title: `Connected to ${dev.nickname}`,
        message: formatEndpoint(dev.host, dev.port),
      });
      onConnected();
    } catch (err) {
      const norm = normalizeIpcError(err);
      if (norm.code === "DEVICE_UNAUTHORIZED") {
        setUnauthState({
          open: true,
          host: dev.host,
          port: dev.port,
          mode: dev.lastMode,
        });
        return;
      }
      pushToast({
        tone: "error",
        title: `Could not reconnect to ${dev.nickname}`,
        message: norm.message,
      });
    } finally {
      setReconnectingId(null);
    }
  };

  return (
    <div className="w-full max-w-[720px] mx-auto px-4 sm:px-6 py-6 flex flex-col gap-6">
      <div className="flex flex-col gap-1">
        <h1 className="text-[24px] font-semibold tracking-tight leading-tight text-fg-primary">
          Connect your TV
        </h1>
        <p className="text-[13px] text-fg-secondary leading-normal">
          Find an Android TV or Google TV on your Wi-Fi network.
        </p>
      </div>

      <SetupGuideDisclosure defaultExpanded={false} />

      {liveDevices.filter((device) => device.state === "device").map((device) => (
        <button
          type="button"
          key={device.serial}
          className="flex items-center justify-between gap-3 p-3 text-[13px] rounded-[var(--radius-md)] border border-border-default bg-control-solid hover:bg-hover"
          onClick={async () => {
            try {
              const active = await switchActive(device.serial);
              if (active.state !== "device") throw new Error("TV is " + active.state);
              onConnected();
            } catch (error) {
              pushToast({ tone: "error", title: "Cannot open TV", message: normalizeIpcError(error).message });
            }
          }}
        >
          <span className="truncate">{device.model ?? device.serial} · Connected via ADB</span>
          <span className="text-accent shrink-0">Open TV</span>
        </button>
      ))}

      <ManualConnectRow
        onConnect={(host, port, mode) => handleConnect(host, port, mode)}
        onOpenPairing={(host, port) =>
          setPairingState({
            open: true,
            host,
            pairingPort: null,
            connectPort: port,
            nickname: "",
          })
        }
        connecting={connectingEndpoint !== null}
      />

      <DiscoveredList
        onPairDevice={handleDiscoveredPair}
        onConnectDevice={(dev) =>
          handleConnect(dev.host, dev.port, dev.suggestedMode, {
            model: dev.modelHint,
            nickname: dev.modelHint ?? undefined,
          })
        }
        connectingEndpoint={connectingEndpoint}
      />

      <SavedDevicesList
        onReconnect={handleReconnectSaved}
        reconnectingId={reconnectingId}
      />

      <PairingModal
        open={pairingState.open}
        onClose={() => setPairingState((prev) => ({ ...prev, open: false }))}
        initialHost={pairingState.host}
        initialPairingPort={pairingState.pairingPort}
        initialConnectPort={pairingState.connectPort}
        initialNickname={pairingState.nickname}
        onConnected={onConnected}
      />

      <UnauthorizedModal
        open={unauthState.open}
        host={unauthState.host}
        port={unauthState.port}
        mode={unauthState.mode}
        onClose={() => setUnauthState((prev) => ({ ...prev, open: false }))}
        onApproved={() => {
          setUnauthState((prev) => ({ ...prev, open: false }));
          pushToast({
            tone: "success",
            title: "TV approved and connected",
          });
          onConnected();
        }}
      />
    </div>
  );
}
