import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  AlertTriangle,
  CheckCircle2,
  PackageCheck,
  Tv,
} from "lucide-react";
import { useDevice } from "../../hooks/useDevice.tsx";
import { useToast } from "../../hooks/useToast.tsx";
import { formatBytes, formatDeviceLabel } from "../../lib/format.ts";
import {
  inspectLocalApk,
  installLocalApk,
  isTauriEnvironment,
  normalizeIpcError,
  onInstallProgress,
} from "../../lib/ipc.ts";
import type {
  ApkPreflightInfo,
  InstallProgressEvent,
} from "../../types/ipc.ts";
import { Badge } from "../ui/Badge.tsx";
import { Button } from "../ui/Button.tsx";
import { Modal } from "../ui/Modal.tsx";
import { SegmentedBar } from "../ui/SegmentedBar.tsx";

interface DraggedApkMeta {
  name: string;
  size: number | null;
}

function extractApkFromDataTransfer(
  dt: DataTransfer | null
): DraggedApkMeta | null {
  if (!dt) return null;

  if (dt.files && dt.files.length > 0) {
    for (let i = 0; i < dt.files.length; i += 1) {
      const file = dt.files[i];
      if (file && file.name.toLowerCase().endsWith(".apk")) {
        return { name: file.name, size: file.size };
      }
    }
    return null;
  }

  if (dt.items && dt.items.length > 0) {
    for (let i = 0; i < dt.items.length; i += 1) {
      const item = dt.items[i];
      if (!item || item.kind !== "file") continue;
      if (
        item.type === "application/vnd.android.package-archive" ||
        item.type === "" ||
        item.type === "application/octet-stream"
      ) {
        return { name: "Android Package (.apk)", size: null };
      }
    }
  }

  return null;
}

function basename(filePath: string): string {
  const parts = filePath.split(/[\\/]/);
  return parts[parts.length - 1] ?? filePath;
}

export function ApkDropLens() {
  const { activeDevice, telemetry } = useDevice();
  const { pushToast } = useToast();
  const inTauri = isTauriEnvironment();

  const dragDepthRef = useRef(0);
  const dragActiveRef = useRef(false);

  const [apkMeta, setApkMeta] = useState<DraggedApkMeta | null>(null);
  const [confirmPath, setConfirmPath] = useState<string | null>(null);
  const [preflight, setPreflight] = useState<ApkPreflightInfo | null>(null);
  const [inspecting, setInspecting] = useState(false);
  const [inspectError, setInspectError] = useState<string | null>(null);
  const [allowDowngrade, setAllowDowngrade] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [progress, setProgress] = useState<InstallProgressEvent | null>(null);

  const isConnected = activeDevice?.state === "device";
  const activeSerial = isConnected ? activeDevice.serial : null;

  const openPreflightForPath = useCallback(
    async (filePath: string) => {
      setConfirmPath(filePath);
      setPreflight(null);
      setInspectError(null);
      setAllowDowngrade(false);
      setProgress(null);
      setInspecting(true);
      try {
        const info = await inspectLocalApk(filePath, activeSerial);
        setPreflight(info);
      } catch (err) {
        const norm = normalizeIpcError(err);
        setInspectError(norm.message);
      } finally {
        setInspecting(false);
      }
    },
    [activeSerial]
  );

  // Native Tauri drag-and-drop listener (delivers real filesystem paths)
  useEffect(() => {
    if (!inTauri) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;

    void getCurrentWebviewWindow()
      .onDragDropEvent((event) => {
        if (cancelled) return;
        const payload = event.payload;
        if (payload.type === "enter" || payload.type === "over") {
          const paths = "paths" in payload ? payload.paths : [];
          const apk = paths.find((p) => p.toLowerCase().endsWith(".apk"));
          if (apk) {
            setApkMeta({ name: basename(apk), size: null });
          } else if (paths.length === 0) {
            // Keep visible only if already active
          } else {
            setApkMeta(null);
          }
        } else if (payload.type === "leave") {
          setApkMeta(null);
        } else if (payload.type === "drop") {
          setApkMeta(null);
          const apk = payload.paths.find((p) =>
            p.toLowerCase().endsWith(".apk")
          );
          if (apk) {
            void openPreflightForPath(apk);
          }
        }
      })
      .then((fn) => {
        if (cancelled) {
          fn();
        } else {
          unlisten = fn;
        }
      })
      .catch(() => {
        // Ignore if native webview drag event unavailable
      });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [inTauri, openPreflightForPath]);

  // Browser fallback drag-and-drop preview outside Tauri
  useEffect(() => {
    if (inTauri) return;

    const onDragEnter = (e: DragEvent) => {
      const meta = extractApkFromDataTransfer(e.dataTransfer);
      if (!meta) return;
      e.preventDefault();
      dragDepthRef.current += 1;
      dragActiveRef.current = true;
      setApkMeta(meta);
    };

    const onDragOver = (e: DragEvent) => {
      if (
        !dragActiveRef.current &&
        !extractApkFromDataTransfer(e.dataTransfer)
      ) {
        return;
      }
      e.preventDefault();
      if (e.dataTransfer) {
        e.dataTransfer.dropEffect = "copy";
      }
    };

    const onDragLeave = (e: DragEvent) => {
      if (dragDepthRef.current === 0) return;
      e.preventDefault();
      dragDepthRef.current = Math.max(0, dragDepthRef.current - 1);
      if (dragDepthRef.current === 0) {
        dragActiveRef.current = false;
        setApkMeta(null);
      }
    };

    const onDrop = (e: DragEvent) => {
      e.preventDefault();
      dragDepthRef.current = 0;
      dragActiveRef.current = false;
      const dropped = extractApkFromDataTransfer(e.dataTransfer);
      setApkMeta(null);
      if (!dropped) return;
      pushToast({
        tone: "info",
        title: "Open desktop app to sideload APKs",
        message: `Detected ${dropped.name}${dropped.size !== null ? ` (${formatBytes(dropped.size)})` : ""}.`,
      });
    };

    const onWindowBlur = () => {
      dragDepthRef.current = 0;
      dragActiveRef.current = false;
      setApkMeta(null);
    };

    window.addEventListener("dragenter", onDragEnter);
    window.addEventListener("dragover", onDragOver);
    window.addEventListener("dragleave", onDragLeave);
    window.addEventListener("drop", onDrop);
    window.addEventListener("blur", onWindowBlur);
    return () => {
      window.removeEventListener("dragenter", onDragEnter);
      window.removeEventListener("dragover", onDragOver);
      window.removeEventListener("dragleave", onDragLeave);
      window.removeEventListener("drop", onDrop);
      window.removeEventListener("blur", onWindowBlur);
    };
  }, [inTauri, pushToast]);

  // Listen to install progress while confirm sheet is open
  useEffect(() => {
    if (!confirmPath || !inTauri) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void onInstallProgress((ev) => {
      if (!cancelled) setProgress(ev);
    }).then((fn) => {
      if (cancelled) fn();
      else unlisten = fn;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [confirmPath, inTauri]);

  const handleInstall = async () => {
    if (!confirmPath || !activeSerial || installing) return;
    setInstalling(true);
    setInspectError(null);
    try {
      const res = await installLocalApk(
        confirmPath,
        allowDowngrade,
        activeSerial
      );
      pushToast({
        tone: "success",
        title: "APK installed",
        message: res.message,
      });
      setConfirmPath(null);
      setPreflight(null);
      setProgress(null);
    } catch (err) {
      const norm = normalizeIpcError(err);
      setInspectError(norm.message);
      pushToast({
        tone: "error",
        title: "APK install failed",
        message: norm.message,
      });
    } finally {
      setInstalling(false);
    }
  };

  const closeSheet = () => {
    if (installing) return;
    setConfirmPath(null);
    setPreflight(null);
    setInspectError(null);
    setProgress(null);
  };

  const tvName = isConnected
    ? formatDeviceLabel(
        telemetry?.props.model ?? activeDevice.model,
        activeDevice.host ?? activeDevice.serial
      )
    : "No TV connected";
  const abi = telemetry?.props.primaryAbi ?? null;

  return (
    <>
      {apkMeta && (
        <div
          role="status"
          aria-live="polite"
          className="fixed inset-0 z-[var(--z-drop-lens)] modal-backdrop flex items-center justify-center p-6 pointer-events-none animate-fade-in"
        >
          <div
            className="liquid-glass w-full max-w-[420px] rounded-[var(--radius-xl)] p-7 text-center animate-scale-in"
            style={{
              boxShadow: "var(--shadow-glass-rim), var(--shadow-modal)",
            }}
          >
            <div className="w-12 h-12 rounded-[var(--radius-lg)] bg-accent-subtle border border-accent-border mx-auto flex items-center justify-center text-accent mb-4">
              <PackageCheck className="w-6 h-6" strokeWidth={1.75} />
            </div>

            <h2 className="text-[16px] font-semibold tracking-tight text-fg-primary">
              Drop APK to inspect & install
            </h2>
            <p className="mt-1 text-[13px] font-mono text-fg-secondary truncate">
              {apkMeta.name}
              {apkMeta.size !== null ? ` · ${formatBytes(apkMeta.size)}` : ""}
            </p>

            <div className="mt-4 pt-4 border-t border-border-subtle flex flex-wrap items-center justify-center gap-2">
              <Badge tone={isConnected ? "safe" : "neutral"} dot>
                <Tv className="w-3 h-3" strokeWidth={1.8} />
                <span>{tvName}</span>
              </Badge>
              {abi && <Badge tone="info">ABI: {abi}</Badge>}
            </div>
          </div>
        </div>
      )}

      <Modal
        open={confirmPath !== null}
        onClose={closeSheet}
        title="Install Local APK"
        description={`Target TV: ${tvName}`}
        titleId="apk-drop-confirm-title"
      >
        <div className="flex flex-col gap-3.5">
          {inspecting && (
            <p className="text-[13px] text-fg-secondary py-2">
              Inspecting APK structure and ABI compatibility…
            </p>
          )}

          {preflight && (
            <div className="rounded-[var(--radius-md)] bg-surface-muted/70 border border-border-default p-3.5 flex flex-col gap-2">
              <div className="flex items-center justify-between gap-2">
                <span className="text-[13px] font-mono font-medium text-fg-primary truncate">
                  {preflight.fileName}
                </span>
                <span className="text-[12px] font-mono text-fg-tertiary tabular shrink-0">
                  {formatBytes(preflight.fileSizeBytes)}
                </span>
              </div>

              <div className="flex items-center gap-2 flex-wrap">
                <Badge tone={preflight.compatible ? "safe" : "protected"} dot>
                  {preflight.compatible ? (
                    <CheckCircle2 className="w-3 h-3" strokeWidth={2} />
                  ) : (
                    <AlertTriangle className="w-3 h-3" strokeWidth={2} />
                  )}
                  {preflight.compatible ? "Compatible" : "ABI mismatch"}
                </Badge>
                {preflight.detectedAbis.length > 0 ? (
                  preflight.detectedAbis.map((a) => (
                    <Badge key={a} tone="neutral">
                      <span className="font-mono">{a}</span>
                    </Badge>
                  ))
                ) : (
                  <Badge tone="info">Universal APK</Badge>
                )}
                {preflight.willTrimCaches && (
                  <Badge tone="caution">Auto-trims cache</Badge>
                )}
              </div>

              <p className="text-[12px] text-fg-secondary leading-snug">
                {preflight.compatibilityNote}
              </p>
            </div>
          )}

          {progress && (
            <div className="flex flex-col gap-1.5">
              <div className="flex items-center justify-between text-[12px]">
                <span className="text-fg-secondary capitalize">
                  {progress.message || progress.phase}
                </span>
                {progress.progressPercent !== null && (
                  <span className="font-mono text-fg-tertiary tabular">
                    {Math.round(progress.progressPercent)}%
                  </span>
                )}
              </div>
              <SegmentedBar
                height="sm"
                ariaLabel="APK installation progress"
                totalPercent={
                  progress.progressPercent ??
                  (progress.phase === "done" ? 100 : 50)
                }
                segments={[
                  {
                    valuePercent:
                      progress.progressPercent ??
                      (progress.phase === "done" ? 100 : 50),
                    color: progress.phase === "error" ? "danger" : "primary",
                  },
                ]}
              />
            </div>
          )}

          {inspectError && (
            <div
              role="alert"
              className="rounded-[var(--radius-sm)] bg-protected-bg border border-protected-border px-3 py-2 text-[12px] text-protected-fg"
            >
              {inspectError}
            </div>
          )}

          {!isConnected && (
            <p className="text-[12px] text-caution-fg">
              Connect a TV first before installing this package.
            </p>
          )}

          <label className="inline-flex items-center gap-2 text-[12px] text-fg-secondary cursor-pointer">
            <input
              type="checkbox"
              checked={allowDowngrade}
              onChange={(e) => setAllowDowngrade(e.target.checked)}
              disabled={installing}
              className="rounded accent-[var(--color-accent)]"
            />
            <span>Allow installing an older version (-d)</span>
          </label>

          <div className="flex items-center justify-end gap-2 pt-1">
            <Button variant="ghost" onClick={closeSheet} disabled={installing}>
              Cancel
            </Button>
            <Button
              variant="primary"
              disabled={
                !isConnected ||
                installing ||
                inspecting ||
                (preflight !== null && !preflight.compatible)
              }
              onClick={() => void handleInstall()}
            >
              {installing ? "Installing…" : "Install APK"}
            </Button>
          </div>
        </div>
      </Modal>
    </>
  );
}
