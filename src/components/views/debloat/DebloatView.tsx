import { memo, useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  Archive,
  History,
  Lock,
  Search,
  ShieldAlert,
} from "lucide-react";
import { useDebouncedValue } from "../../../hooks/useDebouncedValue.ts";
import { useDevice } from "../../../hooks/useDevice.tsx";
import { useToast } from "../../../hooks/useToast.tsx";
import { formatRelativeTime } from "../../../lib/format.ts";
import {
  createDebloatBackup,
  disablePackages,
  enablePackages,
  getDebloatCatalog,
  listDebloatBackups,
  normalizeIpcError,
  onDebloatProgress,
  restoreDebloatBackup,
} from "../../../lib/ipc.ts";
import type {
  DebloatBackupMeta,
  DebloatCatalog,
  DebloatPackageEntry,
  DebloatProgressEvent,
  RiskLevel,
} from "../../../types/ipc.ts";
import { Badge, type BadgeTone } from "../../ui/Badge.tsx";
import { Button } from "../../ui/Button.tsx";
import { HairlinePanel } from "../../ui/HairlinePanel.tsx";
import { Modal } from "../../ui/Modal.tsx";
import { SegmentedBar } from "../../ui/SegmentedBar.tsx";
import { SegmentedControl } from "../../ui/SegmentedControl.tsx";
import { Skeleton } from "../../ui/Skeleton.tsx";

type RiskFilter = "all" | RiskLevel;

const RISK_TONE: Record<RiskLevel, BadgeTone> = {
  safe: "safe",
  caution: "caution",
  protected: "protected",
};

export function DebloatView({
  onGoToDiscovery,
}: {
  onGoToDiscovery: () => void;
}) {
  const { inTauri, activeDevice } = useDevice();
  const { pushToast } = useToast();

  const isConnected = activeDevice?.state === "device";
  const activeSerial = isConnected ? activeDevice.serial : null;

  const [catalog, setCatalog] = useState<DebloatCatalog | null>(null);
  const [backups, setBackups] = useState<DebloatBackupMeta[]>([]);
  const [loading, setLoading] = useState(false);
  const [search, setSearch] = useState("");
  const debouncedSearch = useDebouncedValue(search, 120);
  const [riskFilter, setRiskFilter] = useState<RiskFilter>("all");
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [inspected, setInspected] = useState<DebloatPackageEntry | null>(null);

  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<DebloatProgressEvent | null>(null);
  const [cautionModalOpen, setCautionModalOpen] = useState(false);
  const [backupsModalOpen, setBackupsModalOpen] = useState(false);

  const loadData = useCallback(async () => {
    if (!inTauri) return;
    setLoading(true);
    try {
      const cat = await getDebloatCatalog();
      setCatalog(cat);
      if (cat.packages.length > 0 && !inspected) {
        setInspected(cat.packages[0] ?? null);
      }
      if (activeSerial) {
        const list = await listDebloatBackups(activeSerial);
        setBackups(list);
      }
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "warning",
        title: "Could not load debloat catalog",
        message: norm.message,
      });
    } finally {
      setLoading(false);
    }
  }, [activeSerial, inTauri, inspected, pushToast]);

  useEffect(() => {
    void loadData();
    // Load once when activeSerial / inTauri changes
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeSerial, inTauri]);

  useEffect(() => {
    if (!inTauri) return;
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void onDebloatProgress((ev) => {
      if (!cancelled) setProgress(ev);
    }).then((fn) => {
      if (cancelled) fn();
      else unlisten = fn;
    });
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [inTauri]);

  const filtered = useMemo(() => {
    const q = debouncedSearch.trim().toLowerCase();
    return (catalog?.packages ?? []).filter((pkg) => {
      if (riskFilter !== "all" && pkg.risk !== riskFilter) return false;
      if (!q) return true;
      return (
        pkg.label.toLowerCase().includes(q) ||
        pkg.packageId.toLowerCase().includes(q) ||
        pkg.vendor.toLowerCase().includes(q) ||
        pkg.description.toLowerCase().includes(q)
      );
    });
  }, [catalog, riskFilter, debouncedSearch]);

  const selectedEntries = useMemo(() => {
    if (!catalog) return [];
    return catalog.packages.filter((p) => selectedIds.has(p.packageId));
  }, [catalog, selectedIds]);

  const selectedCaution = useMemo(
    () => selectedEntries.filter((p) => p.risk === "caution"),
    [selectedEntries]
  );

  const toggleSelect = useCallback((pkg: DebloatPackageEntry) => {
    if (pkg.risk === "protected") return;
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(pkg.packageId)) next.delete(pkg.packageId);
      else next.add(pkg.packageId);
      return next;
    });
  }, []);

  const handleCreateBackup = async () => {
    if (!activeSerial || busy) return;
    setBusy(true);
    try {
      const meta = await createDebloatBackup("Manual snapshot", activeSerial);
      setBackups((prev) => [meta, ...prev]);
      pushToast({
        tone: "success",
        title: "Backup snapshot created",
        message: `${meta.enabledCount} enabled · ${meta.disabledCount} disabled`,
      });
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Backup failed",
        message: norm.message,
      });
    } finally {
      setBusy(false);
    }
  };

  const executeDisable = async (confirmCaution: boolean) => {
    if (!activeSerial || selectedIds.size === 0) return;
    setCautionModalOpen(false);
    setBusy(true);
    setProgress(null);
    try {
      const list = Array.from(selectedIds);
      const res = await disablePackages(list, confirmCaution, activeSerial);
      setSelectedIds(new Set());
      const refreshedBackups = await listDebloatBackups(activeSerial);
      setBackups(refreshedBackups);
      pushToast({
        tone: res.failed.length > 0 ? "warning" : "success",
        title: `Paused ${res.succeeded.length} package${res.succeeded.length === 1 ? "" : "s"}`,
        message:
          res.failed.length > 0
            ? `${res.failed.length} failed. Backup saved.`
            : res.backupId
              ? `Auto-backup saved (${res.backupId}).`
              : undefined,
      });
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Debloat failed",
        message: norm.message,
      });
    } finally {
      setBusy(false);
      setProgress(null);
    }
  };

  const handleDisableClick = () => {
    if (selectedCaution.length > 0) {
      setCautionModalOpen(true);
    } else {
      void executeDisable(false);
    }
  };

  const handleReenableSingle = async (pkg: DebloatPackageEntry) => {
    if (!activeSerial || busy) return;
    setBusy(true);
    try {
      const res = await enablePackages([pkg.packageId], activeSerial);
      if (res.failed.length > 0) {
        pushToast({
          tone: "error",
          title: `Could not enable ${pkg.label}`,
          message: res.failed[0]?.message,
        });
      } else {
        pushToast({
          tone: "success",
          title: `Enabled ${pkg.label}`,
        });
      }
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Could not enable package",
        message: norm.message,
      });
    } finally {
      setBusy(false);
    }
  };

  const handleRestoreBackup = async (backupId: string) => {
    if (!activeSerial || busy) return;
    setBusy(true);
    try {
      const res = await restoreDebloatBackup(backupId, activeSerial);
      setBackupsModalOpen(false);
      pushToast({
        tone: res.failed.length > 0 ? "warning" : "success",
        title: "Snapshot restored",
        message: `Re-enabled ${res.succeeded.length} package${res.succeeded.length === 1 ? "" : "s"}.`,
      });
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Restore failed",
        message: norm.message,
      });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="w-full max-w-[var(--content-max-width)] mx-auto px-4 sm:px-6 py-6 flex flex-col gap-4">
      {/* Header */}
      <div className="flex items-start justify-between gap-4 flex-wrap">
        <div>
          <h1 className="text-[20px] font-semibold tracking-tight text-fg-primary">
            Safe Debloat
          </h1>
          <p className="mt-1 text-[13px] text-fg-secondary">
            Pause ad and telemetry services reversibly with <span className="font-mono text-[12px]">pm disable-user --user 0</span>. Critical system apps stay locked.
          </p>
        </div>

        <div className="flex items-center gap-2 shrink-0">
          <Button
            variant="solid"
            size="sm"
            disabled={!isConnected || busy}
            onClick={() => void handleCreateBackup()}
          >
            <Archive className="w-3.5 h-3.5" strokeWidth={1.8} />
            Create Backup
          </Button>
          <Button
            variant="solid"
            size="sm"
            disabled={!isConnected}
            onClick={() => setBackupsModalOpen(true)}
          >
            <History className="w-3.5 h-3.5" strokeWidth={1.8} />
            Backups{backups.length > 0 ? ` (${backups.length})` : ""}
          </Button>
        </div>
      </div>

      {/* Filters */}
      <div className="flex items-center justify-between gap-3 flex-wrap">
        <div className="relative flex-1 min-w-[200px] max-w-[280px]">
          <Search
            className="w-3.5 h-3.5 text-fg-tertiary absolute left-2.5 top-1/2 -translate-y-1/2 pointer-events-none"
            strokeWidth={1.8}
          />
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Search packages…"
            className="w-full h-8 pl-8 pr-3 rounded-[var(--radius-sm)] bg-input border border-border-default text-[12px] text-fg-primary placeholder:text-fg-tertiary"
          />
        </div>

        <SegmentedControl<RiskFilter>
          size="sm"
          ariaLabel="Filter by risk level"
          value={riskFilter}
          onChange={setRiskFilter}
          options={[
            { value: "all", label: "All" },
            { value: "safe", label: "Safe" },
            { value: "caution", label: "Caution" },
            { value: "protected", label: "Protected" },
          ]}
        />
      </div>

      {/* Live Progress */}
      {progress && (
        <div className="rounded-[var(--radius-md)] bg-surface border border-border-default px-4 py-2.5 flex flex-col gap-1.5">
          <div className="flex items-center justify-between text-[12px]">
            <span className="font-mono text-fg-secondary truncate">
              {progress.currentPackage}
            </span>
            <span className="font-mono text-fg-tertiary tabular">
              {progress.completed} / {progress.total}
            </span>
          </div>
          <SegmentedBar
            height="sm"
            ariaLabel="Debloat progress"
            totalPercent={
              progress.total > 0
                ? (progress.completed / progress.total) * 100
                : 0
            }
            segments={[
              {
                valuePercent:
                  progress.total > 0
                    ? (progress.completed / progress.total) * 100
                    : 0,
                color: "primary",
              },
            ]}
          />
        </div>
      )}

      {/* Package List */}
      <HairlinePanel>
        {loading && !catalog ? (
          <div className="p-4 flex flex-col gap-2.5">
            <Skeleton className="h-9 w-full" />
            <Skeleton className="h-9 w-full" />
            <Skeleton className="h-9 w-full" />
          </div>
        ) : filtered.length === 0 ? (
          <div className="px-4 py-8 text-center text-[13px] text-fg-secondary">
            {inTauri
              ? "No packages match your filter."
              : "Open TV Studio as a desktop app to inspect the bundled debloat catalog."}
          </div>
        ) : (
          <div className="max-h-[340px] overflow-y-auto scroll-pane divide-y divide-border-subtle">
            {filtered.map((pkg) => (
              <DebloatPackageRow
                key={pkg.packageId}
                pkg={pkg}
                checked={selectedIds.has(pkg.packageId)}
                inspected={inspected?.packageId === pkg.packageId}
                onInspect={setInspected}
                onToggleSelect={toggleSelect}
              />
            ))}
          </div>
        )}
      </HairlinePanel>

      {/* Contextual Inline Plain-Language Inspector Strip (UAD-ng inspired) */}
      {inspected && (
        <div className="rounded-[var(--radius-lg)] bg-surface border border-border-default px-4 py-3.5 flex flex-col gap-2">
          <div className="flex items-center justify-between gap-3 flex-wrap">
            <div className="flex items-center gap-2">
              <span className="text-[13px] font-semibold text-fg-primary">
                {inspected.label}
              </span>
              <Badge tone={RISK_TONE[inspected.risk]}>
                {inspected.risk}
              </Badge>
              <span className="text-[11px] font-mono text-fg-tertiary">
                {inspected.packageId}
              </span>
            </div>
            {inspected.risk !== "protected" && isConnected && (
              <Button
                variant="ghost"
                size="sm"
                disabled={busy}
                onClick={() => void handleReenableSingle(inspected)}
              >
                Re-enable
              </Button>
            )}
          </div>
          <p className="text-[12px] text-fg-secondary leading-snug">
            {inspected.description}
          </p>
          <p className="text-[12px] leading-snug text-fg-primary">
            <span className="font-medium text-fg-secondary">If paused: </span>
            {inspected.impact}
          </p>
        </div>
      )}

      {/* Batch Action Bar */}
      {selectedIds.size > 0 && (
        <div className="liquid-glass sticky bottom-3 rounded-[var(--radius-full)] px-4 py-2 flex items-center justify-between gap-3 animate-slide-up">
          <span className="text-[13px] font-medium text-fg-primary tabular">
            {selectedIds.size} selected
            {selectedCaution.length > 0 && (
              <span className="ml-2 text-caution-fg text-[12px]">
                ({selectedCaution.length} caution)
              </span>
            )}
          </span>
          <div className="flex items-center gap-2">
            <Button
              variant="ghost"
              size="sm"
              onClick={() => setSelectedIds(new Set())}
              disabled={busy}
            >
              Clear
            </Button>
            {isConnected ? (
              <Button
                variant="danger"
                size="sm"
                disabled={busy}
                onClick={handleDisableClick}
              >
                <ShieldAlert className="w-3.5 h-3.5" strokeWidth={1.85} />
                {busy ? "Pausing…" : "Disable Selected"}
              </Button>
            ) : (
              <Button variant="primary" size="sm" onClick={onGoToDiscovery}>
                Connect TV
              </Button>
            )}
          </div>
        </div>
      )}

      {/* Caution Confirmation Modal */}
      <Modal
        open={cautionModalOpen}
        onClose={() => setCautionModalOpen(false)}
        title="Confirm Caution Packages"
        description="A backup snapshot will be created automatically before pausing anything."
        titleId="debloat-caution-title"
      >
        <div className="flex flex-col gap-3">
          <div className="flex items-start gap-2.5 px-3 py-2.5 rounded-[var(--radius-sm)] bg-caution-bg border border-caution-border text-[12px] text-caution-fg">
            <AlertTriangle className="w-4 h-4 shrink-0 mt-0.5" strokeWidth={1.8} />
            <span>
              You selected {selectedCaution.length} caution-rated package
              {selectedCaution.length === 1 ? "" : "s"}. Pausing them may disable
              optional features like voice search, casting, or Ambient Mode.
            </span>
          </div>
          <div className="text-[11px] font-mono text-fg-secondary flex flex-col gap-1 max-h-[140px] overflow-y-auto">
            {selectedCaution.map((p) => (
              <span key={p.packageId}>
                {p.label} ({p.packageId})
              </span>
            ))}
          </div>
          <div className="flex items-center justify-end gap-2 pt-1">
            <Button
              variant="ghost"
              onClick={() => setCautionModalOpen(false)}
            >
              Cancel
            </Button>
            <Button variant="danger" onClick={() => void executeDisable(true)}>
              Backup & Pause Selected
            </Button>
          </div>
        </div>
      </Modal>

      {/* Backups / Restore Modal */}
      <Modal
        open={backupsModalOpen}
        onClose={() => setBackupsModalOpen(false)}
        title="Restore Snapshots"
        description="Re-enable every package that was active when a snapshot was captured."
        titleId="debloat-backups-title"
      >
        {backups.length === 0 ? (
          <p className="text-[13px] text-fg-secondary py-2">
            No backups yet. TV Studio creates one automatically before pausing
            any package.
          </p>
        ) : (
          <div className="flex flex-col gap-2 max-h-[260px] overflow-y-auto">
            {backups.map((b) => (
              <div
                key={b.id}
                className="flex items-center justify-between gap-3 px-3 py-2.5 rounded-[var(--radius-md)] bg-control-solid border border-control-border"
              >
                <div className="min-w-0">
                  <div className="text-[13px] font-medium text-fg-primary truncate">
                    {b.label}
                  </div>
                  <div className="text-[11px] font-mono text-fg-tertiary tabular">
                    {formatRelativeTime(b.createdAtIso)} · {b.enabledCount}{" "}
                    enabled · {b.disabledCount} disabled
                  </div>
                </div>
                <Button
                  variant="solid"
                  size="sm"
                  disabled={busy}
                  onClick={() => void handleRestoreBackup(b.id)}
                >
                  Restore
                </Button>
              </div>
            ))}
          </div>
        )}
      </Modal>
    </div>
  );
}

const DebloatPackageRow = memo(function DebloatPackageRow({
  pkg,
  checked,
  inspected,
  onInspect,
  onToggleSelect,
}: {
  pkg: DebloatPackageEntry;
  checked: boolean;
  inspected: boolean;
  onInspect: (pkg: DebloatPackageEntry) => void;
  onToggleSelect: (pkg: DebloatPackageEntry) => void;
}) {
  const isLocked = pkg.risk === "protected";
  return (
    <div
      role="row"
      tabIndex={0}
      onClick={() => onInspect(pkg)}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onInspect(pkg);
        }
      }}
      className={`px-4 py-2.5 flex items-center gap-3 cursor-pointer transition-colors duration-140 ${
        inspected ? "bg-selected" : "hover:bg-hover"
      }`}
    >
      {isLocked ? (
        <span
          className="w-4 h-4 inline-flex items-center justify-center text-fg-tertiary shrink-0"
          title="Protected system package"
        >
          <Lock className="w-3.5 h-3.5" strokeWidth={1.9} />
        </span>
      ) : (
        <input
          type="checkbox"
          checked={checked}
          onChange={() => onToggleSelect(pkg)}
          onClick={(e) => e.stopPropagation()}
          aria-label={`Select ${pkg.label}`}
          className="w-4 h-4 rounded accent-[var(--color-accent)] shrink-0 cursor-pointer"
        />
      )}

      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2 flex-wrap">
          <span className="text-[13px] font-medium text-fg-primary truncate">
            {pkg.label}
          </span>
          <Badge tone={RISK_TONE[pkg.risk]}>
            {pkg.risk === "protected"
              ? "Protected"
              : pkg.risk === "caution"
                ? "Caution"
                : "Safe"}
          </Badge>
          <span className="text-[10px] font-mono uppercase text-fg-tertiary">
            {pkg.vendor}
          </span>
        </div>
        <div className="mt-0.5 text-[11px] font-mono text-fg-tertiary truncate">
          {pkg.packageId}
        </div>
      </div>
    </div>
  );
});
