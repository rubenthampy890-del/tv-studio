import { memo, useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  ExternalLink,
  FolderOpen,
  Package,
  RefreshCw,
  Search,
  ShieldCheck,
} from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useDebouncedValue } from "../../../hooks/useDebouncedValue.ts";
import { useDevice } from "../../../hooks/useDevice.tsx";
import { useToast } from "../../../hooks/useToast.tsx";
import { pickApkFile } from "../../../lib/dialogs.ts";
import { formatBytes } from "../../../lib/format.ts";
import {
  checkAppHubUpdates,
  disablePackages,
  downloadAndInstallApp,
  enablePackages,
  fetchAppHubCatalog,
  inspectLocalApk,
  installLocalApk,
  normalizeIpcError,
  onInstallProgress,
  listInstalledPackages,
} from "../../../lib/ipc.ts";
import type {
  ApkPreflightInfo,
  AppHubEntry,
  AppHubReleaseInfo,
  InstallProgressEvent,
  InstalledPackage,
} from "../../../types/ipc.ts";
import { Badge } from "../../ui/Badge.tsx";
import { Button } from "../../ui/Button.tsx";
import { HairlinePanel, HairlineRow } from "../../ui/HairlinePanel.tsx";
import { Modal } from "../../ui/Modal.tsx";
import { SegmentedBar } from "../../ui/SegmentedBar.tsx";
import { SegmentedControl } from "../../ui/SegmentedControl.tsx";
import { Skeleton } from "../../ui/Skeleton.tsx";

type AppsTab = "hub" | "installed" | "sideload";

function safeOpenExternal(url: string) {
  try {
    const parsed = new URL(url);
    if (parsed.protocol === "https:" || parsed.protocol === "http:") {
      void openUrl(url).catch(() => {});
    }
  } catch {
    // Reject invalid URLs
  }
}

export function AppsView({
  onGoToDiscovery,
}: {
  onGoToDiscovery: () => void;
}) {
  const { inTauri, activeDevice } = useDevice();
  const { pushToast } = useToast();

  const isConnected = activeDevice?.state === "device";
  const activeSerial = isConnected ? activeDevice.serial : null;

  const [tab, setTab] = useState<AppsTab>("hub");
  const [search, setSearch] = useState("");
  const debouncedSearch = useDebouncedValue(search, 120);
  const [categoryFilter, setCategoryFilter] = useState("all");
  const [includeDisabled, setIncludeDisabled] = useState(true);

  // App Hub state
  const [catalogApps, setCatalogApps] = useState<AppHubEntry[]>([]);
  const [releases, setReleases] = useState<Map<string, AppHubReleaseInfo>>(
    new Map()
  );
  const [hubLoading, setHubLoading] = useState(false);
  const [checkingUpdates, setCheckingUpdates] = useState(false);
  const [installingAppId, setInstallingAppId] = useState<string | null>(null);
  const [progress, setProgress] = useState<InstallProgressEvent | null>(null);

  // Installed packages state
  const [packages, setPackages] = useState<InstalledPackage[]>([]);
  const [pkgsLoading, setPkgsLoading] = useState(false);
  const [togglingPkg, setTogglingPkg] = useState<string | null>(null);
  const [pendingCautionPkg, setPendingCautionPkg] =
    useState<InstalledPackage | null>(null);

  // Sideload state
  const [selectedApkPath, setSelectedApkPath] = useState<string | null>(null);
  const [preflight, setPreflight] = useState<ApkPreflightInfo | null>(null);
  const [sideloadBusy, setSideloadBusy] = useState(false);
  const [allowDowngrade, setAllowDowngrade] = useState(false);
  const [sideloadError, setSideloadError] = useState<string | null>(null);

  useEffect(() => {
    if (!inTauri) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void onInstallProgress((ev) => {
      if (cancelled) return;
      if (ev.phase === "done" || ev.phase === "error") {
        setProgress(null);
      } else {
        setProgress(ev);
      }
    }).then((fn) => {
      if (cancelled) fn();
      else unlisten = fn;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [inTauri]);

  const loadCatalog = useCallback(async () => {
    if (!inTauri) return;
    setHubLoading(true);
    try {
      const cat = await fetchAppHubCatalog();
      setCatalogApps(cat.apps);
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "warning",
        title: "Could not load App Hub catalog",
        message: norm.message,
      });
    } finally {
      setHubLoading(false);
    }
  }, [inTauri, pushToast]);

  const loadInstalled = useCallback(async () => {
    if (!inTauri || !activeSerial) return;
    setPkgsLoading(true);
    try {
      const list = await listInstalledPackages(includeDisabled, activeSerial);
      setPackages(list);
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Failed to list installed apps",
        message: norm.message,
      });
    } finally {
      setPkgsLoading(false);
    }
  }, [activeSerial, inTauri, includeDisabled, pushToast]);

  useEffect(() => {
    void loadCatalog();
  }, [loadCatalog]);

  useEffect(() => {
    if (tab === "installed" && isConnected) {
      void loadInstalled();
    }
  }, [tab, isConnected, loadInstalled]);

  const handleCheckUpdates = async () => {
    if (!inTauri || checkingUpdates) return;
    setCheckingUpdates(true);
    try {
      const results = await checkAppHubUpdates(null, activeSerial);
      const map = new Map<string, AppHubReleaseInfo>();
      for (const r of results) map.set(r.appId, r);
      setReleases(map);
      pushToast({
        tone: "success",
        title: "Releases refreshed",
        message: `Checked ${results.length} upstream app feeds.`,
      });
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Release check failed",
        message: norm.message,
      });
    } finally {
      setCheckingUpdates(false);
    }
  };

  const handleHubInstall = async (
    app: AppHubEntry,
    rel: AppHubReleaseInfo
  ) => {
    const asset = rel.matchedAsset;
    if (!activeSerial || !asset) return;
    setInstallingAppId(app.id);
    setProgress(null);
    try {
      const res = await downloadAndInstallApp(
        app.id,
        asset.downloadUrl,
        asset.sha256,
        activeSerial
      );
      pushToast({
        tone: "success",
        title: `${app.name} installed`,
        message: res.message,
      });
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: `Could not install ${app.name}`,
        message: norm.message,
      });
    } finally {
      setInstallingAppId(null);
    }
  };

  const executeTogglePackage = async (
    pkg: InstalledPackage,
    confirmCaution: boolean
  ) => {
    if (!activeSerial || pkg.risk === "protected") return;
    setTogglingPkg(pkg.packageName);
    try {
      if (pkg.enabled) {
        const res = await disablePackages(
          [pkg.packageName],
          confirmCaution,
          activeSerial
        );
        if (res.failed.length > 0) {
          pushToast({
            tone: "error",
            title: "Could not pause app",
            message: res.failed[0]?.message,
          });
        } else {
          pushToast({
            tone: "info",
            title: `Paused ${pkg.label ?? pkg.packageName}`,
            message: res.backupId ? `Backup saved (${res.backupId})` : undefined,
          });
        }
      } else {
        const res = await enablePackages([pkg.packageName], activeSerial);
        if (res.failed.length > 0) {
          pushToast({
            tone: "error",
            title: "Could not re-enable app",
            message: res.failed[0]?.message,
          });
        } else {
          pushToast({
            tone: "success",
            title: `Enabled ${pkg.label ?? pkg.packageName}`,
          });
        }
      }
      await loadInstalled();
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Action failed",
        message: norm.message,
      });
    } finally {
      setTogglingPkg(null);
    }
  };

  const handleTogglePackage = useCallback((pkg: InstalledPackage) => {
    if (pkg.risk === "protected") return;
    if (pkg.enabled && pkg.risk === "caution") {
      setPendingCautionPkg(pkg);
      return;
    }
    void executeTogglePackage(pkg, false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeSerial, loadInstalled]);

  const handlePickApk = async () => {
    setSideloadError(null);
    try {
      const filePath = await pickApkFile();
      if (!filePath) return;
      setSelectedApkPath(filePath);
      setPreflight(null);
      setSideloadBusy(true);
      const info = await inspectLocalApk(filePath, activeSerial);
      setPreflight(info);
    } catch (err) {
      const norm = normalizeIpcError(err);
      setSideloadError(norm.message);
    } finally {
      setSideloadBusy(false);
    }
  };

  const handleInstallSelectedApk = async () => {
    if (!selectedApkPath || !activeSerial) return;
    setSideloadBusy(true);
    setSideloadError(null);
    setProgress(null);
    try {
      const res = await installLocalApk(
        selectedApkPath,
        allowDowngrade,
        activeSerial
      );
      pushToast({
        tone: "success",
        title: "APK installed",
        message: res.message,
      });
      setSelectedApkPath(null);
      setPreflight(null);
      setProgress(null);
    } catch (err) {
      const norm = normalizeIpcError(err);
      setSideloadError(norm.message);
      setProgress(null);
    } finally {
      setSideloadBusy(false);
    }
  };

  const categories = useMemo(() => {
    const set = new Set<string>(["all"]);
    for (const app of catalogApps) set.add(app.category);
    return Array.from(set);
  }, [catalogApps]);

  const filteredHub = useMemo(() => {
    const q = debouncedSearch.trim().toLowerCase();
    return catalogApps.filter((app) => {
      if (categoryFilter !== "all" && app.category !== categoryFilter) {
        return false;
      }
      if (!q) return true;
      return (
        app.name.toLowerCase().includes(q) ||
        app.summary.toLowerCase().includes(q) ||
        app.packageId.toLowerCase().includes(q)
      );
    });
  }, [catalogApps, categoryFilter, debouncedSearch]);

  const filteredInstalled = useMemo(() => {
    const q = debouncedSearch.trim().toLowerCase();
    return packages.filter((pkg) => {
      if (!q) return true;
      return (
        pkg.packageName.toLowerCase().includes(q) ||
        (pkg.label?.toLowerCase().includes(q) ?? false)
      );
    });
  }, [packages, debouncedSearch]);

  return (
    <div className="w-full max-w-[var(--content-max-width)] mx-auto px-4 sm:px-6 py-6 flex flex-col gap-5">
      {/* Header */}
      <div className="flex items-start justify-between gap-4 flex-wrap">
        <div>
          <h1 className="text-[20px] font-semibold tracking-tight text-fg-primary">
            Apps & Sideload
          </h1>
          <p className="mt-1 text-[13px] text-fg-secondary">
            Install curated TV apps from official releases, manage installed packages, or drop any local APK.
          </p>
        </div>

        <SegmentedControl<AppsTab>
          ariaLabel="Apps section"
          value={tab}
          onChange={setTab}
          options={[
            { value: "hub", label: "App Hub" },
            { value: "installed", label: "Installed" },
            { value: "sideload", label: "Sideload APK" },
          ]}
        />
      </div>

      {/* Live Install Progress Strip */}
      {progress && progress.phase !== "done" && (
        <div className="rounded-[var(--radius-md)] bg-surface border border-border-default px-4 py-3 flex flex-col gap-1.5">
          <div className="flex items-center justify-between text-[12px]">
            <span className="font-medium text-fg-primary">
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
            ariaLabel="Install progress"
            totalPercent={progress.progressPercent ?? 45}
            segments={[
              {
                valuePercent: progress.progressPercent ?? 45,
                color: progress.phase === "error" ? "danger" : "primary",
              },
            ]}
          />
        </div>
      )}

      {/* TAB: APP HUB */}
      {tab === "hub" && (
        <div className="flex flex-col gap-3">
          <div className="flex items-center justify-between gap-2.5 flex-wrap">
            <div className="relative flex-1 min-w-[200px] max-w-[300px]">
              <Search
                className="w-3.5 h-3.5 text-fg-tertiary absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none"
                strokeWidth={1.8}
              />
              <input
                type="text"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Search App Hub…"
                className="w-full h-8 pl-8 pr-3 rounded-[var(--radius-sm)] bg-input border border-border-default text-[12px] text-fg-primary placeholder:text-fg-tertiary"
              />
            </div>

            <div className="flex items-center gap-2 flex-wrap">
              <div className="flex items-center gap-1 flex-wrap">
                {categories.map((cat) => (
                  <button
                    key={cat}
                    type="button"
                    onClick={() => setCategoryFilter(cat)}
                    className={`h-7 px-2.5 rounded-full text-[11px] font-medium capitalize cursor-pointer border transition-colors ${
                      categoryFilter === cat
                        ? "bg-nav-active border-border-strong text-fg-primary"
                        : "bg-transparent border-transparent text-fg-secondary hover:bg-hover"
                    }`}
                  >
                    {cat.replace(/-/g, " ")}
                  </button>
                ))}
              </div>
              <Button
                variant="solid"
                size="sm"
                disabled={!inTauri || checkingUpdates}
                onClick={() => void handleCheckUpdates()}
              >
                <RefreshCw
                  className={`w-3.5 h-3.5 ${checkingUpdates ? "animate-spin" : ""}`}
                  strokeWidth={1.8}
                />
                {checkingUpdates ? "Checking…" : "Check Releases"}
              </Button>
            </div>
          </div>

          <HairlinePanel>
            {hubLoading ? (
              <div className="p-4 flex flex-col gap-3">
                <Skeleton className="h-12 w-full" />
                <Skeleton className="h-12 w-full" />
              </div>
            ) : filteredHub.length === 0 ? (
              <div className="px-4 py-8 text-center text-[13px] text-fg-secondary">
                {inTauri
                  ? "No catalog apps match your filter."
                  : "Open TV Studio as a desktop app to browse the bundled App Hub."}
              </div>
            ) : (
              filteredHub.map((app) => {
                const rel = releases.get(app.id);
                const asset = rel?.matchedAsset ?? null;
                const isInstalling = installingAppId === app.id;
                const canInstall =
                  isConnected &&
                  app.hasGithubReleaseApks && !app.needsVerification &&
                  asset !== null &&
                  !rel?.error;

                return (
                  <HairlineRow key={app.id} interactive className="items-start">
                    <div className="flex items-start gap-3 min-w-0 flex-1">
                      <div className="w-8 h-8 rounded-[var(--radius-sm)] bg-surface-muted border border-border-subtle flex items-center justify-center text-fg-secondary shrink-0 mt-0.5">
                        <Package className="w-4 h-4" strokeWidth={1.75} />
                      </div>
                      <div className="min-w-0 flex-1">
                        <div className="flex items-center gap-2 flex-wrap">
                          <span className="text-[13px] font-semibold text-fg-primary">
                            {app.name}
                          </span>
                          <Badge tone="neutral">{app.license}</Badge>
                          {rel?.tagName && (
                            <Badge tone="info">
                              <span className="font-mono">{rel.tagName}</span>
                            </Badge>
                          )}
                          {asset?.matchedAbi && (
                            <Badge tone="safe">
                              <span className="font-mono">{asset.matchedAbi}</span>
                            </Badge>
                          )}
                          {asset?.sha256 && (
                            <Badge tone="safe">
                              <ShieldCheck className="w-3 h-3" strokeWidth={2} />
                              SHA-256 available
                            </Badge>
                          )}
                        </div>
                        <p className="mt-0.5 text-[12px] text-fg-secondary leading-snug">
                          {app.summary}
                        </p>
                        <div className="mt-1 text-[11px] font-mono text-fg-tertiary truncate">
                          {app.packageId}
                          {asset?.sizeBytes
                            ? ` · ${formatBytes(asset.sizeBytes)}`
                            : ""}
                        </div>
                        {rel?.error && (
                          <div className="mt-1 text-[11px] text-caution-fg">
                            {rel.error}
                          </div>
                        )}
                      </div>
                    </div>

                    <div className="flex items-center gap-1.5 shrink-0">
                      <Button
                        variant="ghost"
                        size="icon"
                        aria-label={`Open ${app.name} official page`}
                        title="Open official page"
                        onClick={() => safeOpenExternal(app.officialDownloadUrl)}
                      >
                        <ExternalLink className="w-3.5 h-3.5" strokeWidth={1.8} />
                      </Button>
                      {app.hasGithubReleaseApks && !app.needsVerification ? (
                        <Button
                          variant={canInstall ? "primary" : "solid"}
                          size="sm"
                          disabled={!canInstall || isInstalling}
                          onClick={() =>
                            rel ? void handleHubInstall(app, rel) : undefined
                          }
                        >
                          <Download className="w-3.5 h-3.5" strokeWidth={1.8} />
                          {isInstalling
                            ? "Installing…"
                            : asset
                              ? "Install"
                              : "Check first"}
                        </Button>
                      ) : (
                        <Button
                          variant="solid"
                          size="sm"
                          onClick={() =>
                            safeOpenExternal(app.officialDownloadUrl)
                          }
                        >
                          Get APK
                        </Button>
                      )}
                    </div>
                  </HairlineRow>
                );
              })
            )}
          </HairlinePanel>
        </div>
      )}

      {/* TAB: INSTALLED PACKAGES */}
      {tab === "installed" && (
        <div className="flex flex-col gap-3">
          {!isConnected ? (
            <HairlinePanel>
              <div className="px-6 py-8 text-center flex flex-col items-center gap-2">
                <p className="text-[13px] text-fg-secondary">
                  Connect a TV to inspect installed and disabled apps.
                </p>
                <Button variant="primary" size="sm" onClick={onGoToDiscovery}>
                  Connect TV
                </Button>
              </div>
            </HairlinePanel>
          ) : (
            <>
              <div className="flex items-center justify-between gap-2.5 flex-wrap">
                <div className="relative flex-1 min-w-[200px] max-w-[300px]">
                  <Search
                    className="w-3.5 h-3.5 text-fg-tertiary absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none"
                    strokeWidth={1.8}
                  />
                  <input
                    type="text"
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                    placeholder="Filter packages…"
                    className="w-full h-8 pl-8 pr-3 rounded-[var(--radius-sm)] bg-input border border-border-default text-[12px] text-fg-primary placeholder:text-fg-tertiary"
                  />
                </div>
                <div className="flex items-center gap-3">
                  <label className="inline-flex items-center gap-1.5 text-[12px] text-fg-secondary cursor-pointer">
                    <input
                      type="checkbox"
                      checked={includeDisabled}
                      onChange={(e) => setIncludeDisabled(e.target.checked)}
                      className="rounded accent-[var(--color-accent)]"
                    />
                    Show disabled
                  </label>
                  <Button
                    variant="solid"
                    size="sm"
                    disabled={pkgsLoading}
                    onClick={() => void loadInstalled()}
                  >
                    <RefreshCw
                      className={`w-3.5 h-3.5 ${pkgsLoading ? "animate-spin" : ""}`}
                      strokeWidth={1.8}
                    />
                    Refresh
                  </Button>
                </div>
              </div>

              <HairlinePanel>
                {pkgsLoading && packages.length === 0 ? (
                  <div className="p-4 flex flex-col gap-2.5">
                    <Skeleton className="h-9 w-full" />
                    <Skeleton className="h-9 w-full" />
                    <Skeleton className="h-9 w-full" />
                  </div>
                ) : filteredInstalled.length === 0 ? (
                  <div className="px-4 py-8 text-center text-[13px] text-fg-secondary">
                    No packages found.
                  </div>
                ) : (
                  filteredInstalled.map((pkg) => (
                    <InstalledPackageRow
                      key={pkg.packageName}
                      pkg={pkg}
                      busy={togglingPkg === pkg.packageName}
                      onToggle={handleTogglePackage}
                    />
                  ))
                )}
              </HairlinePanel>
            </>
          )}
        </div>
      )}

      {/* TAB: SIDELOAD APK */}
      {tab === "sideload" && (
        <HairlinePanel>
          <div className="px-6 py-8 flex flex-col items-center text-center gap-3">
            <div className="w-11 h-11 rounded-[var(--radius-lg)] bg-accent-subtle border border-accent-border flex items-center justify-center text-accent">
              <FolderOpen className="w-5 h-5" strokeWidth={1.75} />
            </div>
            <div>
              <h2 className="text-[15px] font-semibold text-fg-primary">
                Sideload a local APK
              </h2>
              <p className="mt-1 text-[12px] text-fg-secondary max-w-[400px]">
                Drop an <span className="font-mono">.apk</span> anywhere on the
                window or browse below. We inspect native ABIs and free storage
                before installing.
              </p>
            </div>
            <Button
              variant="primary"
              disabled={!inTauri || sideloadBusy}
              onClick={() => void handlePickApk()}
            >
              Choose APK File…
            </Button>
          </div>

          {preflight && (
            <div className="px-5 py-4 bg-surface-muted/40 flex flex-col gap-3">
              <div className="flex items-center justify-between gap-2 flex-wrap">
                <div className="flex items-center gap-2 min-w-0">
                  <span className="text-[13px] font-mono font-semibold text-fg-primary truncate">
                    {preflight.fileName}
                  </span>
                  <span className="text-[12px] font-mono text-fg-tertiary tabular">
                    {formatBytes(preflight.fileSizeBytes)}
                  </span>
                </div>
                <Badge tone={preflight.compatible ? "safe" : "protected"} dot>
                  {preflight.compatible ? (
                    <CheckCircle2 className="w-3 h-3" strokeWidth={2} />
                  ) : (
                    <AlertTriangle className="w-3 h-3" strokeWidth={2} />
                  )}
                  {preflight.compatible ? "Compatible" : "Incompatible ABI"}
                </Badge>
              </div>
              <p className="text-[12px] text-fg-secondary">
                {preflight.compatibilityNote}
              </p>
              <div className="flex items-center justify-between gap-3 flex-wrap">
                <label className="inline-flex items-center gap-2 text-[12px] text-fg-secondary cursor-pointer">
                  <input
                    type="checkbox"
                    checked={allowDowngrade}
                    onChange={(e) => setAllowDowngrade(e.target.checked)}
                    className="rounded accent-[var(--color-accent)]"
                  />
                  Allow downgrade (-d)
                </label>
                <Button
                  variant="primary"
                  size="sm"
                  disabled={
                    !isConnected || !preflight.compatible || sideloadBusy
                  }
                  onClick={() => void handleInstallSelectedApk()}
                >
                  {sideloadBusy ? "Installing…" : "Install APK"}
                </Button>
              </div>
            </div>
          )}

          {sideloadError && (
            <div
              role="alert"
              className="px-5 py-3 text-[12px] text-protected-fg bg-protected-bg"
            >
              {sideloadError}
            </div>
          )}
        </HairlinePanel>
      )}

      {/* Caution Confirmation Modal for pausing caution-rated installed packages */}
      <Modal
        open={pendingCautionPkg !== null}
        onClose={() => setPendingCautionPkg(null)}
        title="Confirm Pause Caution Package"
        description="A backup snapshot will be created automatically before pausing."
        titleId="apps-caution-confirm-title"
      >
        {pendingCautionPkg && (
          <div className="flex flex-col gap-3">
            <div className="flex items-start gap-2.5 px-3 py-2.5 rounded-[var(--radius-sm)] bg-caution-bg border border-caution-border text-[12px] text-caution-fg">
              <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5" strokeWidth={1.8} />
              <span>
                <span className="font-semibold">
                  {pendingCautionPkg.label ?? pendingCautionPkg.packageName}
                </span>{" "}
                is rated caution. Pausing it may affect optional TV features such as
                voice search, casting, or Ambient Mode.
              </span>
            </div>
            <div className="text-[11px] font-mono text-fg-tertiary">
              {pendingCautionPkg.packageName}
            </div>
            <div className="flex items-center justify-end gap-2 pt-1">
              <Button
                variant="ghost"
                onClick={() => setPendingCautionPkg(null)}
              >
                Cancel
              </Button>
              <Button
                variant="danger"
                onClick={() => {
                  const target = pendingCautionPkg;
                  setPendingCautionPkg(null);
                  void executeTogglePackage(target, true);
                }}
              >
                Backup & Pause
              </Button>
            </div>
          </div>
        )}
      </Modal>
    </div>
  );
}

const InstalledPackageRow = memo(function InstalledPackageRow({
  pkg,
  busy,
  onToggle,
}: {
  pkg: InstalledPackage;
  busy: boolean;
  onToggle: (pkg: InstalledPackage) => void;
}) {
  return (
    <HairlineRow interactive>
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2 flex-wrap">
          <span className="text-[13px] font-medium text-fg-primary truncate">
            {pkg.label ?? pkg.packageName}
          </span>
          <Badge tone={pkg.enabled ? "safe" : "neutral"} dot>
            {pkg.enabled ? "Enabled" : "Disabled"}
          </Badge>
          {pkg.isSystem && <Badge tone="neutral">System</Badge>}
          {pkg.risk === "protected" && <Badge tone="protected">Locked</Badge>}
        </div>
        <div className="mt-0.5 text-[11px] font-mono text-fg-tertiary truncate">
          {pkg.packageName}
          {pkg.versionName ? ` · v${pkg.versionName}` : ""}
        </div>
      </div>
      <Button
        variant={pkg.enabled ? "ghost" : "solid"}
        size="sm"
        disabled={pkg.risk === "protected" || busy}
        onClick={() => onToggle(pkg)}
      >
        {busy ? "Working…" : pkg.enabled ? "Pause" : "Enable"}
      </Button>
    </HairlineRow>
  );
});
