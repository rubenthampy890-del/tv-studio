import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { Channel } from "@tauri-apps/api/core";
import {
  isWebCodecsH264Supported,
  parseBinaryPreviewFrame,
  ScrcpyH264Decoder,
} from "../lib/h264Decoder.ts";
import {
  normalizeIpcError,
  onPreviewState,
  startScreenPreview,
  stopScreenPreview,
} from "../lib/ipc.ts";
import type {
  BinaryPreviewFrame,
  PreviewMode,
  PreviewStateKind,
} from "../types/ipc.ts";
import { useDevice } from "./useDevice.tsx";
import { useToast } from "./useToast.tsx";

export type PreferredPreviewMode = "auto" | PreviewMode;

interface PreviewCanvasSubscriber {
  canvas: HTMLCanvasElement;
  ctx: CanvasRenderingContext2D | null;
}

interface PreviewContextValue {
  sessionId: string | null;
  previewState: PreviewStateKind;
  activeMode: PreviewMode | null;
  preferredMode: PreferredPreviewMode;
  fps: number | null;
  resolution: { width: number; height: number } | null;
  statusMessage: string | null;
  isDrmBlocked: boolean;
  hasFrame: boolean;
  paused: boolean;
  setPreferredMode: (mode: PreferredPreviewMode) => void;
  togglePaused: () => void;
  restartPreview: (modeOverride?: PreferredPreviewMode) => Promise<void>;
  registerCanvas: (canvas: HTMLCanvasElement | null) => () => void;
}

const PreviewContext = createContext<PreviewContextValue | null>(null);

function getFast2dContext(
  canvas: HTMLCanvasElement
): CanvasRenderingContext2D | null {
  try {
    return (
      canvas.getContext("2d", { alpha: false, desynchronized: true }) ??
      canvas.getContext("2d")
    );
  } catch {
    return canvas.getContext("2d");
  }
}

function drawSourceToSubscriber(
  source: CanvasImageSource,
  srcW: number,
  srcH: number,
  sub: PreviewCanvasSubscriber
) {
  if (srcW <= 0 || srcH <= 0) return;
  if (sub.canvas.width !== srcW || sub.canvas.height !== srcH) {
    sub.canvas.width = srcW;
    sub.canvas.height = srcH;
    sub.ctx = getFast2dContext(sub.canvas);
  }
  const ctx = sub.ctx ?? (sub.ctx = getFast2dContext(sub.canvas));
  if (!ctx) return;
  ctx.drawImage(source, 0, 0, srcW, srcH);
}

export function PreviewProvider({ children }: { children: ReactNode }) {
  const { inTauri, activeDevice } = useDevice();
  const { pushToast } = useToast();

  const [sessionId, setSessionId] = useState<string | null>(null);
  const [previewState, setPreviewState] = useState<PreviewStateKind>("stopped");
  const [activeMode, setActiveMode] = useState<PreviewMode | null>(null);
  const [preferredMode, setPreferredModeState] =
    useState<PreferredPreviewMode>("auto");
  const [fps, setFps] = useState<number | null>(null);
  const [resolution, setResolution] = useState<{
    width: number;
    height: number;
  } | null>(null);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [hasFrame, setHasFrame] = useState(false);
  const [paused, setPaused] = useState(false);

  const sessionIdRef = useRef<string | null>(null);
  const sessionGenRef = useRef(0);
  const hasFrameRef = useRef(false);
  const resolutionRef = useRef<{ width: number; height: number } | null>(null);
  const activeChannelRef = useRef<Channel<ArrayBuffer> | null>(null);
  const activeSerial =
    activeDevice?.state === "device" ? activeDevice.serial : null;
  const canvasesRef = useRef<Set<PreviewCanvasSubscriber>>(new Set());
  const lastBitmapRef = useRef<ImageBitmap | null>(null);
  const h264DecoderRef = useRef<ScrcpyH264Decoder | null>(null);
  const pngDecodingRef = useRef(false);
  const pendingPngRef = useRef<BinaryPreviewFrame | null>(null);
  const firstFrameTimer = useRef<number | undefined>(undefined);
  const startSessionRef = useRef<
    (serial: string, modePref: PreferredPreviewMode) => Promise<void>
  >(async () => {});

  const paintAllCanvases = useCallback(
    (source: CanvasImageSource, width: number, height: number) => {
      for (const sub of canvasesRef.current) {
        drawSourceToSubscriber(source, width, height, sub);
      }
    },
    []
  );

  // Only triggers React state updates when `hasFrame` flips or dimensions actually change
  const markFrameRendered = useCallback((width: number, height: number) => {
    window.clearTimeout(firstFrameTimer.current);
    if (!hasFrameRef.current) {
      hasFrameRef.current = true;
      setHasFrame(true);
    }
    const prev = resolutionRef.current;
    if (!prev || prev.width !== width || prev.height !== height) {
      const next = { width, height };
      resolutionRef.current = next;
      setResolution(next);
    }
  }, []);

  const registerCanvas = useCallback(
    (canvas: HTMLCanvasElement | null): (() => void) => {
      if (!canvas) return () => {};
      const entry: PreviewCanvasSubscriber = {
        canvas,
        ctx: getFast2dContext(canvas),
      };
      canvasesRef.current.add(entry);
      const bmp = lastBitmapRef.current;
      if (bmp) {
        drawSourceToSubscriber(bmp, bmp.width, bmp.height, entry);
      }
      return () => {
        canvasesRef.current.delete(entry);
      };
    },
    []
  );

  const cleanupDecoder = useCallback(() => {
    if (h264DecoderRef.current) {
      h264DecoderRef.current.dispose();
      h264DecoderRef.current = null;
    }
    pendingPngRef.current = null;
    pngDecodingRef.current = false;
  }, []);

  const stopCurrentSession = useCallback(async () => {
    window.clearTimeout(firstFrameTimer.current);
    sessionGenRef.current += 1;
    if (activeChannelRef.current) {
      activeChannelRef.current.onmessage = () => {};
      activeChannelRef.current = null;
    }
    const id = sessionIdRef.current;
    sessionIdRef.current = null;
    cleanupDecoder();
    setSessionId(null);
    setFps(null);
    setPreviewState("stopped");
    if (inTauri && id) {
      try {
        await stopScreenPreview(id);
      } catch {
        // Ignore teardown errors cleanly
      }
    }
  }, [cleanupDecoder, inTauri]);

  const processPngFrame = useCallback(
    async (frame: BinaryPreviewFrame, expectedGen: number) => {
      if (pngDecodingRef.current) {
        pendingPngRef.current = frame;
        return;
      }
      pngDecodingRef.current = true;
      try {
        const copy = frame.payload.slice();
        const blob = new Blob([copy], { type: "image/png" });
        const bitmap = await createImageBitmap(blob);
        if (sessionGenRef.current !== expectedGen) {
          bitmap.close();
          return;
        }
        const prev = lastBitmapRef.current;
        lastBitmapRef.current = bitmap;
        prev?.close();
        paintAllCanvases(bitmap, bitmap.width, bitmap.height);
        markFrameRendered(bitmap.width, bitmap.height);
      } catch {
        // Ignore single corrupt frame cleanly
      } finally {
        pngDecodingRef.current = false;
        const queued = pendingPngRef.current;
        pendingPngRef.current = null;
        if (queued && sessionGenRef.current === expectedGen) {
          void processPngFrame(queued, expectedGen);
        }
      }
    },
    [markFrameRendered, paintAllCanvases]
  );

  const handleBinaryFrame = useCallback(
    (rawBuffer: ArrayBuffer, expectedGen: number, serial: string) => {
      if (sessionGenRef.current !== expectedGen) return;

      const parsed = parseBinaryPreviewFrame(rawBuffer);
      if (!parsed) return;

      if (parsed.format === "png") {
        void processPngFrame(parsed, expectedGen);
        return;
      }

      if (!h264DecoderRef.current) {
        h264DecoderRef.current = new ScrcpyH264Decoder(
          (frame) => {
            if (sessionGenRef.current !== expectedGen) {
              frame.close();
              return;
            }
            const w = frame.displayWidth || frame.codedWidth;
            const h = frame.displayHeight || frame.codedHeight;
            paintAllCanvases(frame, w, h);
            if (typeof createImageBitmap === "function") {
              void createImageBitmap(frame)
                .then((bmp) => {
                  if (sessionGenRef.current !== expectedGen) {
                    bmp.close();
                    return;
                  }
                  const old = lastBitmapRef.current;
                  lastBitmapRef.current = bmp;
                  old?.close();
                })
                .catch(() => {})
                .finally(() => frame.close());
            } else {
              frame.close();
            }
            markFrameRendered(w, h);
          },
          (reason) => {
            if (sessionGenRef.current !== expectedGen) return;
            cleanupDecoder();
            setStatusMessage(reason);
            pushToast({
              tone: "info",
              title: "Switched to PNG snapshot mode",
              message: reason,
            });
            void startSessionRef.current(serial, "screencap_fallback");
          }
        );
      }

      h264DecoderRef.current.decodePacket(
        parsed.payload,
        parsed.width,
        parsed.height,
        parsed.isKeyframe
      );
    },
    [
      cleanupDecoder,
      markFrameRendered,
      paintAllCanvases,
      processPngFrame,
      pushToast,
    ]
  );

  const startForSerial = useCallback(
    async (serial: string, modePref: PreferredPreviewMode) => {
      if (!inTauri) return;
      window.clearTimeout(firstFrameTimer.current);
      const startGen = sessionGenRef.current + 1;
      sessionGenRef.current = startGen;
      if (activeChannelRef.current) {
        activeChannelRef.current.onmessage = () => {};
        activeChannelRef.current = null;
      }
      sessionIdRef.current = null;
      cleanupDecoder();
      hasFrameRef.current = false;
      setHasFrame(false);
      setPreviewState("starting");
      setFps(null);
      setStatusMessage(null);

      let requestedMode: PreviewMode | null =
        modePref === "auto" ? "scrcpy" : modePref;
      let webCodecsNotice: string | null = null;
      if (requestedMode === "scrcpy" && !isWebCodecsH264Supported()) {
        requestedMode = "screencap_fallback";
        webCodecsNotice =
          "This WebView cannot decode H.264. Using PNG snapshots.";
      }

      const frameChannel = new Channel<ArrayBuffer>();
      frameChannel.onmessage = (raw) => {
        handleBinaryFrame(raw, startGen, serial);
      };
      activeChannelRef.current = frameChannel;

      try {
        const res = await startScreenPreview(
          {
            serial,
            mode: requestedMode,
            maxSize: 1280,
            maxFps: requestedMode === "scrcpy" ? 30 : 2,
            bitRate: 4_000_000,
          },
          frameChannel
        );
        if (sessionGenRef.current !== startGen) {
          frameChannel.onmessage = () => {};
          void stopScreenPreview(res.sessionId).catch(() => {});
          return;
        }
        sessionIdRef.current = res.sessionId;
        setSessionId(res.sessionId);
        setActiveMode(res.activeMode);
        if (res.activeMode === "scrcpy") {
          setPreviewState("streaming");
          if (!hasFrameRef.current && modePref === "auto") {
            firstFrameTimer.current = window.setTimeout(() => {
              if (sessionGenRef.current !== startGen || hasFrameRef.current) return;
              pushToast({ tone: "info", title: "No video frame received", message: "Trying PNG snapshots." });
              void startSessionRef.current(serial, "screencap_fallback");
            }, 6000);
          }
        } else {
          setPreviewState("fallback");
        }
        if (webCodecsNotice) {
          setStatusMessage(webCodecsNotice);
          setPreviewState("fallback");
        }
      } catch (err) {
        if (sessionGenRef.current !== startGen) return;
        frameChannel.onmessage = () => {};
        if (activeChannelRef.current === frameChannel) {
          activeChannelRef.current = null;
        }
        const norm = normalizeIpcError(err);
        setPreviewState("error");
        setStatusMessage(norm.message);
        pushToast({
          tone: "warning",
          title: "Screen preview unavailable",
          message: norm.message,
        });
      }
    },
    [cleanupDecoder, handleBinaryFrame, inTauri, pushToast]
  );

  startSessionRef.current = startForSerial;

  const setPreferredMode = useCallback(
    (mode: PreferredPreviewMode) => {
      setPreferredModeState(mode);
      if (activeSerial && !paused) {
        void startForSerial(activeSerial, mode);
      }
    },
    [activeSerial, paused, startForSerial]
  );

  const togglePaused = useCallback(() => {
    const next = !paused;
    setPaused(next);
    if (next) {
      void stopCurrentSession();
    } else if (activeSerial) {
      void startForSerial(activeSerial, preferredMode);
    }
  }, [activeSerial, paused, preferredMode, startForSerial, stopCurrentSession]);

  const restartPreview = useCallback(
    async (modeOverride?: PreferredPreviewMode) => {
      const targetMode = modeOverride ?? preferredMode;
      if (modeOverride) {
        setPreferredModeState(modeOverride);
      }
      setPaused(false);
      if (activeSerial) {
        await startForSerial(activeSerial, targetMode);
      }
    },
    [activeSerial, preferredMode, startForSerial]
  );

  // Subscribe to low-frequency tv://preview-state events
  useEffect(() => {
    if (!inTauri) return;
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    void onPreviewState((ev) => {
      if (cancelled) return;
      if (!sessionIdRef.current || ev.sessionId !== sessionIdRef.current) {
        return;
      }
      setPreviewState(ev.state);
      if (ev.fps !== null) {
        setFps(ev.fps);
      } else if (ev.state === "stopped" || ev.state === "error") {
        setFps(null);
      }
      if (ev.message) {
        setStatusMessage(ev.message);
      }
      if (ev.state === "fallback") {
        setActiveMode("screencap_fallback");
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

  // Auto-start when TV connects; stop cleanly on disconnect/switch/unmount
  useEffect(() => {
    if (!inTauri || !activeSerial) {
      hasFrameRef.current = false;
      resolutionRef.current = null;
      setHasFrame(false);
      setResolution(null);
      setActiveMode(null);
      setStatusMessage(null);
      lastBitmapRef.current?.close();
      lastBitmapRef.current = null;
      void stopCurrentSession();
      return;
    }

    if (!paused) {
      void startForSerial(activeSerial, preferredMode);
    }

    return () => {
      void stopCurrentSession();
    };
    // Intentionally keyed on activeSerial & inTauri (mode/pause handled by explicit actions)
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeSerial, inTauri]);

  useEffect(() => {
    return () => {
      cleanupDecoder();
      lastBitmapRef.current?.close();
      lastBitmapRef.current = null;
    };
  }, [cleanupDecoder]);

  const value = useMemo<PreviewContextValue>(
    () => ({
      sessionId,
      previewState,
      activeMode,
      preferredMode,
      fps,
      resolution,
      statusMessage,
      isDrmBlocked: previewState === "drm_blocked",
      hasFrame,
      paused,
      setPreferredMode,
      togglePaused,
      restartPreview,
      registerCanvas,
    }),
    [
      sessionId,
      previewState,
      activeMode,
      preferredMode,
      fps,
      resolution,
      statusMessage,
      hasFrame,
      paused,
      setPreferredMode,
      togglePaused,
      restartPreview,
      registerCanvas,
    ]
  );

  return (
    <PreviewContext.Provider value={value}>{children}</PreviewContext.Provider>
  );
}

export function usePreview(): PreviewContextValue {
  const ctx = useContext(PreviewContext);
  if (!ctx) {
    throw new Error("usePreview must be used inside PreviewProvider");
  }
  return ctx;
}
