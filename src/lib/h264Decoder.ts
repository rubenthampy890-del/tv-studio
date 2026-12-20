/**
 * Zero-copy binary preview frame parser (18-byte little-endian header)
 * and Annex-B H.264 WebCodecs VideoDecoder wrapper for scrcpy streams.
 */
import type { BinaryPreviewFrame } from "../types/ipc.ts";

export const BINARY_FRAME_HEADER_LEN = 18;
const FRAME_FLAG_KEYFRAME = 0x01;
const MAX_FRAME_PAYLOAD_BYTES = 8 * 1024 * 1024;

/**
 * Parses an 18-byte little-endian binary frame delivered over Tauri v2 `Channel<ArrayBuffer>`:
 * - byte 0:       format (0 = h264, 1 = png)
 * - byte 1:       flags (bit 0 = keyframe)
 * - bytes 2..6:   width (u32 LE)
 * - bytes 6..10:  height (u32 LE)
 * - bytes 10..18: sequence (u64 LE)
 * - bytes 18..:   raw payload bytes (zero-copy subarray view)
 */
export function parseBinaryPreviewFrame(
  raw: ArrayBuffer | Uint8Array
): BinaryPreviewFrame | null {
  const bytes =
    raw instanceof Uint8Array
      ? raw
      : raw instanceof ArrayBuffer
        ? new Uint8Array(raw)
        : null;
  if (!bytes || bytes.byteLength < BINARY_FRAME_HEADER_LEN) {
    return null;
  }

  const payloadLen = bytes.byteLength - BINARY_FRAME_HEADER_LEN;
  if (payloadLen <= 0 || payloadLen > MAX_FRAME_PAYLOAD_BYTES) {
    return null;
  }

  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const formatCode = view.getUint8(0);
  if (formatCode !== 0 && formatCode !== 1) {
    return null;
  }

  const flags = view.getUint8(1);
  const width = view.getUint32(2, true);
  const height = view.getUint32(6, true);
  const seqLow = view.getUint32(10, true);
  const seqHigh = view.getUint32(14, true);
  const sequence = seqHigh * 0x1_0000_0000 + seqLow;

  return {
    format: formatCode === 0 ? "h264" : "png",
    isKeyframe: (flags & FRAME_FLAG_KEYFRAME) !== 0,
    width,
    height,
    sequence,
    payload: bytes.subarray(BINARY_FRAME_HEADER_LEN),
  };
}

export function isWebCodecsH264Supported(): boolean {
  return (
    typeof window !== "undefined" &&
    typeof window.VideoDecoder === "function" &&
    typeof window.EncodedVideoChunk === "function"
  );
}

interface NalUnit {
  type: number;
  /** Full NAL including 3- or 4-byte Annex-B start code */
  raw: Uint8Array;
  /** NAL payload starting at the header byte (after start code) */
  body: Uint8Array;
}

/** Split an Annex-B byte buffer into discrete NAL units. */
export function parseAnnexBNalUnits(data: Uint8Array): NalUnit[] {
  const units: NalUnit[] = [];
  const starts: Array<{ start: number; bodyStart: number }> = [];

  let i = 0;
  while (i + 2 < data.length) {
    if (data[i] === 0 && data[i + 1] === 0) {
      if (data[i + 2] === 1) {
        starts.push({ start: i, bodyStart: i + 3 });
        i += 3;
        continue;
      }
      if (i + 3 < data.length && data[i + 2] === 0 && data[i + 3] === 1) {
        starts.push({ start: i, bodyStart: i + 4 });
        i += 4;
        continue;
      }
    }
    i += 1;
  }

  for (let s = 0; s < starts.length; s += 1) {
    const cur = starts[s];
    if (!cur || cur.bodyStart >= data.length) continue;
    const next = starts[s + 1];
    const end = next ? next.start : data.length;
    const headerByte = data[cur.bodyStart] ?? 0;
    units.push({
      type: headerByte & 0x1f,
      raw: data.subarray(cur.start, end),
      body: data.subarray(cur.bodyStart, end),
    });
  }

  return units;
}

/** Derive WebCodecs `avc1.PPCCLL` codec string from an H.264 SPS NAL body. */
export function extractCodecFromSps(spsBody: Uint8Array): string {
  if (spsBody.length >= 4) {
    const profile = (spsBody[1] ?? 0x42).toString(16).padStart(2, "0");
    const constraints = (spsBody[2] ?? 0xe0).toString(16).padStart(2, "0");
    const level = (spsBody[3] ?? 0x1e).toString(16).padStart(2, "0");
    return `avc1.${profile}${constraints}${level}`;
  }
  return "avc1.42e01e";
}

function concatBytes(parts: Uint8Array[]): Uint8Array {
  let total = 0;
  for (const part of parts) total += part.byteLength;
  const merged = new Uint8Array(total);
  let offset = 0;
  for (const part of parts) {
    merged.set(part, offset);
    offset += part.byteLength;
  }
  return merged;
}

function bytesEqual(a: Uint8Array | null, b: Uint8Array): boolean {
  if (!a || a.length !== b.length) return false;
  for (let i = 0; i < a.length; i += 1) {
    if (a[i] !== b[i]) return false;
  }
  return true;
}

export class ScrcpyH264Decoder {
  private decoder: VideoDecoder | null = null;
  private spsRaw: Uint8Array | null = null;
  private ppsRaw: Uint8Array | null = null;
  private codec = "avc1.42e01e";
  private width = 0;
  private height = 0;
  private configured = false;
  private awaitingKeyframe = true;
  private errorCount = 0;
  private timestampUs = 0;
  private readonly onFrame: (frame: VideoFrame) => void;
  private readonly onFatalError: (reason: string) => void;

  constructor(
    onFrame: (frame: VideoFrame) => void,
    onFatalError: (reason: string) => void
  ) {
    this.onFrame = onFrame;
    this.onFatalError = onFatalError;
  }

  private ensureDecoder(width: number, height: number): boolean {
    if (!isWebCodecsH264Supported()) {
      this.onFatalError("WebCodecs VideoDecoder is not available in this WebView.");
      return false;
    }

    if (
      this.decoder &&
      this.configured &&
      this.width === width &&
      this.height === height &&
      this.decoder.state === "configured"
    ) {
      return true;
    }

    this.closeDecoder();

    this.width = width;
    this.height = height;

    try {
      const decoder = new VideoDecoder({
        output: (frame) => {
          this.errorCount = 0;
          this.onFrame(frame);
        },
        error: (err) => {
          this.errorCount += 1;
          this.configured = false;
          this.awaitingKeyframe = true;
          if (this.errorCount >= 3) {
            this.onFatalError(
              err.message || "H.264 decoding failed repeatedly. Switching to PNG snapshots."
            );
          }
        },
      });

      decoder.configure({
        codec: this.codec,
        codedWidth: width,
        codedHeight: height,
        optimizeForLatency: true,
      });

      this.decoder = decoder;
      this.configured = true;
      this.awaitingKeyframe = true;
      return true;
    } catch (err) {
      this.errorCount += 1;
      this.configured = false;
      this.onFatalError(
        err instanceof Error
          ? err.message
          : "Could not configure H.264 decoder."
      );
      return false;
    }
  }

  public decodePacket(
    bytes: Uint8Array,
    width: number,
    height: number,
    isKeyframeHint: boolean
  ): void {
    const nals = parseAnnexBNalUnits(bytes);
    if (nals.length === 0) return;

    let configChanged = false;
    let hasIdr = false;
    let hasVcl = false;

    for (const nal of nals) {
      if (nal.type === 7) {
        if (!bytesEqual(this.spsRaw, nal.raw)) {
          this.spsRaw = nal.raw.slice();
          const nextCodec = extractCodecFromSps(nal.body);
          if (nextCodec !== this.codec) {
            this.codec = nextCodec;
          }
          configChanged = true;
        }
      } else if (nal.type === 8) {
        if (!bytesEqual(this.ppsRaw, nal.raw)) {
          this.ppsRaw = nal.raw.slice();
          configChanged = true;
        }
      } else if (nal.type === 5) {
        hasIdr = true;
        hasVcl = true;
      } else if (nal.type === 1) {
        hasVcl = true;
      }
    }

    if (configChanged && this.configured) {
      this.closeDecoder();
    }

    // Config-only packet (SPS/PPS): cache and wait for VCL slice
    if (!hasVcl) return;

    const isKey = isKeyframeHint || hasIdr;
    if (this.awaitingKeyframe && !isKey) return;

    if (!this.ensureDecoder(width, height) || !this.decoder) return;

    // Prepend cached SPS/PPS before IDR keyframes so decoder always has parameter sets
    let chunkData = bytes;
    if (isKey && this.spsRaw && this.ppsRaw) {
      const hasSpsInPacket = nals.some((n) => n.type === 7);
      if (!hasSpsInPacket) {
        chunkData = concatBytes([this.spsRaw, this.ppsRaw, bytes]);
      }
    }

    try {
      const chunk = new EncodedVideoChunk({
        type: isKey ? "key" : "delta",
        timestamp: this.timestampUs,
        data: chunkData,
      });
      this.timestampUs += 33_333;
      this.decoder.decode(chunk);
      if (isKey) {
        this.awaitingKeyframe = false;
      }
    } catch {
      this.errorCount += 1;
      this.awaitingKeyframe = true;
      if (this.errorCount >= 3) {
        this.onFatalError("Failed to decode H.264 video chunk.");
      }
    }
  }

  private closeDecoder(): void {
    if (this.decoder) {
      try {
        if (this.decoder.state !== "closed") {
          this.decoder.close();
        }
      } catch {
        // Ignore close errors during teardown
      }
      this.decoder = null;
    }
    this.configured = false;
    this.awaitingKeyframe = true;
  }

  public dispose(): void {
    this.closeDecoder();
    this.spsRaw = null;
    this.ppsRaw = null;
    this.errorCount = 0;
  }
}
