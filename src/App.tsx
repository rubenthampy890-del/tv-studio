import {
  lazy,
  Suspense,
  useCallback,
  useEffect,
  useRef,
  useState,
} from "react";
import { AppShell } from "./components/shell/AppShell.tsx";
import { Skeleton } from "./components/ui/Skeleton.tsx";
import { DiscoveryView } from "./components/views/discovery/DiscoveryView.tsx";
import { LiveScreenView } from "./components/views/live/LiveScreenView.tsx";
import { DeviceProvider, useDevice } from "./hooks/useDevice.tsx";
import { PreviewProvider } from "./hooks/usePreview.tsx";
import { ThemeProvider } from "./hooks/useTheme.tsx";
import { ToastProvider, useToast } from "./hooks/useToast.tsx";
import { normalizeIpcError, sendKeyEvent } from "./lib/ipc.ts";
import type { NavView, RemoteKeyName } from "./types/ipc.ts";

const SystemInfoView = lazy(() =>
  import("./components/views/system/SystemInfoView.tsx").then((m) => ({
    default: m.SystemInfoView,
  }))
);
const AppsView = lazy(() =>
  import("./components/views/apps/AppsView.tsx").then((m) => ({
    default: m.AppsView,
  }))
);
const DebloatView = lazy(() =>
  import("./components/views/debloat/DebloatView.tsx").then((m) => ({
    default: m.DebloatView,
  }))
);
const OptimizeView = lazy(() =>
  import("./components/views/optimize/OptimizeView.tsx").then((m) => ({
    default: m.OptimizeView,
  }))
);
const CustomizeView = lazy(() =>
  import("./components/views/customize/CustomizeView.tsx").then((m) => ({
    default: m.CustomizeView,
  }))
);
const SettingsView = lazy(() =>
  import("./components/views/settings/SettingsView.tsx").then((m) => ({
    default: m.SettingsView,
  }))
);

function ViewLoadingFallback() {
  return (
    <div className="w-full max-w-[var(--content-max-width)] mx-auto px-4 sm:px-6 py-8 flex flex-col gap-3">
      <Skeleton className="h-6 w-40" />
      <Skeleton className="h-4 w-72" />
      <Skeleton className="h-32 w-full mt-2 rounded-[var(--radius-lg)]" />
    </div>
  );
}

const VIEW_ORDER: NavView[] = [
  "live",
  "system",
  "apps",
  "debloat",
  "optimize",
  "customize",
];

function isInteractiveOrEditableElement(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  const tag = target.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") {
    return true;
  }
  if (target.isContentEditable) return true;
  const role = target.getAttribute("role");
  if (
    role === "tab" ||
    role === "radio" ||
    role === "row" ||
    role === "listbox" ||
    role === "option" ||
    role === "checkbox" ||
    role === "slider"
  ) {
    return true;
  }
  return Boolean(
    target.closest(
      '[role="dialog"], [role="listbox"], [role="radiogroup"], [role="tablist"]'
    )
  );
}

function StudioWorkspace() {
  const {
    initializing,
    activeDevice,
    scanning,
    telemetryLoading,
    startDiscovery,
    refreshTelemetry,
    refreshAdbStatus,
    refreshDevices,
    setTelemetryPollingActive,
  } = useDevice();
  const { pushToast } = useToast();

  const [activeView, setActiveView] = useState<NavView>("discovery");
  const [theaterMode, setTheaterMode] = useState(false);
  const [remoteOpen, setRemoteOpen] = useState(false);
  const [switcherOpen, setSwitcherOpen] = useState(false);
  const startupReconnect = useRef(true);
  const initialRoutedRef = useRef(false);

  const isConnected = activeDevice?.state === "device";

  // Route once on startup based on active connection
  useEffect(() => {
    if (initializing || initialRoutedRef.current) return;
    initialRoutedRef.current = true;
    setActiveView(isConnected ? "live" : "discovery");
  }, [initializing, isConnected]);

  // Disable theater mode when leaving live view or disconnecting
  useEffect(() => {
    if (activeView !== "live" || !isConnected) {
      setTheaterMode(false);
    }
  }, [activeView, isConnected]);

  // Poll telemetry only when Live Screen or System & Info is visible
  useEffect(() => {
    setTelemetryPollingActive(
      activeView === "live" || activeView === "system"
    );
  }, [activeView, setTelemetryPollingActive]);

  const handleSelectView = useCallback(
    (view: NavView) => {
      if (view === "live" && !isConnected) {
        setActiveView("discovery");
        return;
      }
      setActiveView(view);
    },
    [isConnected]
  );

  const handleRefresh = useCallback(() => {
    if (activeView === "discovery") {
      void startDiscovery();
      void refreshDevices();
    } else if (activeView === "system" || activeView === "live") {
      void refreshTelemetry(false);
      void refreshDevices();
    } else if (activeView === "settings") {
      void refreshAdbStatus();
    }
  }, [
    activeView,
    startDiscovery,
    refreshDevices,
    refreshTelemetry,
    refreshAdbStatus,
  ]);

  // Global app shortcuts + laptop keyboard TV remote mapping
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const mod = event.metaKey || event.ctrlKey;
      const key = event.key;
      const lower = key.toLowerCase();

      if (mod) {
        if (lower === "/") {
          event.preventDefault();
          setRemoteOpen((v) => !v);
          return;
        }

        if (event.shiftKey && lower === "f") {
          if (activeView === "live" && isConnected) {
            event.preventDefault();
            setTheaterMode((v) => !v);
          }
          return;
        }

        if (event.shiftKey && lower === "h" && isConnected && activeDevice) {
          event.preventDefault();
          void sendKeyEvent("HOME", activeDevice.serial).catch(() => {});
          return;
        }

        if (lower === ",") {
          event.preventDefault();
          setActiveView("settings");
          return;
        }

        if (lower === "k") {
          event.preventDefault();
          setTheaterMode(false);
          setSwitcherOpen((v) => !v);
          return;
        }

        if (lower === "r") {
          event.preventDefault();
          handleRefresh();
          return;
        }

        const num = Number(lower);
        if (Number.isInteger(num) && num >= 1 && num <= 6) {
          const target = VIEW_ORDER[num - 1];
          if (target) {
            event.preventDefault();
            handleSelectView(target);
          }
        }
        return;
      }

      // Laptop keyboard -> TV Remote mapping (only when connected & outside inputs/modals/interactive lists)
      if (!isConnected || !activeDevice) return;
      if (isInteractiveOrEditableElement(event.target)) return;
      if (document.querySelector('[role="dialog"]')) return;
      if (switcherOpen) return;
      if (event.altKey) return;

      let mapped: RemoteKeyName | null = null;
      switch (key) {
        case "ArrowUp":
          mapped = "UP";
          break;
        case "ArrowDown":
          mapped = "DOWN";
          break;
        case "ArrowLeft":
          mapped = "LEFT";
          break;
        case "ArrowRight":
          mapped = "RIGHT";
          break;
        case "Enter":
          // Don't hijack focused buttons/links
          if (
            event.target instanceof HTMLElement &&
            (event.target.tagName === "BUTTON" || event.target.tagName === "A")
          ) {
            return;
          }
          mapped = "OK";
          break;
        case "Escape":
          mapped = "BACK";
          break;
        case "Backspace":
          // Only trigger TV Back from Backspace on Live Screen
          if (activeView !== "live") return;
          mapped = "BACK";
          break;
        case "Home":
          mapped = "HOME";
          break;
        case "[":
        case "-":
          mapped = "VOL_DOWN";
          break;
        case "]":
        case "=":
          mapped = "VOL_UP";
          break;
        case " ":
          if (
            event.target instanceof HTMLElement &&
            event.target.tagName === "BUTTON"
          ) {
            return;
          }
          mapped = "PLAY_PAUSE";
          break;
        default:
          if (lower === "m") {
            mapped = "MUTE";
          }
          break;
      }

      if (mapped) {
        event.preventDefault();
        void sendKeyEvent(mapped, activeDevice.serial).catch((err) => {
          const norm = normalizeIpcError(err);
          pushToast({
            tone: "error",
            title: `Key ${mapped} failed`,
            message: norm.message,
          });
        });
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [
    activeDevice,
    activeView,
    isConnected,
    switcherOpen,
    handleRefresh,
    handleSelectView,
    pushToast,
  ]);

  const refreshing =
    activeView === "discovery" ? scanning : telemetryLoading;

  const renderContent = () => {
    if (activeView === "discovery") {
      return <DiscoveryView startupReconnect={startupReconnect} onConnected={() => setActiveView("live")} />;
    }
    if (activeView === "live") {
      return isConnected ? (
        <LiveScreenView
          theaterMode={theaterMode}
          onOpenSystem={() => setActiveView("system")}
          onOpenOptimize={() => setActiveView("optimize")}
        />
      ) : (
        <DiscoveryView onConnected={() => setActiveView("live")} />
      );
    }
    if (activeView === "system") {
      return (
        <Suspense fallback={<ViewLoadingFallback />}>
          <SystemInfoView
            onGoToDiscovery={() => setActiveView("discovery")}
            onOpenOptimize={() => setActiveView("optimize")}
          />
        </Suspense>
      );
    }
    if (activeView === "apps") {
      return (
        <Suspense fallback={<ViewLoadingFallback />}>
          <AppsView onGoToDiscovery={() => setActiveView("discovery")} />
        </Suspense>
      );
    }
    if (activeView === "debloat") {
      return (
        <Suspense fallback={<ViewLoadingFallback />}>
          <DebloatView onGoToDiscovery={() => setActiveView("discovery")} />
        </Suspense>
      );
    }
    if (activeView === "optimize") {
      return (
        <Suspense fallback={<ViewLoadingFallback />}>
          <OptimizeView onGoToDiscovery={() => setActiveView("discovery")} />
        </Suspense>
      );
    }
    if (activeView === "customize") {
      return (
        <Suspense fallback={<ViewLoadingFallback />}>
          <CustomizeView onGoToDiscovery={() => setActiveView("discovery")} />
        </Suspense>
      );
    }
    if (activeView === "settings") {
      return (
        <Suspense fallback={<ViewLoadingFallback />}>
          <SettingsView />
        </Suspense>
      );
    }
    return <DiscoveryView onConnected={() => setActiveView("live")} />;
  };

  return (
    <AppShell
      activeView={activeView}
      onSelectView={handleSelectView}
      theaterMode={theaterMode}
      onToggleTheater={() => setTheaterMode((v) => !v)}
      remoteOpen={remoteOpen}
      onToggleRemote={() => setRemoteOpen((v) => !v)}
      switcherOpen={switcherOpen}
      onSwitcherOpenChange={setSwitcherOpen}
      onRefresh={handleRefresh}
      refreshing={refreshing}
    >
      {renderContent()}
    </AppShell>
  );
}

export default function App() {
  return (
    <ThemeProvider>
      <ToastProvider>
        <DeviceProvider>
          <PreviewProvider>
            <StudioWorkspace />
          </PreviewProvider>
        </DeviceProvider>
      </ToastProvider>
    </ThemeProvider>
  );
}
