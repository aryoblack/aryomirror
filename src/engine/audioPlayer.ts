import { parseBinaryFrame } from "./videoRenderer";

export type AudioStatus = "idle" | "playing" | "muted" | "unsupported" | "error";

export class ScrcpyAudioPlayer {
  private ws: WebSocket | null = null;
  private decoder: AudioDecoder | null = null;
  private audioCtx: AudioContext | null = null;
  private gainNode: GainNode | null = null;
  private nextStartTime = 0;
  private muted = false;
  private onStatus: (status: AudioStatus, detail?: string) => void;

  constructor(onStatus: (status: AudioStatus, detail?: string) => void) {
    this.onStatus = onStatus;
  }

  public setMuted(muted: boolean): void {
    this.muted = muted;
    if (this.gainNode) {
      this.gainNode.gain.value = muted ? 0 : 1;
    }
    if (this.audioCtx && !muted && this.audioCtx.state === "suspended") {
      void this.audioCtx.resume();
    }
    this.onStatus(muted ? "muted" : "playing");
  }

  public connect(audioWsPort: number, token: string, codec: string): void {
    if (audioWsPort <= 0) {
      this.onStatus("unsupported", "Audio forwarding unavailable on this device");
      return;
    }

    if (typeof window === "undefined" || !("AudioDecoder" in window)) {
      this.onStatus("unsupported", "WebCodecs AudioDecoder not available");
      return;
    }

    if (codec !== "opus" && codec !== "aac") {
      this.onStatus("unsupported", `Audio codec '${codec}' not supported in WebView2`);
      return;
    }

    try {
      const ctx = new AudioContext({ sampleRate: 48000 });
      const gain = ctx.createGain();
      gain.gain.value = this.muted ? 0 : 1;
      gain.connect(ctx.destination);
      this.audioCtx = ctx;
      this.gainNode = gain;

      const decoder = new AudioDecoder({
        output: (data: AudioData) => this.playAudioData(data),
        error: (err: DOMException) => {
          this.onStatus("error", err.message);
        },
      });

      decoder.configure({
        codec: codec === "opus" ? "opus" : "mp4a.40.2",
        sampleRate: 48000,
        numberOfChannels: 2,
      });
      this.decoder = decoder;

      const wsUrl = `ws://127.0.0.1:${audioWsPort}/?token=${encodeURIComponent(token)}`;
      const ws = new WebSocket(wsUrl);
      ws.binaryType = "arraybuffer";
      this.ws = ws;

      ws.onopen = () => {
        if (ctx.state === "suspended" && !this.muted) {
          void ctx.resume();
        }
        this.onStatus(this.muted ? "muted" : "playing");
      };

      ws.onmessage = (evt: MessageEvent) => {
        if (!(evt.data instanceof ArrayBuffer)) return;
        const frame = parseBinaryFrame(evt.data);
        if (!frame || frame.isConfig) return;
        if (!this.decoder || this.decoder.state !== "configured") return;
        try {
          this.decoder.decode(
            new EncodedAudioChunk({
              type: "key",
              timestamp: frame.ptsUs,
              data: frame.payload,
            })
          );
        } catch {
          // Skip malformed audio packet without interrupting video
        }
      };

      ws.onerror = () => {
        this.onStatus("error", "Audio stream error");
      };

      ws.onclose = () => {
        this.onStatus("idle");
      };
    } catch (err) {
      this.onStatus(
        "error",
        err instanceof Error ? err.message : "Failed to start audio player"
      );
    }
  }

  private playAudioData(data: AudioData): void {
    const ctx = this.audioCtx;
    const gain = this.gainNode;
    if (!ctx || !gain) {
      data.close();
      return;
    }

    try {
      const channels = data.numberOfChannels;
      const frames = data.numberOfFrames;
      const buffer = ctx.createBuffer(channels, frames, data.sampleRate);

      for (let ch = 0; ch < channels; ch++) {
        const dest = buffer.getChannelData(ch);
        data.copyTo(dest, { planeIndex: ch, format: "f32-planar" });
      }

      const source = ctx.createBufferSource();
      source.buffer = buffer;
      source.connect(gain);

      const now = ctx.currentTime;
      if (this.nextStartTime < now || this.nextStartTime - now > 0.25) {
        this.nextStartTime = now + 0.03;
      }

      source.start(this.nextStartTime);
      this.nextStartTime += buffer.duration;
    } catch {
      // Ignore individual frame copy error
    } finally {
      data.close();
    }
  }

  public dispose(): void {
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
    if (this.audioCtx) {
      void this.audioCtx.close();
      this.audioCtx = null;
      this.gainNode = null;
    }
  }
}
