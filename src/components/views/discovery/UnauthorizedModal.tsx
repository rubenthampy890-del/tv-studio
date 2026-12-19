import { useEffect, useState } from "react";
import { RefreshCw, Tv } from "lucide-react";
import { useDevice } from "../../../hooks/useDevice.tsx";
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
  const { connect } = useDevice();
  const [checking, setChecking] = useState(false);

  useEffect(() => {
    if (!open || !host) return;
    let cancelled = false;

    const retry = async () => {
      try {
        setChecking(true);
        const res = await connect({ host, port, mode, setActive: true });
        if (!cancelled && res.state === "device") {
          onApproved();
        }
      } catch {
        // Keep waiting calmly for user to press Allow on TV
      } finally {
        if (!cancelled) {
          setChecking(false);
        }
      }
    };

    const interval = window.setInterval(() => {
      void retry();
    }, 3000);

    return () => {
      cancelled = true;
      window.clearInterval(interval);
    };
  }, [open, host, port, mode, connect, onApproved]);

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
          Look at your TV screen, check{" "}
          <span className="font-medium text-fg-primary">
            &ldquo;Always allow from this computer&rdquo;
          </span>
          , then press <span className="font-medium text-fg-primary">OK</span>.
        </p>
        <div className="text-[12px] font-mono text-fg-tertiary tabular">
          Waiting for {formatEndpoint(host, port)}
        </div>
        <div className="inline-flex items-center gap-1.5 text-[11px] text-fg-tertiary mt-1">
          <RefreshCw
            className={`w-3 h-3 ${checking ? "animate-spin" : ""}`}
            strokeWidth={1.8}
          />
          <span>Checking automatically every 3 seconds…</span>
        </div>
      </div>

      <div className="mt-5 flex justify-end">
        <Button variant="solid" onClick={onClose}>
          Cancel
        </Button>
      </div>
    </Modal>
  );
}
