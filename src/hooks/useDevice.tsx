import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import {
  connectDevice,
  disconnectDevice,
  discoverAll,
  getActiveDevice,
  getAdbStatus,
  getDeviceTelemetry,
  isTauriEnvironment,
  listAdbDevices,
  listSavedDevices,
  normalizeIpcError,
  onAdbWarning,
  onConnectionChanged,
  onDiscoveryDeviceFound,
  pairDevice,
  reconnectSavedDevice,
  removeSavedDevice,
  saveDevice,
  setActiveDevice,
  updateDeviceNickname,
} from "../lib/ipc.ts";
import { formatDeviceLabel } from "../lib/format.ts";
import { useToast } from "./useToast.tsx";
import type {
  ActiveConnection,
  AdbBinaryInfo,
  AdbDeviceEntry,
  ConnectRequest,
  ConnectResult,
  DeviceTelemetry,
  DiscoveredDevice,
  IpcError,
  PairRequest,
  SaveDeviceRequest,
  SavedDevice,
  SubnetInfo,
} from "../types/ipc.ts";

interface DeviceContextValue {
  inTauri: boolean;
  initializing: boolean;
  adbStatus: AdbBinaryInfo | null;
  adbError: IpcError | null;
  activeDevice: ActiveConnection | null;
  savedDevices: SavedDevice[];
  liveDevices: AdbDeviceEntry[];
  discoveredDevices: DiscoveredDevice[];
  discoverySubnet: SubnetInfo | null;
  discoveryWarnings: string[];
  discoveryDurationMs: number | null;
  scanning: boolean;
  telemetry: DeviceTelemetry | null;
  telemetryLoading: boolean;
  telemetryError: IpcError | null;
  refreshAdbStatus: () => Promise<AdbBinaryInfo | null>;
  refreshDevices: () => Promise<void>;
  refreshTelemetry: (silent?: boolean) => Promise<void>;
  startDiscovery: () => Promise<void>;
  connect: (
    request: ConnectRequest,
    saveOptions?: { nickname?: string | undefined; model?: string | null | undefined }
  ) => Promise<ConnectResult>;
  pairAndMaybeConnect: (
    pairReq: PairRequest,
    options?: {
      autoConnect?: boolean;
      connectPort?: number | null;
      nickname?: string | undefined;
    }
  ) => Promise<{ paired: boolean; connectResult: ConnectResult | null }>;
  switchActive: (serial: string) => Promise<ActiveConnection>;
  disconnectActive: (serial?: string | null) => Promise<void>;
  saveDeviceEntry: (request: SaveDeviceRequest) => Promise<SavedDevice>;
  renameSavedDevice: (id: string, nickname: string) => Promise<SavedDevice>;
  forgetSavedDevice: (id: string) => Promise<void>;
  reconnectSaved: (id: string) => Promise<ConnectResult>;
  setTelemetryPollingActive: (active: boolean) => void;
}

const DeviceContext = createContext<DeviceContextValue | null>(null);

function dedupeDiscovered(
  existing: DiscoveredDevice[],
  incoming: DiscoveredDevice
): DiscoveredDevice[] {
  const key = `${incoming.host}:${incoming.port}`;
  const index = existing.findIndex((d) => `${d.host}:${d.port}` === key);
  if (index === -1) {
    return [...existing, incoming];
  }
  const prev = existing[index];
  if (!prev) return existing;
  const merged: DiscoveredDevice = {
    ...prev,
    ...incoming,
    serviceName: incoming.serviceName ?? prev.serviceName,
    modelHint: incoming.modelHint ?? prev.modelHint,
    latencyMs: incoming.latencyMs ?? prev.latencyMs,
    suggestedMode:
      incoming.suggestedMode === "wireless_tls"
        ? "wireless_tls"
        : prev.suggestedMode,
  };
  const copy = [...existing];
  copy[index] = merged;
  return copy;
}

export function DeviceProvider({ children }: { children: ReactNode }) {
  const { pushToast } = useToast();
  const inTauri = isTauriEnvironment();

  const [initializing, setInitializing] = useState<boolean>(inTauri);
  const [adbStatus, setAdbStatus] = useState<AdbBinaryInfo | null>(null);
  const [adbError, setAdbError] = useState<IpcError | null>(null);
  const [activeDevice, setActiveDeviceState] =
    useState<ActiveConnection | null>(null);
  const [savedDevices, setSavedDevices] = useState<SavedDevice[]>([]);
  const [liveDevices, setLiveDevices] = useState<AdbDeviceEntry[]>([]);

  const [discoveredDevices, setDiscoveredDevices] = useState<
    DiscoveredDevice[]
  >([]);
  const [discoverySubnet, setDiscoverySubnet] = useState<SubnetInfo | null>(
    null
  );
  const [discoveryWarnings, setDiscoveryWarnings] = useState<string[]>([]);
  const [discoveryDurationMs, setDiscoveryDurationMs] = useState<number | null>(
    null
  );
  const [scanning, setScanning] = useState(false);

  const [telemetry, setTelemetry] = useState<DeviceTelemetry | null>(null);
  const [telemetryLoading, setTelemetryLoading] = useState(false);
  const [telemetryError, setTelemetryError] = useState<IpcError | null>(null);
  const [telemetryPollingActive, setTelemetryPollingActive] = useState(true);

  const scanInFlightRef = useRef(false);
  const telemetryInFlightRef = useRef(false);

  const refreshAdbStatus = useCallback(async (): Promise<AdbBinaryInfo | null> => {
    if (!inTauri) return null;
    try {
      const info = await getAdbStatus();
      setAdbStatus(info);
      setAdbError(null);
      return info;
    } catch (err) {
      const normalized = normalizeIpcError(err);
      setAdbStatus(null);
      setAdbError(normalized);
      return null;
    }
  }, [inTauri]);

  const refreshDevices = useCallback(async () => {
    if (!inTauri) return;
    const [savedRes, activeRes, adbRes] = await Promise.allSettled([
      listSavedDevices(),
      getActiveDevice(),
      listAdbDevices(),
    ]);
    if (savedRes.status === "fulfilled") {
      setSavedDevices(savedRes.value);
    }
    if (activeRes.status === "fulfilled") {
      setActiveDeviceState(activeRes.value);
    }
    if (adbRes.status === "fulfilled") {
      setLiveDevices(adbRes.value);
    }
  }, [inTauri]);

  const refreshTelemetry = useCallback(
    async (silent = false) => {
      if (!inTauri || !activeDevice || activeDevice.state !== "device") {
        return;
      }
      if (telemetryInFlightRef.current) return;
      telemetryInFlightRef.current = true;
      if (!silent) {
        setTelemetryLoading(true);
      }
      try {
        const snapshot = await getDeviceTelemetry(activeDevice.serial);
        setTelemetry(snapshot);
        setTelemetryError(null);
      } catch (err) {
        const normalized = normalizeIpcError(err);
        setTelemetryError(normalized);
      } finally {
        telemetryInFlightRef.current = false;
        if (!silent) {
          setTelemetryLoading(false);
        }
      }
    },
    [activeDevice, inTauri]
  );

  const startDiscovery = useCallback(async () => {
    if (!inTauri) {
      pushToast({
        tone: "info",
        title: "Desktop app required",
        message: "Network discovery runs inside the TV Studio desktop shell.",
      });
      return;
    }
    if (scanInFlightRef.current) return;
    scanInFlightRef.current = true;
    setScanning(true);
    setDiscoveryWarnings([]);
    setDiscoveredDevices([]);
    try {
      const result = await discoverAll(3500);
      setDiscoveredDevices((prev) => {
        let next = prev;
        for (const dev of result.devices) {
          next = dedupeDiscovered(next, dev);
        }
        return next;
      });
      setDiscoverySubnet(result.subnet);
      setDiscoveryWarnings(result.warnings);
      setDiscoveryDurationMs(result.durationMs);
    } catch (err) {
      const normalized = normalizeIpcError(err);
      setDiscoveryWarnings([normalized.message]);
      pushToast({
        tone: "error",
        title: "Network scan failed",
        message: normalized.message,
      });
    } finally {
      scanInFlightRef.current = false;
      setScanning(false);
    }
  }, [inTauri, pushToast]);

  const saveDeviceEntry = useCallback(
    async (request: SaveDeviceRequest): Promise<SavedDevice> => {
      const saved = await saveDevice(request);
      setSavedDevices((prev) => {
        const idx = prev.findIndex((item) => item.id === saved.id);
        if (idx === -1) return [saved, ...prev];
        const copy = [...prev];
        copy[idx] = saved;
        return copy;
      });
      return saved;
    },
    []
  );

  const connect = useCallback(
    async (
      request: ConnectRequest,
      saveOptions?: {
        nickname?: string | undefined;
        model?: string | null | undefined;
      }
    ): Promise<ConnectResult> => {
      const result = await connectDevice(request);
      await refreshDevices();

      if (result.success && result.state === "device") {
        const model = saveOptions?.model ?? null;
        const nickname =
          saveOptions?.nickname?.trim() ||
          formatDeviceLabel(model, `TV (${result.host})`);
        try {
          await saveDeviceEntry({
            nickname,
            host: result.host,
            port: result.port,
            lastMode: result.mode,
            model,
          });
        } catch {
          // Saving failure should not break an already active connection
        }
      }
      return result;
    },
    [refreshDevices, saveDeviceEntry]
  );

  const pairAndMaybeConnect = useCallback(
    async (
      pairReq: PairRequest,
      options?: {
        autoConnect?: boolean;
        connectPort?: number | null;
        nickname?: string | undefined;
      }
    ): Promise<{ paired: boolean; connectResult: ConnectResult | null }> => {
      const pairResult = await pairDevice(pairReq);
      if (!pairResult.success) {
        return { paired: false, connectResult: null };
      }

      if (options?.autoConnect === false) {
        return { paired: true, connectResult: null };
      }

      const targetPort = options?.connectPort ?? null;
      if (!targetPort) {
        return { paired: true, connectResult: null };
      }

      const connectResult = await connect(
        {
          host: pairReq.host,
          port: targetPort,
          mode: "wireless_tls",
          setActive: true,
        },
        { nickname: options?.nickname }
      );
      return { paired: true, connectResult };
    },
    [connect]
  );

  const switchActive = useCallback(
    async (serial: string): Promise<ActiveConnection> => {
      const active = await setActiveDevice(serial);
      setActiveDeviceState(active);
      setTelemetry(null);
      setTelemetryError(null);
      return active;
    },
    []
  );

  const disconnectActive = useCallback(
    async (serial?: string | null) => {
      const result = await disconnectDevice(serial);
      await refreshDevices();
      if (!serial || activeDevice?.serial === result.disconnectedSerial) {
        setActiveDeviceState(null);
        setTelemetry(null);
        setTelemetryError(null);
      }
      pushToast({
        tone: "info",
        title: "TV disconnected",
        message: result.disconnectedSerial
          ? `Closed connection to ${result.disconnectedSerial}.`
          : undefined,
      });
    },
    [activeDevice?.serial, pushToast, refreshDevices]
  );

  const renameSavedDevice = useCallback(
    async (id: string, nickname: string): Promise<SavedDevice> => {
      const updated = await updateDeviceNickname(id, nickname);
      setSavedDevices((prev) =>
        prev.map((item) => (item.id === updated.id ? updated : item))
      );
      pushToast({
        tone: "success",
        title: "Name updated",
        message: `Renamed to ${updated.nickname}.`,
      });
      return updated;
    },
    [pushToast]
  );

  const forgetSavedDevice = useCallback(
    async (id: string) => {
      await removeSavedDevice(id);
      setSavedDevices((prev) => prev.filter((item) => item.id !== id));
      pushToast({
        tone: "info",
        title: "Saved TV removed",
      });
    },
    [pushToast]
  );

  const reconnectSaved = useCallback(
    async (id: string): Promise<ConnectResult> => {
      const result = await reconnectSavedDevice(id);
      await refreshDevices();
      return result;
    },
    [refreshDevices]
  );

  // Initial boot + event listeners
  useEffect(() => {
    if (!inTauri) {
      setInitializing(false);
      return;
    }

    let cancelled = false;
    const unlisteners: Array<() => void> = [];

    (async () => {
      try {
        const [uConn, uDisc, uWarn] = await Promise.all([
          onConnectionChanged((conn) => {
            if (cancelled) return;
            setActiveDeviceState(conn);
            if (!conn) {
              setTelemetry(null);
              setTelemetryError(null);
            }
          }),
          onDiscoveryDeviceFound((dev) => {
            if (cancelled) return;
            setDiscoveredDevices((prev) => dedupeDiscovered(prev, dev));
          }),
          onAdbWarning((warn) => {
            if (cancelled) return;
            pushToast({
              tone: "warning",
              title: "Connection notice",
              message: warn.message,
              detail: warn.code,
            });
          }),
        ]);
        if (cancelled) {
          uConn();
          uDisc();
          uWarn();
          return;
        }
        unlisteners.push(uConn, uDisc, uWarn);
      } catch {
        // Ignore listener registration errors
      }

      await Promise.allSettled([refreshAdbStatus(), refreshDevices()]);
      if (!cancelled) {
        setInitializing(false);
      }
    })();

    return () => {
      cancelled = true;
      for (const unlisten of unlisteners) {
        unlisten();
      }
    };
  }, [inTauri, pushToast, refreshAdbStatus, refreshDevices]);

  // Clear telemetry when active device serial changes, fetch immediately
  const activeSerial = activeDevice?.serial ?? null;
  const activeState = activeDevice?.state ?? null;

  useEffect(() => {
    if (!inTauri || !activeSerial || activeState !== "device") {
      setTelemetry(null);
      setTelemetryError(null);
      return;
    }

    setTelemetry(null);
    setTelemetryError(null);
    void refreshTelemetry(false);
  }, [activeSerial, activeState, inTauri, refreshTelemetry]);

  // Poll telemetry every 2s while connected, tab visible, and polling active
  useEffect(() => {
    if (
      !inTauri ||
      !activeSerial ||
      activeState !== "device" ||
      !telemetryPollingActive
    ) {
      return;
    }

    const tick = () => {
      if (document.visibilityState === "visible") {
        void refreshTelemetry(true);
      }
    };

    const interval = window.setInterval(tick, 2000);
    return () => window.clearInterval(interval);
  }, [activeSerial, activeState, inTauri, refreshTelemetry, telemetryPollingActive]);

  const value = useMemo<DeviceContextValue>(
    () => ({
      inTauri,
      initializing,
      adbStatus,
      adbError,
      activeDevice,
      savedDevices,
      liveDevices,
      discoveredDevices,
      discoverySubnet,
      discoveryWarnings,
      discoveryDurationMs,
      scanning,
      telemetry,
      telemetryLoading,
      telemetryError,
      refreshAdbStatus,
      refreshDevices,
      refreshTelemetry,
      startDiscovery,
      connect,
      pairAndMaybeConnect,
      switchActive,
      disconnectActive,
      saveDeviceEntry,
      renameSavedDevice,
      forgetSavedDevice,
      reconnectSaved,
      setTelemetryPollingActive,
    }),
    [
      inTauri,
      initializing,
      adbStatus,
      adbError,
      activeDevice,
      savedDevices,
      liveDevices,
      discoveredDevices,
      discoverySubnet,
      discoveryWarnings,
      discoveryDurationMs,
      scanning,
      telemetry,
      telemetryLoading,
      telemetryError,
      refreshAdbStatus,
      refreshDevices,
      refreshTelemetry,
      startDiscovery,
      connect,
      pairAndMaybeConnect,
      switchActive,
      disconnectActive,
      saveDeviceEntry,
      renameSavedDevice,
      forgetSavedDevice,
      reconnectSaved,
    ]
  );

  return (
    <DeviceContext.Provider value={value}>{children}</DeviceContext.Provider>
  );
}

export function useDevice(): DeviceContextValue {
  const ctx = useContext(DeviceContext);
  if (!ctx) {
    throw new Error("useDevice must be used inside DeviceProvider");
  }
  return ctx;
}
