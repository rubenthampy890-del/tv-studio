import {
  Activity,
  Gauge,
  LayoutGrid,
  Monitor,
  Palette,
  Settings,
  ShieldMinus,
} from "lucide-react";
import { useDevice } from "../../hooks/useDevice.tsx";
import { isMacPlatform } from "../../lib/platform.ts";
import type { NavView } from "../../types/ipc.ts";
import { GlassPanel } from "../ui/GlassPanel.tsx";
import { DeviceSwitcher } from "./DeviceSwitcher.tsx";

interface NavItem {
  id: NavView;
  label: string;
  icon: typeof Monitor;
}

const NAV_ITEMS: NavItem[] = [
  { id: "live", label: "Live Screen", icon: Monitor },
  { id: "system", label: "System & Info", icon: Activity },
  { id: "apps", label: "Apps & Sideload", icon: LayoutGrid },
  { id: "debloat", label: "Debloat", icon: ShieldMinus },
  { id: "optimize", label: "Optimize", icon: Gauge },
  { id: "customize", label: "Customize", icon: Palette },
];

interface SidebarProps {
  activeView: NavView;
  onSelectView: (view: NavView) => void;
  compact: boolean;
  hidden: boolean;
  switcherOpen: boolean;
  onSwitcherOpenChange: (open: boolean) => void;
}

export function Sidebar({
  activeView,
  onSelectView,
  compact,
  hidden,
  switcherOpen,
  onSwitcherOpenChange,
}: SidebarProps) {
  const { adbStatus, adbError, inTauri } = useDevice();
  const isMac = isMacPlatform();

  const adbDotClass = !inTauri
    ? "bg-fg-tertiary"
    : adbStatus
      ? adbStatus.serverRunning
        ? "bg-safe-dot"
        : "bg-caution-dot"
      : adbError
        ? "bg-protected-dot"
        : "bg-fg-tertiary";

  const adbLabel = !inTauri
    ? "Preview mode"
    : adbStatus
      ? `ADB v${adbStatus.version}`
      : adbError
        ? "ADB unavailable"
        : "Checking ADB";

  return (
    <aside
      aria-label="Primary navigation"
      aria-hidden={hidden}
      style={{
        width: hidden
          ? 0
          : compact
            ? "var(--sidebar-width-compact)"
            : "var(--sidebar-width)",
        marginRight: hidden ? 0 : "var(--shell-inset)",
        opacity: hidden ? 0 : 1,
        transition:
          "width var(--duration-drawer) var(--ease-out), margin-right var(--duration-drawer) var(--ease-out), opacity var(--duration-fast) var(--ease-standard)",
      }}
      className={`shrink-0 h-full overflow-hidden ${hidden ? "pointer-events-none" : ""}`}
    >
      <GlassPanel
        className={`h-full flex flex-col justify-between ${
          compact ? "p-2" : "p-2.5"
        }`}
      >
        <div className="flex flex-col gap-3 min-h-0">
          {/* Drag spacer / App wordmark — extra top inset on macOS for native traffic lights */}
          <div
            data-tauri-drag-region
            className={`flex items-center gap-2 select-none ${
              compact
                ? `justify-center pb-0.5 ${isMac ? "pt-6" : "pt-1"}`
                : `px-1.5 pb-0.5 ${isMac ? "pt-6" : "pt-1"}`
            }`}
          >
            <div className="w-5 h-5 rounded-[6px] bg-accent inline-flex items-center justify-center text-accent-on-solid text-[10px] font-bold tracking-tight shrink-0">
              TV
            </div>
            {!compact && (
              <span className="text-[13px] font-semibold tracking-tight text-fg-primary truncate">
                TV Studio
              </span>
            )}
          </div>

          <DeviceSwitcher
            compact={compact}
            open={switcherOpen}
            onOpenChange={onSwitcherOpenChange}
            onGoToDiscovery={() => onSelectView("discovery")}
            onConnected={() => onSelectView("live")}
          />

          <nav className="flex flex-col gap-0.5 mt-0.5" aria-label="Views">
            {NAV_ITEMS.map((item) => {
              const Icon = item.icon;
              const isSelected =
                activeView === item.id ||
                (item.id === "live" && activeView === "discovery");
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => onSelectView(item.id)}
                  title={compact ? item.label : undefined}
                  aria-current={isSelected ? "page" : undefined}
                  className={`pressable h-8 rounded-[var(--radius-md)] flex items-center cursor-pointer transition-colors duration-140 ${
                    compact
                      ? "justify-center px-0"
                      : "gap-2.5 px-2.5 text-left"
                  } ${
                    isSelected
                      ? "bg-nav-active text-fg-primary font-medium"
                      : "text-fg-secondary hover:text-fg-primary hover:bg-hover font-normal"
                  }`}
                >
                  <Icon
                    className={`w-4 h-4 shrink-0 ${
                      isSelected ? "text-fg-primary" : "text-fg-secondary"
                    }`}
                    strokeWidth={isSelected ? 2 : 1.75}
                    aria-hidden="true"
                  />
                  {!compact && (
                    <span className="text-[13px] truncate flex-1">
                      {item.label}
                    </span>
                  )}
                </button>
              );
            })}
          </nav>
        </div>

        {/* Footer Anchor */}
        <div className="pt-2 border-t border-border-subtle flex flex-col gap-1">
          <button
            type="button"
            onClick={() => onSelectView("settings")}
            title={compact ? adbLabel : undefined}
            className={`w-full h-7 rounded-[var(--radius-md)] flex items-center hover:bg-hover cursor-pointer transition-colors duration-140 ${
              compact ? "justify-center px-0" : "gap-2 px-2.5 text-left"
            }`}
          >
            <span
              className={`w-1.5 h-1.5 rounded-full shrink-0 ${adbDotClass}`}
              aria-hidden="true"
            />
            {!compact && (
              <span className="text-[11px] font-mono text-fg-tertiary truncate tabular">
                {adbLabel}
              </span>
            )}
          </button>

          <button
            type="button"
            onClick={() => onSelectView("settings")}
            title={compact ? "Settings" : undefined}
            aria-current={activeView === "settings" ? "page" : undefined}
            className={`pressable h-8 rounded-[var(--radius-md)] flex items-center cursor-pointer transition-colors duration-140 ${
              compact ? "justify-center px-0" : "gap-2.5 px-2.5 text-left"
            } ${
              activeView === "settings"
                ? "bg-nav-active text-fg-primary font-medium"
                : "text-fg-secondary hover:text-fg-primary hover:bg-hover font-normal"
            }`}
          >
            <Settings
              className="w-4 h-4 shrink-0"
              strokeWidth={activeView === "settings" ? 2 : 1.75}
              aria-hidden="true"
            />
            {!compact && <span className="text-[13px] truncate">Settings</span>}
          </button>
        </div>
      </GlassPanel>
    </aside>
  );
}
