import { version } from "../../../../package.json";
import { useState } from "react";
import {
  Download,
  FileText,
  Monitor,
  Moon,
  RefreshCw,
  ShieldCheck,
  Sun,
} from "lucide-react";
import { useDevice } from "../../../hooks/useDevice.tsx";
import { useTheme } from "../../../hooks/useTheme.tsx";
import { useToast } from "../../../hooks/useToast.tsx";
import { pickDiagnosticSavePath } from "../../../lib/dialogs.ts";
import { exportDiagnosticReport, normalizeIpcError } from "../../../lib/ipc.ts";
import type { ThemeMode } from "../../../types/ipc.ts";
import { Badge } from "../../ui/Badge.tsx";
import { Button } from "../../ui/Button.tsx";
import { HairlinePanel, HairlineRow } from "../../ui/HairlinePanel.tsx";
import { SegmentedControl } from "../../ui/SegmentedControl.tsx";

export function SettingsView() {
  const { themeMode, setThemeMode } = useTheme();
  const { inTauri, activeDevice, adbStatus, adbError, refreshAdbStatus } =
    useDevice();
  const { pushToast } = useToast();
  const [checkingAdb, setCheckingAdb] = useState(false);
  const [exporting, setExporting] = useState(false);

  const handleExportDiagnostics = async () => {
    if (!inTauri || exporting) return;
    setExporting(true);
    try {
      const outputPath = await pickDiagnosticSavePath();
      if (!outputPath) return;
      const res = await exportDiagnosticReport(
        outputPath,
        activeDevice?.state === "device" ? activeDevice.serial : null
      );
      pushToast({
        tone: "success",
        title: "Diagnostic report exported",
        detail: res.savedPath,
      });
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Export failed",
        message: norm.message,
      });
    } finally {
      setExporting(false);
    }
  };

  const handleRecheckAdb = async () => {
    setCheckingAdb(true);
    try {
      const info = await refreshAdbStatus();
      if (info) {
        pushToast({
          tone: "success",
          title: "ADB engine ready",
          message: `v${info.version} (${info.source === "bundled" ? "Bundled" : "System PATH"})`,
        });
      }
    } finally {
      setCheckingAdb(false);
    }
  };

  const handleCheckUpdates = () => {
    pushToast({
      tone: "info",
      title: "Update checks activate with signed releases",
      message: `You are running TV Studio v${version}.`,
    });
  };

  return (
    <div className="w-full max-w-[720px] mx-auto px-4 sm:px-6 py-6 flex flex-col gap-6">
      <div>
        <h1 className="text-[20px] font-semibold tracking-tight text-fg-primary">
          Settings
        </h1>
        <p className="mt-1 text-[13px] text-fg-secondary">
          Appearance, local ADB runtime, updates, and privacy controls.
        </p>
      </div>

      {/* Appearance */}
      <section className="flex flex-col gap-2">
        <h2 className="text-[12px] font-semibold uppercase tracking-wide text-fg-tertiary px-0.5">
          Appearance
        </h2>
        <HairlinePanel>
          <HairlineRow className="flex-wrap">
            <div>
              <div className="text-[13px] font-medium text-fg-primary">
                Theme
              </div>
              <p className="text-[12px] text-fg-secondary mt-0.5">
                Automatically follows macOS / Windows or pin a preferred mode.
              </p>
            </div>
            <SegmentedControl<ThemeMode>
              ariaLabel="Theme appearance"
              value={themeMode}
              onChange={setThemeMode}
              options={[
                {
                  value: "system",
                  label: "System",
                  icon: <Monitor className="w-3.5 h-3.5" strokeWidth={1.75} />,
                },
                {
                  value: "light",
                  label: "Light",
                  icon: <Sun className="w-3.5 h-3.5" strokeWidth={1.75} />,
                },
                {
                  value: "dark",
                  label: "Dark",
                  icon: <Moon className="w-3.5 h-3.5" strokeWidth={1.75} />,
                },
              ]}
            />
          </HairlineRow>
        </HairlinePanel>
      </section>

      {/* ADB Engine */}
      <section className="flex flex-col gap-2">
        <h2 className="text-[12px] font-semibold uppercase tracking-wide text-fg-tertiary px-0.5">
          ADB Engine
        </h2>
        <HairlinePanel>
          <HairlineRow className="items-start">
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-2 flex-wrap">
                <span className="text-[13px] font-medium text-fg-primary">
                  Android Debug Bridge
                </span>
                {adbStatus ? (
                  <>
                    <Badge
                      tone={adbStatus.serverRunning ? "safe" : "caution"}
                      dot
                    >
                      {adbStatus.serverRunning ? "Running" : "Idle"}
                    </Badge>
                    <Badge tone="neutral">
                      {adbStatus.source === "bundled"
                        ? "Bundled sidecar"
                        : "System PATH"}
                    </Badge>
                  </>
                ) : (
                  <Badge tone={inTauri ? "protected" : "info"}>
                    {inTauri
                      ? adbError?.code ?? "Not found"
                      : "Browser preview"}
                  </Badge>
                )}
              </div>
              <div className="mt-1.5 text-[12px] font-mono text-fg-secondary tabular">
                {adbStatus ? `Version ${adbStatus.version}` : "Unavailable"}
              </div>
              <div
                data-selectable="true"
                className="mt-0.5 text-[11px] font-mono text-fg-tertiary break-all"
              >
                {adbStatus
                  ? adbStatus.path
                  : adbError?.message ??
                    "Launch the TV Studio desktop app to inspect the bundled or system adb binary."}
              </div>
            </div>
            <Button
              variant="solid"
              size="sm"
              disabled={!inTauri || checkingAdb}
              onClick={() => void handleRecheckAdb()}
            >
              <RefreshCw
                className={`w-3.5 h-3.5 ${checkingAdb ? "animate-spin" : ""}`}
                strokeWidth={1.8}
              />
              Refresh
            </Button>
          </HairlineRow>
        </HairlinePanel>
      </section>

      {/* Updates */}
      <section className="flex flex-col gap-2">
        <h2 className="text-[12px] font-semibold uppercase tracking-wide text-fg-tertiary px-0.5">
          Updates
        </h2>
        <HairlinePanel>
          <HairlineRow>
            <div>
              <div className="flex items-center gap-2">
                <span className="text-[13px] font-medium text-fg-primary">
                  TV Studio
                </span>
                <span className="text-[12px] font-mono text-fg-tertiary tabular">
                  v{version}
                </span>
              </div>
              <p className="text-[12px] text-fg-secondary mt-0.5">
                Signed desktop updates via GitHub Releases (Tauri v2 Updater).
              </p>
            </div>
            <Button variant="solid" size="sm" onClick={handleCheckUpdates}>
              Check for Updates
            </Button>
          </HairlineRow>
        </HairlinePanel>
      </section>

      {/* Privacy & License Notices */}
      <section className="flex flex-col gap-2">
        <h2 className="text-[12px] font-semibold uppercase tracking-wide text-fg-tertiary px-0.5">
          Privacy & About
        </h2>
        <HairlinePanel>
          <HairlineRow className="items-center justify-between gap-3">
            <div className="flex items-start gap-3 min-w-0">
              <div className="w-8 h-8 rounded-[var(--radius-sm)] bg-safe-bg border border-safe-border flex items-center justify-center text-safe-fg shrink-0 mt-0.5">
                <ShieldCheck className="w-4 h-4" strokeWidth={1.8} />
              </div>
              <div className="min-w-0">
                <div className="text-[13px] font-medium text-fg-primary">
                  Device control stays on your local network
                </div>
                <p className="text-[12px] text-fg-secondary mt-0.5 leading-snug">
                  App Hub checks GitHub for releases on request. Diagnostic reports
                  redact pairing codes, local IP addresses, and device serials.
                </p>
              </div>
            </div>
            <Button
              variant="solid"
              size="sm"
              disabled={!inTauri || exporting}
              onClick={() => void handleExportDiagnostics()}
              className="shrink-0"
            >
              <Download className="w-3.5 h-3.5" strokeWidth={1.8} />
              {exporting ? "Exporting…" : "Export Report"}
            </Button>
          </HairlineRow>

          <HairlineRow className="items-start">
            <div className="flex items-start gap-3">
              <div className="w-8 h-8 rounded-[var(--radius-sm)] bg-surface-muted border border-border-default flex items-center justify-center text-fg-secondary shrink-0 mt-0.5">
                <FileText className="w-4 h-4" strokeWidth={1.75} />
              </div>
              <div>
                <div className="text-[13px] font-medium text-fg-primary">
                  License Notices
                </div>
                <p className="text-[12px] text-fg-secondary mt-0.5 leading-snug">
                  TV Studio uses MITNA-1.0. See{" "}
                  <span className="font-mono text-fg-tertiary">LICENSE.txt</span>{" "}
                  for the terms and{" "}
                  <span className="font-mono text-fg-tertiary">
                    THIRD_PARTY_NOTICES.md
                  </span>
                  {" "}for ADB and scrcpy licenses.
                </p>
              </div>
            </div>
          </HairlineRow>
        </HairlinePanel>
      </section>
    </div>
  );
}
