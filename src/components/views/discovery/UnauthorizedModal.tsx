import { useEffect, useRef, useState } from "react";
import { RefreshCw, Tv } from "lucide-react";
import { useDevice } from "../../../hooks/useDevice.tsx";
import { listAdbDevices, normalizeIpcError } from "../../../lib/ipc.ts";
import { formatEndpoint } from "../../../lib/format.ts";
import type { ConnectionMode } from "../../../types/ipc.ts";
import { Button } from "../../ui/Button.tsx";
import { Modal } from "../../ui/Modal.tsx";

interface UnauthorizedModalProps {
  open: boolean;
  host: string;
  port: number;
  mode: ConnectionMode;
  onClose: () => void;
  onApproved: () => void;
}

export function UnauthorizedModal({
  open,
  host,
  port,
  mode,
  onClose,
  onApproved,
}: UnauthorizedModalProps) {
  const { switchActive, saveDeviceEntry, savedDevices } = useDevice();
  const [error, setError] = useState("");
  const approved = useRef(onApproved);
  useEffect(() => { approved.current = onApproved; }, [onApproved]);
  const nickname = savedDevices.find(d => d.host === host && d.port === port)?.nickname;

  useEffect(() => {
    if (!open || !host) return;
    setError("");
    let cancelled = false;
    let timer: number;
    const deadline = Date.now() + 60000;
    const endpoint = formatEndpoint(host, port);

    async function check() {
      try {
        const devices = await listAdbDevices();
        if (cancelled) return;
        const tv = devices.find(d => d.serial === endpoint);
        if (tv?.state === "device") {
          const active = await switchActive(tv.serial);
          if (cancelled) return;
          if (active.state === "device") {
            await saveDeviceEntry({
              host, port, lastMode: mode, model: tv.model,
              nickname: nickname || tv.model || `TV (${host})`,
            }).catch(() => {});
            if (!cancelled) approved.current();
            return;
          }
        }
        if (Date.now() >= deadline) {
          setError("Approval timed out. Check debugging on the TV, then close this window and connect again.");
          return;
        }
        timer = window.setTimeout(check, 1500);
      } catch (err) {
        if (!cancelled) setError(normalizeIpcError(err).message);
      }
    }
    void check();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [open, host, port, mode, switchActive, saveDeviceEntry, nickname]);

  return (
    <Modal
      open={open}
      onClose={onClose}
      title="Approve connection on your TV"
      titleId="unauthorized-modal-title"
      maxWidthClass="max-w-[400px]"
    >
      <div className="flex flex-col items-center text-center gap-3 py-1">
        <div className="w-12 h-12 rounded-[var(--radius-lg)] bg-caution-bg border border-caution-border flex items-center justify-center text-caution-fg">
          <Tv className="w-6 h-6" strokeWidth={1.75} />
        </div>
        <p className="text-[13px] leading-relaxed text-fg-secondary">
          Select Allow or OK on the TV’s debugging prompt. Choose “Always allow from this computer” only if you trust this computer.
        </p>
        {error ? (
          <p role="alert" className="text-[12px] text-protected-fg">{error}</p>
        ) : (
          <div role="status" className="inline-flex items-center gap-2 text-[12px] text-fg-secondary">
            <RefreshCw className="w-3 h-3 animate-spin" />
            Waiting for approval on {host}
          </div>
        )}
      </div>

      <div className="mt-5 flex justify-end">
        <Button variant="solid" onClick={onClose}>
          Cancel
        </Button>
      </div>
    </Modal>
  );
}
