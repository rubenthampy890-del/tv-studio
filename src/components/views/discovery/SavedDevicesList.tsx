import { useState, type FormEvent } from "react";
import { Check, Pencil, Trash2, Tv, X } from "lucide-react";
import { useDevice } from "../../../hooks/useDevice.tsx";
import { useToast } from "../../../hooks/useToast.tsx";
import {
  formatDeviceLabel,
  formatEndpoint,
  formatRelativeTime,
} from "../../../lib/format.ts";
import { normalizeIpcError } from "../../../lib/ipc.ts";
import type { SavedDevice } from "../../../types/ipc.ts";
import { Badge } from "../../ui/Badge.tsx";
import { Button } from "../../ui/Button.tsx";
import { HairlinePanel, HairlineRow } from "../../ui/HairlinePanel.tsx";

interface SavedDevicesListProps {
  onReconnect: (device: SavedDevice) => Promise<void>;
  reconnectingId: string | null;
}

export function SavedDevicesList({
  onReconnect,
  reconnectingId,
}: SavedDevicesListProps) {
  const {
    activeDevice,
    savedDevices,
    renameSavedDevice,
    forgetSavedDevice,
  } = useDevice();
  const { pushToast } = useToast();

  const [editingId, setEditingId] = useState<string | null>(null);
  const [draftName, setDraftName] = useState("");
  const [confirmForgetId, setConfirmForgetId] = useState<string | null>(null);
  const [busyId, setBusyId] = useState<string | null>(null);

  if (savedDevices.length === 0) return null;

  const startEdit = (dev: SavedDevice) => {
    setEditingId(dev.id);
    setDraftName(dev.nickname);
    setConfirmForgetId(null);
  };

  const submitRename = async (e: FormEvent, id: string) => {
    e.preventDefault();
    const cleaned = draftName.trim();
    if (!cleaned) return;
    setBusyId(id);
    try {
      await renameSavedDevice(id, cleaned);
      setEditingId(null);
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Rename failed",
        message: norm.message,
      });
    } finally {
      setBusyId(null);
    }
  };

  const handleForget = async (id: string) => {
    setBusyId(id);
    try {
      await forgetSavedDevice(id);
      setConfirmForgetId(null);
    } catch (err) {
      const norm = normalizeIpcError(err);
      pushToast({
        tone: "error",
        title: "Could not remove saved TV",
        message: norm.message,
      });
    } finally {
      setBusyId(null);
    }
  };

  return (
    <section className="flex flex-col gap-2">
      <div className="px-0.5 flex items-center justify-between">
        <h2 className="text-[13px] font-semibold text-fg-primary">
          Saved TVs
        </h2>
        <span className="text-[11px] font-mono text-fg-tertiary tabular">
          {savedDevices.length}
        </span>
      </div>

      <HairlinePanel>
        {savedDevices.map((dev) => {
          const isActive =
            activeDevice?.state === "device" &&
            activeDevice.host === dev.host &&
            (activeDevice.port ?? 5555) === dev.port;
          const isEditing = editingId === dev.id;
          const isConfirming = confirmForgetId === dev.id;
          const isBusy = busyId === dev.id || reconnectingId === dev.id;

          return (
            <HairlineRow key={dev.id} interactive>
              <div className="flex items-center gap-3 min-w-0 flex-1">
                <div className="relative w-8 h-8 rounded-[var(--radius-sm)] bg-surface-muted border border-border-subtle flex items-center justify-center text-fg-secondary shrink-0">
                  <Tv className="w-4 h-4" strokeWidth={1.75} />
                  {isActive && (
                    <span
                      className="absolute -bottom-0.5 -right-0.5 w-2 h-2 rounded-full bg-safe-dot ring-2 ring-surface"
                      aria-hidden="true"
                    />
                  )}
                </div>

                <div className="min-w-0 flex-1">
                  {isEditing ? (
                    <form
                      onSubmit={(e) => void submitRename(e, dev.id)}
                      className="flex items-center gap-1.5"
                    >
                      <input
                        type="text"
                        autoFocus
                        value={draftName}
                        onChange={(e) => setDraftName(e.target.value)}
                        aria-label="New TV nickname"
                        className="h-7 px-2 rounded-[6px] bg-input border border-border-focus text-[13px] text-fg-primary min-w-0 flex-1 max-w-[220px]"
                      />
                      <button
                        type="submit"
                        disabled={isBusy || draftName.trim().length === 0}
                        aria-label="Save nickname"
                        className="h-7 w-7 rounded-[6px] bg-accent text-accent-on-solid inline-flex items-center justify-center cursor-pointer disabled:opacity-50"
                      >
                        <Check className="w-3.5 h-3.5" strokeWidth={2} />
                      </button>
                      <button
                        type="button"
                        onClick={() => setEditingId(null)}
                        aria-label="Cancel rename"
                        className="h-7 w-7 rounded-[6px] hover:bg-hover text-fg-secondary inline-flex items-center justify-center cursor-pointer"
                      >
                        <X className="w-3.5 h-3.5" strokeWidth={2} />
                      </button>
                    </form>
                  ) : (
                    <>
                      <div className="flex items-center gap-2 flex-wrap">
                        <span className="text-[13px] font-medium text-fg-primary truncate">
                          {dev.nickname}
                        </span>
                        {isActive && (
                          <Badge tone="safe" dot>
                            Connected
                          </Badge>
                        )}
                      </div>
                      <div className="mt-0.5 flex items-center gap-1.5 text-[11px] font-mono text-fg-tertiary tabular truncate">
                        <span>{formatEndpoint(dev.host, dev.port)}</span>
                        {dev.model && (
                          <>
                            <span aria-hidden="true">·</span>
                            <span className="font-sans truncate">
                              {formatDeviceLabel(dev.model, "")}
                            </span>
                          </>
                        )}
                        <span aria-hidden="true">·</span>
                        <span className="font-sans">
                          {formatRelativeTime(dev.lastSeenIso)}
                        </span>
                      </div>
                    </>
                  )}
                </div>
              </div>

              {!isEditing && (
                <div className="flex items-center gap-1.5 shrink-0">
                  {isConfirming ? (
                    <>
                      <Button
                        variant="danger"
                        size="sm"
                        disabled={isBusy}
                        onClick={() => void handleForget(dev.id)}
                      >
                        Forget
                      </Button>
                      <Button
                        variant="ghost"
                        size="sm"
                        disabled={isBusy}
                        onClick={() => setConfirmForgetId(null)}
                      >
                        Cancel
                      </Button>
                    </>
                  ) : (
                    <>
                      <div
                        className="row-actions flex items-center gap-0.5"
                        data-visible={false}
                      >
                        <Button
                          variant="ghost"
                          size="icon"
                          aria-label={`Rename ${dev.nickname}`}
                          title="Rename"
                          onClick={() => startEdit(dev)}
                        >
                          <Pencil className="w-3.5 h-3.5" strokeWidth={1.75} />
                        </Button>
                        <Button
                          variant="ghost"
                          size="icon"
                          aria-label={`Forget ${dev.nickname}`}
                          title="Forget"
                          onClick={() => setConfirmForgetId(dev.id)}
                        >
                          <Trash2 className="w-3.5 h-3.5" strokeWidth={1.75} />
                        </Button>
                      </div>
                      <Button
                        variant={isActive ? "solid" : "primary"}
                        size="sm"
                        disabled={isBusy}
                        onClick={() => void onReconnect(dev)}
                      >
                        {reconnectingId === dev.id
                          ? "Connecting…"
                          : isActive
                            ? "Open"
                            : "Reconnect"}
                      </Button>
                    </>
                  )}
                </div>
              )}
            </HairlineRow>
          );
        })}
      </HairlinePanel>
    </section>
  );
}
