import { useEffect, useState, type ReactNode } from "react";
import type { NavView } from "../../types/ipc.ts";
import { ToastStack } from "../ui/ToastStack.tsx";
import { ApkDropLens } from "./ApkDropLens.tsx";
import { RemoteDrawer } from "./RemoteDrawer.tsx";
import { Sidebar } from "./Sidebar.tsx";
import { ToolbarCapsules } from "./ToolbarCapsules.tsx";

interface AppShellProps {
  activeView: NavView;
  onSelectView: (view: NavView) => void;
  theaterMode: boolean;
  onToggleTheater: () => void;
  remoteOpen: boolean;
  onToggleRemote: () => void;
  switcherOpen: boolean;
  onSwitcherOpenChange: (open: boolean) => void;
  onRefresh: () => void;
  refreshing: boolean;
  children: ReactNode;
}

export function AppShell({
  activeView,
  onSelectView,
  theaterMode,
  onToggleTheater,
  remoteOpen,
  onToggleRemote,
  switcherOpen,
  onSwitcherOpenChange,
  onRefresh,
  refreshing,
  children,
}: AppShellProps) {
  const [compactSidebar, setCompactSidebar] = useState(() =>
    typeof window !== "undefined" ? window.innerWidth < 960 : false
  );

  useEffect(() => {
    const onResize = () => {
      setCompactSidebar(window.innerWidth < 960);
    };
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  return (
    <div className="app-canvas-bg h-full w-full flex p-[var(--shell-inset)] overflow-hidden relative">
      {/* Floating Inset Left Sidebar */}
      <Sidebar
        activeView={activeView}
        onSelectView={onSelectView}
        compact={compactSidebar}
        hidden={theaterMode}
        switcherOpen={switcherOpen}
        onSwitcherOpenChange={onSwitcherOpenChange}
      />

      {/* Main Flat Content Canvas */}
      <div className="flex-1 min-w-0 h-full flex flex-col">
        <ToolbarCapsules
          activeView={activeView}
          theaterMode={theaterMode}
          onToggleTheater={onToggleTheater}
          remoteOpen={remoteOpen}
          onToggleRemote={onToggleRemote}
          onRefresh={onRefresh}
          refreshing={refreshing}
          onConnectClick={() => onSelectView("discovery")}
        />

        <main className="flex-1 min-h-0 overflow-y-auto scroll-pane rounded-[var(--radius-lg)]">
          {children}
        </main>
      </div>

      {/* Collapsible Floating Right Remote Drawer */}
      <RemoteDrawer
        open={remoteOpen}
        onClose={onToggleRemote}
        activeView={activeView}
        onJumpToLive={() => onSelectView("live")}
      />

      {/* Window-Level APK Drop Lens */}
      <ApkDropLens />

      {/* Bottom-Right Glass Toast Stack */}
      <ToastStack />
    </div>
  );
}
