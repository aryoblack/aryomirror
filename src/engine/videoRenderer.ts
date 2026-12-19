export const BINARY_HEADER_LEN = 13;
export const FLAG_CONFIG = 0x01;
export const FLAG_KEYFRAME = 0x02;

const MAX_PENDING_FRAMES = 120;

export interface ParsedBinaryFrame {
  isConfig: boolean;
  isKeyframe: boolean;
  ptsUs: number;
  payload: Uint8Array;
}

export type RendererMode = "connecting" | "webcodecs" | "fallback" | "closed" | "error";

export interface RendererMetrics {
  mode: RendererMode;
  fps: number;
  decodedFrames: number;
  receivedFrames: number;
  videoWidth: number;
  videoHeight: number;
  codecString: string | null;
  diagnostic: string | null;
}

export function parseBinaryFrame(buffer: ArrayBuffer): ParsedBinaryFrame | null {
  if (buffer.byteLength < BINARY_HEADER_LEN) {
    return null;
  }
  const view = new DataView(buffer);
  const flags = view.getUint8(0);
  const ptsBig = view.getBigUint64(1, false);
  const payloadLen = view.getUint32(9, false);

  if (buffer.byteLength < BINARY_HEADER_LEN + payloadLen) {
    return null;
  }

  return {
    isConfig: (flags & FLAG_CONFIG) !== 0,
    isKeyframe: (flags & FLAG_KEYFRAME) !== 0,
    ptsUs: Number(ptsBig),
    payload: new Uint8Array(buffer, BINARY_HEADER_LEN, payloadLen),
  };
}

/**
 * Extracts `avc1.PPCCLL` from an H.264 Annex-B config buffer containing an SPS NAL unit (type 7).
 */
export function extractH264CodecString(annexB: Uint8Array): string {
  for (let i = 0; i + 4 < annexB.length; i++) {
    let nalStart = -1;
    if (
      annexB[i] === 0x00 &&
      annexB[i + 1] === 0x00 &&
      annexB[i + 2] === 0x00 &&
      annexB[i + 3] === 0x01
    ) {
      nalStart = i + 4;
    } else if (
      annexB[i] === 0x00 &&
      annexB[i + 1] === 0x00 &&
      annexB[i + 2] === 0x01
    ) {
      nalStart = i + 3;
    }

    if (nalStart >= 0 && nalStart + 3 < annexB.length) {
      const nalType = annexB[nalStart] & 0x1f;
      if (nalType === 7) {
        const profile = annexB[nalStart + 1].toString(16).padStart(2, "0");
        const compat = annexB[nalStart + 2].toString(16).padStart(2, "0");
        const level = annexB[nalStart + 3].toString(16).padStart(2, "0");
        return `avc1.${profile}${compat}${level}`;
      }
    }
  }
  return "avc1.42E01E";
}

export class ScrcpyCanvasRenderer {
  private ws: WebSocket | null = null;
  private decoder: VideoDecoder | null = null;
  private canvas: HTMLCanvasElement;
  private ctx: CanvasRenderingContext2D | null;
  private cachedConfig: Uint8Array | null = null;
  private waitingForKeyframe = true;
  private configuring = false;
  private pendingFrames: ParsedBinaryFrame[] = [];
  private disposed = false;
  private mode: RendererMode = "connecting";
  private decodedFrames = 0;
  private receivedFrames = 0;
  private fpsCounter = 0;
  private currentFps = 0;
  private videoWidth = 0;
  private videoHeight = 0;
  private codecString: string | null = null;
  private diagnostic: string | null = null;
  private fpsTimer: number | null = null;
  private onMetrics: (m: RendererMetrics) => void;

  constructor(
    canvas: HTMLCanvasElement,
    width: number,
    height: number,
    onMetrics: (m: RendererMetrics) => void
  ) {
    this.canvas = canvas;
    this.ctx = canvas.getContext("2d");
    this.videoWidth = width;
    this.videoHeight = height;
    this.canvas.width = width;
    this.canvas.height = height;
    this.onMetrics = onMetrics;
  }

  public connect(wsPort: number, token: string, codec: string): void {
    const wsUrl = `ws://127.0.0.1:${wsPort}/?token=${encodeURIComponent(token)}`;
    const ws = new WebSocket(wsUrl);
    ws.binaryType = "arraybuffer";
    this.ws = ws;

    this.fpsTimer = window.setInterval(() => {
      this.currentFps = this.fpsCounter;
      this.fpsCounter = 0;
      this.emitMetrics();
    }, 1000);

    ws.onopen = () => {
      if (this.disposed) return;
      if (typeof window === "undefined" || !("VideoDecoder" in window)) {
        this.enterFallback("WebCodecs VideoDecoder is not available in this WebView2 runtime.");
        return;
      }
      if (codec !== "h264" && codec !== "h265" && codec !== "av1") {
        this.enterFallback(`Unsupported codec '${codec}' for WebCodecs.`);
        return;
      }
      this.mode = "webcodecs";
      this.emitMetrics();
    };

    ws.onmessage = (evt: MessageEvent) => {
      if (this.disposed || !(evt.data instanceof ArrayBuffer)) return;
      const frame = parseBinaryFrame(evt.data);
      if (!frame) return;

      this.receivedFrames += 1;
      void this.handleFrame(frame, codec);
    };

    ws.onerror = () => {
      if (this.disposed) return;
      this.mode = "error";
      this.diagnostic = "Loopback WebSocket stream error.";
      this.emitMetrics();
    };

    ws.onclose = () => {
      if (this.disposed) return;
      if (this.mode !== "error") {
        this.mode = "closed";
      }
      this.emitMetrics();
    };
  }

  private async handleFrame(frame: ParsedBinaryFrame, codec: string): Promise<void> {
    if (this.disposed || this.mode === "fallback") {
      return;
    }

    // Queue frames while VideoDecoder.isConfigSupported() is awaiting so the initial
    // IDR keyframe (which often arrives microseconds after SPS/PPS config) is never dropped.
    if (this.configuring) {
      if (frame.isKeyframe) {
        // A fresh keyframe makes older queued non-config frames obsolete
        this.pendingFrames = this.pendingFrames.filter((f) => f.isConfig);
      }
      if (this.pendingFrames.length < MAX_PENDING_FRAMES) {
        this.pendingFrames.push(frame);
      }
      return;
    }

    if (frame.isConfig) {
      this.cachedConfig = new Uint8Array(frame.payload);
      this.waitingForKeyframe = true;
      this.configuring = true;
      try {
        await this.configureDecoder(frame.payload, codec);
      } finally {
        this.configuring = false;
      }
      await this.drainPendingFrames(codec);
      return;
    }

    this.processMediaFrame(frame);
  }

  private async drainPendingFrames(codec: string): Promise<void> {
    while (!this.disposed && this.mode !== "fallback" && this.pendingFrames.length > 0) {
      const next = this.pendingFrames.shift()!;
      if (next.isConfig) {
        await this.handleFrame(next, codec);
        return;
      }
      this.processMediaFrame(next);
    }
  }

  private processMediaFrame(frame: ParsedBinaryFrame): void {
    if (!this.decoder || this.decoder.state !== "configured") {
      return;
    }

    if (this.waitingForKeyframe) {
      if (!frame.isKeyframe) {
        return;
      }
      this.waitingForKeyframe = false;

      if (this.cachedConfig) {
        const combined = new Uint8Array(this.cachedConfig.length + frame.payload.length);
        combined.set(this.cachedConfig, 0);
        combined.set(frame.payload, this.cachedConfig.length);
        this.decodeChunk("key", frame.ptsUs, combined);
        return;
      }
    }

    this.decodeChunk(frame.isKeyframe ? "key" : "delta", frame.ptsUs, frame.payload);
  }

  private async configureDecoder(configPayload: Uint8Array, codec: string): Promise<void> {
    if (this.disposed) return;
    if (typeof window === "undefined" || !("VideoDecoder" in window)) {
      this.enterFallback("WebCodecs VideoDecoder unavailable.");
      return;
    }

    const codecStr =
      codec === "h264"
        ? extractH264CodecString(configPayload)
        : codec === "h265"
          ? "hev1.1.6.L93.B0"
          : "av01.0.04M.08";

    this.codecString = codecStr;

    let config: VideoDecoderConfig = {
      codec: codecStr,
      optimizeForLatency: true,
      hardwareAcceleration: "prefer-hardware",
    };

    try {
      let support = await VideoDecoder.isConfigSupported(config);
      if (!support.supported) {
        config = { codec: codecStr, optimizeForLatency: true };
        support = await VideoDecoder.isConfigSupported(config);
      }
      if (this.disposed) return;
      if (!support.supported) {
        this.enterFallback(`WebCodecs does not support ${codecStr} on this GPU/runtime.`);
        return;
      }

      if (this.decoder) {
        this.decoder.close();
      }

      this.decoder = new VideoDecoder({
        output: (videoFrame: VideoFrame) => {
          this.renderVideoFrame(videoFrame);
        },
        error: (err: DOMException) => {
          this.enterFallback(`VideoDecoder error: ${err.message}`);
        },
      });

      this.decoder.configure(config);
      this.mode = "webcodecs";
      this.diagnostic = null;
      this.emitMetrics();
    } catch (err) {
      if (this.disposed) return;
      this.enterFallback(err instanceof Error ? err.message : "Failed to configure VideoDecoder");
    }
  }

  private decodeChunk(type: "key" | "delta", timestampUs: number, data: Uint8Array): void {
    if (!this.decoder || this.decoder.state !== "configured") return;
    try {
      const chunk = new EncodedVideoChunk({
        type,
        timestamp: timestampUs,
        data,
      });
      this.decoder.decode(chunk);
    } catch (err) {
      this.enterFallback(err instanceof Error ? err.message : "Failed to decode video chunk");
    }
  }

  private renderVideoFrame(videoFrame: VideoFrame): void {
    try {
      if (this.disposed) return;
      if (
        videoFrame.displayWidth > 0 &&
        videoFrame.displayHeight > 0 &&
        (this.canvas.width !== videoFrame.displayWidth ||
          this.canvas.height !== videoFrame.displayHeight)
      ) {
        this.canvas.width = videoFrame.displayWidth;
        this.canvas.height = videoFrame.displayHeight;
        this.videoWidth = videoFrame.displayWidth;
        this.videoHeight = videoFrame.displayHeight;
      }

      if (this.ctx) {
        this.ctx.drawImage(videoFrame, 0, 0, this.canvas.width, this.canvas.height);
      }

      this.decodedFrames += 1;
      this.fpsCounter += 1;
    } finally {
      videoFrame.close();
    }
  }

  private enterFallback(reason: string): void {
    this.mode = "fallback";
    this.diagnostic = reason;
    this.pendingFrames = [];
    if (this.decoder) {
      try {
        this.decoder.close();
      } catch {
        // Ignore close error
      }
      this.decoder = null;
    }
    this.emitMetrics();
  }

  private emitMetrics(): void {
    if (this.disposed) return;
    this.onMetrics({
      mode: this.mode,
      fps: this.currentFps,
      decodedFrames: this.decodedFrames,
      receivedFrames: this.receivedFrames,
      videoWidth: this.videoWidth,
      videoHeight: this.videoHeight,
      codecString: this.codecString,
      diagnostic: this.diagnostic,
    });
  }

  public dispose(): void {
    this.disposed = true;
    this.pendingFrames = [];
    if (this.fpsTimer !== null) {
      window.clearInterval(this.fpsTimer);
      this.fpsTimer = null;
    }
    if (this.ws) {
      this.ws.close();
      this.ws = null;
    }
    if (this.decoder) {
      try {
        this.decoder.close();
      } catch {
        // Ignore close error
      }
      this.decoder = null;
    }
  }
}
