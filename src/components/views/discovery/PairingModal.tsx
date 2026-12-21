import {
  useEffect,
  useRef,
  useState,
  type ClipboardEvent,
  type FormEvent,
  type KeyboardEvent,
} from "react";
import { AlertCircle, ShieldCheck } from "lucide-react";
import { useDevice } from "../../../hooks/useDevice.tsx";
import { useToast } from "../../../hooks/useToast.tsx";
import { isValidHost, parsePort } from "../../../lib/format.ts";
import { normalizeIpcError, pairDevice } from "../../../lib/ipc.ts";
import { Button } from "../../ui/Button.tsx";
import { Modal } from "../../ui/Modal.tsx";

interface PairingModalProps {
  open: boolean;
  onClose: () => void;
  initialHost: string;
  initialPairingPort: number | null;
  initialConnectPort: number | null;
  initialNickname: string;
  onConnected: () => void;
}

const EMPTY_DIGITS = ["", "", "", "", "", ""];

export function PairingModal({
  open,
  onClose,
  initialHost,
  initialPairingPort,
  initialConnectPort,
  initialNickname,
  onConnected,
}: PairingModalProps) {
  const { connect } = useDevice();
  const { pushToast } = useToast();

  const [host, setHost] = useState(initialHost);
  const [pairingPort, setPairingPort] = useState(
    initialPairingPort ? String(initialPairingPort) : ""
  );
  const [connectPort, setConnectPort] = useState(
    initialConnectPort ? String(initialConnectPort) : ""
  );
  const [nickname, setNickname] = useState(initialNickname);
  const [paired, setPaired] = useState(false);
  const [digits, setDigits] = useState<string[]>(EMPTY_DIGITS);
  const [submitting, setSubmitting] = useState(false);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const digitRefs = useRef<Array<HTMLInputElement | null>>([]);

  useEffect(() => {
    if (!open) return;
    setHost(initialHost);
    setPairingPort(initialPairingPort ? String(initialPairingPort) : "");
    setConnectPort(initialConnectPort ? String(initialConnectPort) : "");
    setNickname(initialNickname);
    setDigits(EMPTY_DIGITS);
    setErrorMessage(null);
    setPaired(false);
    const id = window.setTimeout(() => {
      if (initialHost && initialPairingPort) {
        digitRefs.current[0]?.focus();
      }
    }, 60);
    return () => window.clearTimeout(id);
  }, [open, initialHost, initialPairingPort, initialConnectPort, initialNickname]);

  const code = digits.join("");

  const handleDigitChange = (index: number, raw: string) => {
    const clean = raw.replace(/\D/g, "");
    setErrorMessage(null);
    if (clean.length === 0) {
      setDigits((prev) => {
        const next = [...prev];
        next[index] = "";
        return next;
      });
      return;
    }

    if (clean.length > 1) {
      const chars = clean.slice(0, 6).split("");
      setDigits((prev) => {
        const next = [...prev];
        chars.forEach((ch, offset) => {
          const targetIdx = index + offset;
          if (targetIdx < 6) {
            next[targetIdx] = ch;
          }
        });
        return next;
      });
      const focusIdx = Math.min(5, index + chars.length);
      digitRefs.current[focusIdx]?.focus();
      return;
    }

    setDigits((prev) => {
      const next = [...prev];
      next[index] = clean;
      return next;
    });
    if (index < 5) {
      digitRefs.current[index + 1]?.focus();
    }
  };

  const handleDigitKeyDown = (
    index: number,
    event: KeyboardEvent<HTMLInputElement>
  ) => {
    if (event.key === "Backspace" && !digits[index] && index > 0) {
      event.preventDefault();
      digitRefs.current[index - 1]?.focus();
    } else if (event.key === "ArrowLeft" && index > 0) {
      event.preventDefault();
      digitRefs.current[index - 1]?.focus();
    } else if (event.key === "ArrowRight" && index < 5) {
      event.preventDefault();
      digitRefs.current[index + 1]?.focus();
    }
  };

  const handlePaste = (event: ClipboardEvent<HTMLInputElement>) => {
    const pasted = event.clipboardData.getData("text").replace(/\D/g, "");
    if (pasted.length === 0) return;
    event.preventDefault();
    const chars = pasted.slice(0, 6).split("");
    setDigits(() => {
      const next = ["", "", "", "", "", ""];
      chars.forEach((ch, i) => {
        next[i] = ch;
      });
      return next;
    });
    setErrorMessage(null);
    const focusIdx = Math.min(5, Math.max(0, chars.length - 1));
    digitRefs.current[focusIdx]?.focus();
  };

  const handleSubmit = async (e: FormEvent) => {
    e.preventDefault();
    setErrorMessage(null);

    const trimmedHost = host.trim();
    const parsedPairPort = parsePort(pairingPort);
    const parsedConnPort = connectPort.trim() ? parsePort(connectPort) : null;

    if (!isValidHost(trimmedHost)) {
      setErrorMessage("Enter a valid TV IP address or hostname.");
      return;
    }
    if (!paired && (!parsedPairPort || code.length !== 6)) {
      setErrorMessage("Enter the temporary pairing port and all six digits shown together on the TV.");
      return;
    }
    if ((paired || connectPort.trim()) && !parsedConnPort) {
      setErrorMessage("Enter the connection port from the main Wireless debugging screen.");
      return;
    }
    if (parsedPairPort && parsedConnPort === parsedPairPort) {
      setErrorMessage("Pairing and connection use different ports. Check the main Wireless debugging screen.");
      return;
    }

    setSubmitting(true);
    try {
      if (!paired && parsedPairPort) {
        const result = await pairDevice({ host: trimmedHost, port: parsedPairPort, code });
        setDigits(EMPTY_DIGITS);
        if (!result.success) {
          setErrorMessage("Pairing was declined. Request a fresh code on the TV.");
          return;
        }
        setPaired(true);
      }
      if (!parsedConnPort) return;
      const result = await connect(
        { host: trimmedHost, port: parsedConnPort, mode: "wireless_tls", setActive: true },
        { nickname: nickname.trim() || undefined }
      );
      if (result.state !== "device") {
        setErrorMessage("TV is " + result.state + ". Check the connection port and approve any prompt on the TV, then retry.");
        return;
      }
      pushToast({
        tone: "success",
        title: "TV paired and connected",
        message: `Connected to ${trimmedHost}:${parsedConnPort}.`,
      });
      onClose();
      onConnected();
    } catch (err) {
      const norm = normalizeIpcError(err);
      setErrorMessage(norm.message);
      if (norm.code === "PAIRING_FAILED") {
        setDigits(EMPTY_DIGITS);
        window.setTimeout(() => digitRefs.current[0]?.focus(), 20);
      }
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <Modal
      open={open}
      onClose={() => { if (!submitting) onClose(); }}
      title={paired ? "TV paired. Connect now" : "Pair with Wireless Debugging"}
      description={paired
        ? "Return to Wireless debugging on " + host + " and enter the port shown next to the IP address."
        : "On your TV, select Wireless debugging → Pair device with pairing code. The TV generates the code and temporary port. Enter both below."}
      titleId="pairing-modal-title"
    >
      <form onSubmit={(e) => void handleSubmit(e)} className="flex flex-col gap-4">
        {!paired && (<>
        <div className="grid grid-cols-3 gap-2.5">
          <div className="col-span-2">
            <label
              htmlFor="pair-host"
              className="block text-[11px] font-medium text-fg-secondary mb-1"
            >
              TV IP address
            </label>
            <input
              id="pair-host"
              type="text"
              value={host}
              onChange={(e) => setHost(e.target.value)}
              placeholder="192.168.1.42"
              className="w-full h-9 px-3 rounded-[var(--radius-sm)] bg-control-solid border border-control-border font-mono text-[13px] text-fg-primary placeholder:text-fg-tertiary tabular"
            />
          </div>
          <div>
            <label
              htmlFor="pair-port"
              className="block text-[11px] font-medium text-fg-secondary mb-1"
            >
              Pairing port
            </label>
            <input
              id="pair-port"
              type="text"
              inputMode="numeric"
              value={pairingPort}
              onChange={(e) => setPairingPort(e.target.value.replace(/\D/g, ""))}
              placeholder="From TV"
              className="w-full h-9 px-3 rounded-[var(--radius-sm)] bg-control-solid border border-control-border font-mono text-[13px] text-fg-primary placeholder:text-fg-tertiary tabular"
            />
          </div>
        </div>

        {/* 6-Digit OTP Input */}
        <div>
          <span className="block text-[11px] font-medium text-fg-secondary mb-1.5">
            6-digit pairing code
          </span>
          <div className="grid grid-cols-6 gap-2">
            {digits.map((digit, index) => (
              <input
                key={index}
                ref={(el) => {
                  digitRefs.current[index] = el;
                }}
                type="text"
                inputMode="numeric"
                autoComplete="one-time-code"
                maxLength={6}
                value={digit}
                onChange={(e) => handleDigitChange(index, e.target.value)}
                onKeyDown={(e) => handleDigitKeyDown(index, e)}
                onPaste={handlePaste}
                aria-label={`Pairing digit ${index + 1}`}
                className="min-w-0 w-full h-12 text-center rounded-[var(--radius-sm)] bg-control-solid border border-control-border focus:border-border-focus font-mono text-[20px] font-semibold text-fg-primary tabular"
              />
            ))}
          </div>
        </div>

        </>)}
        <div className="grid grid-cols-3 gap-2.5">
          <div className="col-span-2">
            <label
              htmlFor="pair-nickname"
              className="block text-[11px] font-medium text-fg-secondary mb-1"
            >
              Nickname (optional)
            </label>
            <input
              id="pair-nickname"
              type="text"
              value={nickname}
              onChange={(e) => setNickname(e.target.value)}
              placeholder="Living Room TV"
              className="w-full h-9 px-3 rounded-[var(--radius-sm)] bg-control-solid border border-control-border text-[13px] text-fg-primary placeholder:text-fg-tertiary"
            />
          </div>
          <div>
            <label
              htmlFor="pair-connect-port"
              className="block text-[11px] font-medium text-fg-secondary mb-1"
            >
              Connect port
            </label>
            <input
              id="pair-connect-port"
              type="text"
              inputMode="numeric"
              value={connectPort}
              onChange={(e) => setConnectPort(e.target.value.replace(/\D/g, ""))}
              placeholder={paired ? "Required" : "Optional"}
              className="w-full h-9 px-3 rounded-[var(--radius-sm)] bg-control-solid border border-control-border font-mono text-[13px] text-fg-primary placeholder:text-fg-tertiary tabular"
            />
          </div>
        </div>

        {!paired && (
          <p className="text-[12px] text-fg-secondary">
            You can enter the separate connection port from the main Wireless debugging screen after pairing.
          </p>
        )}

        {errorMessage && (
          <div
            role="alert"
            className="flex items-start gap-2 px-3 py-2 rounded-[var(--radius-sm)] bg-protected-bg border border-protected-border text-[12px] text-protected-fg"
          >
            <AlertCircle className="w-4 h-4 shrink-0 mt-0.5" strokeWidth={1.8} />
            <span>{errorMessage}</span>
          </div>
        )}

        <div className="flex items-center justify-between gap-3 pt-1">
          <span className="inline-flex items-center gap-1.5 text-[11px] text-fg-tertiary">
            <ShieldCheck className="w-3.5 h-3.5 shrink-0" strokeWidth={1.75} />
            Pairing codes are never saved to disk.
          </span>
          <div className="flex items-center gap-2 shrink-0">
            <Button variant="ghost" onClick={onClose} disabled={submitting}>
              Cancel
            </Button>
            <Button variant="primary" type="submit" disabled={submitting}>
              {paired ? (submitting ? "Connecting…" : "Connect") : (submitting ? "Pairing…" : "Pair TV")}
            </Button>
          </div>
        </div>
      </form>
    </Modal>
  );
}
