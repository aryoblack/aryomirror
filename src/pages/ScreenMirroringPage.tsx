import { useEffect, useRef, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  ArrowLeft,
  Camera,
  Circle,
  ClipboardPaste,
  Maximize2,
  Minimize2,
  MonitorOff,
  MonitorPlay,
  Pin,
  PinOff,
  Power,
  RotateCcw,
  Square,
  SquareStack,
  Upload,
  Video,
  Volume1,
  Volume2,
  VolumeX,
} from "lucide-react";
import type { ScrcpyLaunchConfig, ScrcpySessionInfo, ScrcpySessionStats } from "../types/ipc";
import {
  captureScreenshot,
  extractErrorMessage,
  getMirrorSessionStats,
  installApkOnDevice,
  listActiveSessions,
  pushFileToDevice,
  sendClipboardText,
  sendDeviceAction,
  sendKeycodeEvent,
  sendScrollEvent,
  sendTextInput,
  sendTouchEvent,
  setWindowAlwaysOnTop,
  setWindowFullscreen,
  startMirrorSession,
  startRecording,
  stopMirrorSession,
  stopRecording,
} from "../services/tauriClient";
import {
  ScrcpyCanvasRenderer,
  type RendererMetrics,
} from "../engine/videoRenderer";
import { ScrcpyAudioPlayer, type AudioStatus } from "../engine/audioPlayer";
import {
  KEY_DOWN,
  KEY_UP,
  mapPointerToDevice,
  mapSpecialKeyToAndroidKeycode,
  normalizeWheelDeltaToI16,
  TOUCH_DOWN,
  TOUCH_MOVE,
  TOUCH_UP,
  type DeviceNavAction,
} from "../engine/inputMapper";

interface ScreenMirroringPageProps {
  selectedSerial: string | null;
  isFullscreen: boolean;
  onFullscreenChange: (fullscreen: boolean) => void;
}

type QualityPreset = "low_latency" | "balanced" | "high";

const QUALITY_PRESETS: Record<QualityPreset, ScrcpyLaunchConfig> = {
  low_latency: {
    maxSize: 720,
    videoBitRate: 2_500_000,
    maxFps: 60,
    videoCodec: "h264",
    audio: true,
    control: true,
  },
  balanced: {
    maxSize: 1280,
    videoBitRate: 4_000_000,
    maxFps: 60,
    videoCodec: "h264",
    audio: true,
    control: true,
  },
  high: {
    maxSize: 1920,
    videoBitRate: 8_000_000,
    maxFps: 60,
    videoCodec: "h264",
    audio: true,
    control: true,
  },
};

export function ScreenMirroringPage({
  selectedSerial,
  isFullscreen,
  onFullscreenChange,
}: ScreenMirroringPageProps) {
  const [serialInput, setSerialInput] = useState(selectedSerial ?? "");
  const [qualityPreset, setQualityPreset] = useState<QualityPreset>("balanced");
  const [session, setSession] = useState<ScrcpySessionInfo | null>(null);
  const [activeSessions, setActiveSessions] = useState<ScrcpySessionInfo[]>([]);
  const [autoReconnect, setAutoReconnect] = useState(true);
  const [alwaysOnTop, setAlwaysOnTop] = useState(false);
  const [audioMuted, setAudioMuted] = useState(false);
  const [audioStatus, setAudioStatus] = useState<AudioStatus>("idle");
  const [stats, setStats] = useState<ScrcpySessionStats | null>(null);
  const [metrics, setMetrics] = useState<RendererMetrics | null>(null);
  const [busy, setBusy] = useState(false);
  const [recording, setRecording] = useState(false);
  const [clipboardText, setClipboardText] = useState("");
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [isDragOver, setIsDragOver] = useState(false);
  const [isPointerDown, setIsPointerDown] = useState(false);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const audioPlayerRef = useRef<ScrcpyAudioPlayer | null>(null);
  const autoReconnectRef = useRef(autoReconnect);

  useEffect(() => {
    autoReconnectRef.current = autoReconnect;
  }, [autoReconnect]);

  useEffect(() => {
    if (selectedSerial) {
      setSerialInput(selectedSerial);
    }
  }, [selectedSerial]);

  useEffect(() => {
    void listActiveSessions().then((list) => {
      setActiveSessions(list);
      if (!session && list.length > 0) {
        setSession(list[0]);
      }
    });
  }, [session]);

  useEffect(() => {
    if (!session) {
      setStats(null);
      setMetrics(null);
      return;
    }

    const canvas = canvasRef.current;
    let renderer: ScrcpyCanvasRenderer | null = null;
    let audioPlayer: ScrcpyAudioPlayer | null = null;
    let cancelled = false;

    if (session.audioWsPort > 0 && session.audioCodec && session.streamToken) {
      audioPlayer = new ScrcpyAudioPlayer((status) => {
        if (!cancelled) {
          setAudioStatus(status);
        }
      });
      audioPlayer.setMuted(audioMuted);
      audioPlayer.connect(session.audioWsPort, session.streamToken, session.audioCodec);
      audioPlayerRef.current = audioPlayer;
    } else {
      setAudioStatus("unsupported");
      audioPlayerRef.current = null;
    }

    if (canvas && session.wsPort > 0 && session.streamToken) {
      renderer = new ScrcpyCanvasRenderer(
        canvas,
        session.width,
        session.height,
        (nextMetrics) => {
          setMetrics(nextMetrics);
          if (
            !cancelled &&
            autoReconnectRef.current &&
            (nextMetrics.mode === "closed" || nextMetrics.mode === "error")
          ) {
            setNotice(`Stream ${nextMetrics.mode}; attempting reconnect for ${session.serial}...`);
            window.setTimeout(() => {
              if (!cancelled) {
                void startMirrorSession(session.serial)
                  .then((reconnected) => {
                    if (!cancelled) {
                      setSession(reconnected);
                      setNotice(`Reconnected to ${reconnected.deviceName}.`);
                    }
                  })
                  .catch((err) => {
                    if (!cancelled) {
                      setNotice(null);
                      setError(`Auto-reconnect failed: ${extractErrorMessage(err)}`);
                    }
                  });
              }
            }, 1500);
          }
        }
      );
      renderer.connect(session.wsPort, session.streamToken, session.codec);
    }

    const timer = window.setInterval(() => {
      void getMirrorSessionStats(session.sessionId)
        .then((nextStats) => {
          setStats(nextStats);
          if (nextStats.lastError) {
            setError(nextStats.lastError);
          }
        })
        .catch(() => {
          // Session ended or stopped
        });
    }, 1000);

    return () => {
      cancelled = true;
      window.clearInterval(timer);
      renderer?.dispose();
      audioPlayer?.dispose();
      audioPlayerRef.current = null;
    };
  }, [session]);

  useEffect(() => {
    const onGlobalKey = (e: KeyboardEvent) => {
      if (e.key === "F11") {
        e.preventDefault();
        const next = !isFullscreen;
        onFullscreenChange(next);
        void setWindowFullscreen(next);
      } else if (e.key === "Escape" && isFullscreen) {
        onFullscreenChange(false);
        void setWindowFullscreen(false);
      }
    };
    window.addEventListener("keydown", onGlobalKey);
    return () => window.removeEventListener("keydown", onGlobalKey);
  }, [isFullscreen, onFullscreenChange]);

  useEffect(() => {
    if (typeof window === "undefined" || !("__TAURI_INTERNALS__" in window)) {
      return;
    }
    let unlisten: (() => void) | undefined;
    void getCurrentWebviewWindow()
      .onDragDropEvent(async (event) => {
        if (event.payload.type === "over" || event.payload.type === "enter") {
          setIsDragOver(true);
        } else if (event.payload.type === "leave") {
          setIsDragOver(false);
        } else if (event.payload.type === "drop") {
          setIsDragOver(false);
          const target = session?.serial ?? serialInput.trim();
          if (!target) {
            setError("Select or connect a device before dropping files.");
            return;
          }
          setError(null);
          setNotice("Transferring dropped file(s)...");
          try {
            for (const filePath of event.payload.paths) {
              const name = filePath.split(/[/\\]/).pop() ?? filePath;
              if (filePath.toLowerCase().endsWith(".apk")) {
                await installApkOnDevice(target, filePath);
                setNotice(`Installed APK: ${name}`);
              } else {
                const rec = await pushFileToDevice(target, filePath, "/sdcard/Download");
                setNotice(`Pushed ${name} to ${rec.remotePath}`);
              }
            }
          } catch (err) {
            setNotice(null);
            setError(extractErrorMessage(err));
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      });

    return () => {
      unlisten?.();
    };
  }, [session?.serial, serialInput]);

  function handleToggleMute() {
    const next = !audioMuted;
    setAudioMuted(next);
    audioPlayerRef.current?.setMuted(next);
  }

  function handleToggleAlwaysOnTop() {
    const next = !alwaysOnTop;
    setAlwaysOnTop(next);
    void setWindowAlwaysOnTop(next).catch((err) => {
      setError(extractErrorMessage(err));
    });
  }

  function handleToggleFullscreen() {
    const next = !isFullscreen;
    onFullscreenChange(next);
    void setWindowFullscreen(next).catch((err) => {
      setError(extractErrorMessage(err));
    });
  }

  async function handleStart() {
    const target = serialInput.trim();
    if (!target) {
      setError("Select an authorized device in My Devices or enter a device serial.");
      return;
    }

    setBusy(true);
    setError(null);
    try {
      const info = await startMirrorSession(target, QUALITY_PRESETS[qualityPreset]);
      setSession(info);
    } catch (err) {
      setError(extractErrorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleStop() {
    if (!session) return;
    setBusy(true);
    setError(null);
    try {
      await stopMirrorSession(session.sessionId);
      setSession(null);
      setStats(null);
      setMetrics(null);
    } catch (err) {
      setError(extractErrorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  function activeDimensions() {
    const w = metrics?.videoWidth || session?.width || 1080;
    const h = metrics?.videoHeight || session?.height || 1920;
    return { w, h };
  }

  function handlePointerDown(e: React.PointerEvent<HTMLCanvasElement>) {
    if (!session || !canvasRef.current) return;
    canvasRef.current.focus();
    canvasRef.current.setPointerCapture(e.pointerId);
    setIsPointerDown(true);
    const { w, h } = activeDimensions();
    const pos = mapPointerToDevice(canvasRef.current, e.clientX, e.clientY, w, h);
    void sendTouchEvent(session.sessionId, TOUCH_DOWN, pos.x, pos.y, w, h);
  }

  function handlePointerMove(e: React.PointerEvent<HTMLCanvasElement>) {
    if (!session || !canvasRef.current || !isPointerDown) return;
    const { w, h } = activeDimensions();
    const pos = mapPointerToDevice(canvasRef.current, e.clientX, e.clientY, w, h);
    void sendTouchEvent(session.sessionId, TOUCH_MOVE, pos.x, pos.y, w, h);
  }

  function handlePointerUp(e: React.PointerEvent<HTMLCanvasElement>) {
    if (!session || !canvasRef.current || !isPointerDown) return;
    setIsPointerDown(false);
    const { w, h } = activeDimensions();
    const pos = mapPointerToDevice(canvasRef.current, e.clientX, e.clientY, w, h);
    void sendTouchEvent(session.sessionId, TOUCH_UP, pos.x, pos.y, w, h);
  }

  function handleWheel(e: React.WheelEvent<HTMLCanvasElement>) {
    if (!session || !canvasRef.current) return;
    const { w, h } = activeDimensions();
    const pos = mapPointerToDevice(canvasRef.current, e.clientX, e.clientY, w, h);
    const hscroll = normalizeWheelDeltaToI16(e.deltaX);
    const vscroll = normalizeWheelDeltaToI16(e.deltaY);
    void sendScrollEvent(session.sessionId, pos.x, pos.y, w, h, hscroll, vscroll);
  }

  function handleKeyDown(e: React.KeyboardEvent<HTMLCanvasElement>) {
    if (!session) return;
    const special = mapSpecialKeyToAndroidKeycode(e.code);
    if (special !== null) {
      e.preventDefault();
      void sendKeycodeEvent(session.sessionId, KEY_DOWN, special);
      return;
    }

    if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      void sendTextInput(session.sessionId, e.key);
    }
  }

  function handleKeyUp(e: React.KeyboardEvent<HTMLCanvasElement>) {
    if (!session) return;
    const special = mapSpecialKeyToAndroidKeycode(e.code);
    if (special !== null) {
      e.preventDefault();
      void sendKeycodeEvent(session.sessionId, KEY_UP, special);
    }
  }

  function triggerNav(action: DeviceNavAction) {
    if (!session) return;
    void sendDeviceAction(session.sessionId, action).catch((err) => {
      setError(extractErrorMessage(err));
    });
  }

  async function handleScreenshot() {
    const target = session?.serial ?? serialInput.trim();
    if (!target) {
      setError("Enter a device serial or start a session first.");
      return;
    }
    setError(null);
    setNotice(null);
    try {
      const ts = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
      const chosenPath = await save({
        defaultPath: `AryoMirror_Screenshot_${ts}.png`,
        filters: [{ name: "PNG Image", extensions: ["png"] }],
        title: "Save Screenshot",
      });
      if (!chosenPath) return;

      const rec = await captureScreenshot(target, session?.sessionId, chosenPath);
      setNotice(`Screenshot saved: ${rec.filePath}`);
    } catch (err) {
      setError(extractErrorMessage(err));
    }
  }

  async function handleToggleRecording() {
    if (!session) return;
    setError(null);
    setNotice(null);
    try {
      if (!recording) {
        const ts = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
        const chosenPath = await save({
          defaultPath: `AryoMirror_Recording_${ts}.mp4`,
          filters: [{ name: "MP4 Video", extensions: ["mp4"] }],
          title: "Save Screen Recording",
        });
        if (!chosenPath) return;

        const path = await startRecording(session.sessionId, chosenPath);
        setRecording(true);
        setNotice(`Recording started: ${path}`);
      } else {
        const rec = await stopRecording(session.sessionId);
        setRecording(false);
        setNotice(`Recording saved (${(rec.fileSizeBytes / 1024).toFixed(1)} KB): ${rec.filePath}`);
      }
    } catch (err) {
      setRecording(false);
      setError(extractErrorMessage(err));
    }
  }

  async function handleSendClipboard(e: React.FormEvent) {
    e.preventDefault();
    if (!session || !clipboardText.trim()) return;
    setError(null);
    try {
      await sendClipboardText(session.sessionId, clipboardText, true);
      setNotice("Clipboard synced to device.");
      setClipboardText("");
    } catch (err) {
      setError(extractErrorMessage(err));
    }
  }

  return (
    <div className="flex h-full flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-800 bg-[#1E293B] px-4 py-3">
        <div className="flex flex-wrap items-center gap-2">
          <input
            type="text"
            placeholder="Device serial (e.g. R5CT123456A)"
            value={serialInput}
            onChange={(e) => setSerialInput(e.target.value)}
            disabled={Boolean(session)}
            className="w-52 rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-1.5 font-mono text-xs text-[#F8FAFC] outline-none focus:border-[#0D9488] disabled:opacity-60"
          />
          <select
            value={qualityPreset}
            onChange={(e) => setQualityPreset(e.target.value as QualityPreset)}
            disabled={Boolean(session)}
            title="Stream quality & latency preset"
            className="rounded-lg border border-slate-700 bg-[#0F172A] px-2.5 py-1.5 text-xs text-[#F8FAFC] outline-none focus:border-[#0D9488] disabled:opacity-60"
          >
            <option value="low_latency">Low Latency (720p • 2.5M)</option>
            <option value="balanced">Balanced (1280p • 4M)</option>
            <option value="high">High (1920p • 8M)</option>
          </select>
          {!session ? (
            <button
              type="button"
              onClick={() => void handleStart()}
              disabled={busy}
              className="inline-flex items-center gap-1.5 rounded-lg bg-[#0D9488] px-3.5 py-1.5 text-xs font-semibold text-white transition-colors hover:bg-[#14B8A6] disabled:opacity-50"
            >
              <MonitorPlay className="h-3.5 w-3.5" />
              <span>{busy ? "Starting Mirror..." : "Start Mirroring"}</span>
            </button>
          ) : (
            <button
              type="button"
              onClick={() => void handleStop()}
              disabled={busy}
              className="inline-flex items-center gap-1.5 rounded-lg bg-rose-600 px-3.5 py-1.5 text-xs font-semibold text-white transition-colors hover:bg-rose-500 disabled:opacity-50"
            >
              <Square className="h-3.5 w-3.5" />
              <span>Stop Mirroring</span>
            </button>
          )}
          <label className="ml-2 inline-flex cursor-pointer items-center gap-1.5 text-xs text-[#94A3B8]">
            <input
              type="checkbox"
              checked={autoReconnect}
              onChange={(e) => setAutoReconnect(e.target.checked)}
              className="rounded border-slate-600 bg-[#0F172A] accent-[#0D9488]"
            />
            <span>Auto-Reconnect</span>
          </label>
        </div>

        {activeSessions.length > 1 && (
          <div className="flex flex-wrap items-center gap-1.5">
            {activeSessions.map((s) => (
              <button
                key={s.sessionId}
                type="button"
                onClick={() => setSession(s)}
                className={`rounded-md px-2.5 py-1 text-[11px] font-medium transition-colors ${
                  session?.sessionId === s.sessionId
                    ? "bg-[#0D9488] text-white"
                    : "bg-[#0F172A] text-[#94A3B8] hover:text-[#F8FAFC]"
                }`}
              >
                {s.deviceName}
              </button>
            ))}
          </div>
        )}

        <div className="flex flex-wrap items-center gap-1.5">
          <NavButton
            icon={<ArrowLeft className="h-3.5 w-3.5" />}
            label="Back"
            disabled={!session}
            onClick={() => triggerNav("back")}
          />
          <NavButton
            icon={<Circle className="h-3.5 w-3.5" />}
            label="Home"
            disabled={!session}
            onClick={() => triggerNav("home")}
          />
          <NavButton
            icon={<SquareStack className="h-3.5 w-3.5" />}
            label="Recents"
            disabled={!session}
            onClick={() => triggerNav("recents")}
          />
          <NavButton
            icon={<Volume2 className="h-3.5 w-3.5" />}
            label="Vol+"
            disabled={!session}
            onClick={() => triggerNav("volume_up")}
          />
          <NavButton
            icon={<Volume1 className="h-3.5 w-3.5" />}
            label="Vol-"
            disabled={!session}
            onClick={() => triggerNav("volume_down")}
          />
          <NavButton
            icon={<RotateCcw className="h-3.5 w-3.5" />}
            label="Rotate"
            disabled={!session}
            onClick={() => triggerNav("rotate")}
          />
          <NavButton
            icon={<Power className="h-3.5 w-3.5" />}
            label="Power"
            disabled={!session}
            onClick={() => triggerNav("power")}
          />
          <button
            type="button"
            onClick={() => void handleScreenshot()}
            disabled={!session && !serialInput.trim()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-[#0F172A] px-2.5 py-1.5 text-xs text-[#F8FAFC] transition-colors hover:border-[#0D9488] hover:text-[#14B8A6] disabled:cursor-not-allowed disabled:opacity-40"
          >
            <Camera className="h-3.5 w-3.5" />
            <span>Screenshot</span>
          </button>
          <button
            type="button"
            onClick={() => void handleToggleRecording()}
            disabled={!session}
            className={`inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs transition-colors disabled:cursor-not-allowed disabled:opacity-40 ${
              recording
                ? "border-rose-500 bg-rose-600/20 text-rose-200"
                : "border-slate-700 bg-[#0F172A] text-[#F8FAFC] hover:border-[#0D9488] hover:text-[#14B8A6]"
            }`}
          >
            <Video className="h-3.5 w-3.5" />
            <span>{recording ? "Stop Rec" : "Record"}</span>
          </button>
          <button
            type="button"
            onClick={handleToggleMute}
            disabled={!session || audioStatus === "unsupported"}
            title={audioMuted ? "Unmute device audio" : "Mute device audio"}
            className={`inline-flex items-center gap-1 rounded-lg border px-2.5 py-1.5 text-xs transition-colors disabled:cursor-not-allowed disabled:opacity-40 ${
              audioMuted
                ? "border-amber-500/50 bg-amber-950/30 text-amber-200"
                : "border-slate-700 bg-[#0F172A] text-[#F8FAFC] hover:border-[#0D9488] hover:text-[#14B8A6]"
            }`}
          >
            {audioMuted ? (
              <VolumeX className="h-3.5 w-3.5" />
            ) : (
              <Volume2 className="h-3.5 w-3.5" />
            )}
            <span>{audioMuted ? "Muted" : "Audio"}</span>
          </button>
          <button
            type="button"
            onClick={handleToggleAlwaysOnTop}
            title="Keep AryoMirror window above other windows"
            className={`inline-flex items-center gap-1 rounded-lg border px-2.5 py-1.5 text-xs transition-colors ${
              alwaysOnTop
                ? "border-[#0D9488] bg-[#0D9488]/20 text-[#14B8A6]"
                : "border-slate-700 bg-[#0F172A] text-[#F8FAFC] hover:border-[#0D9488] hover:text-[#14B8A6]"
            }`}
          >
            {alwaysOnTop ? (
              <Pin className="h-3.5 w-3.5" />
            ) : (
              <PinOff className="h-3.5 w-3.5" />
            )}
            <span>Pin</span>
          </button>
          <button
            type="button"
            onClick={handleToggleFullscreen}
            title="Toggle fullscreen (F11 / Esc)"
            className={`inline-flex items-center gap-1 rounded-lg border px-2.5 py-1.5 text-xs transition-colors ${
              isFullscreen
                ? "border-[#0D9488] bg-[#0D9488]/20 text-[#14B8A6]"
                : "border-slate-700 bg-[#0F172A] text-[#F8FAFC] hover:border-[#0D9488] hover:text-[#14B8A6]"
            }`}
          >
            {isFullscreen ? (
              <Minimize2 className="h-3.5 w-3.5" />
            ) : (
              <Maximize2 className="h-3.5 w-3.5" />
            )}
            <span>{isFullscreen ? "Exit Full" : "Full"}</span>
          </button>
        </div>
      </div>

      {session && !isFullscreen && (
        <form
          onSubmit={handleSendClipboard}
          className="flex items-center gap-2 rounded-xl border border-slate-800 bg-[#1E293B] px-4 py-2"
        >
          <input
            type="text"
            placeholder="Type or paste text to sync clipboard to Android device..."
            value={clipboardText}
            onChange={(e) => setClipboardText(e.target.value)}
            className="flex-1 rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-1.5 text-xs text-[#F8FAFC] outline-none focus:border-[#0D9488]"
          />
          <button
            type="submit"
            disabled={!clipboardText.trim()}
            className="inline-flex items-center gap-1.5 rounded-lg bg-[#0D9488] px-3 py-1.5 text-xs font-semibold text-white hover:bg-[#14B8A6] disabled:opacity-40"
          >
            <ClipboardPaste className="h-3.5 w-3.5" />
            <span>Sync & Paste</span>
          </button>
        </form>
      )}

      {notice && (
        <div className="rounded-xl border border-[#0D9488]/40 bg-[#0D9488]/10 p-3 text-xs text-[#14B8A6]">
          {notice}
        </div>
      )}

      {error && (
        <div className="rounded-xl border border-rose-500/40 bg-rose-950/30 p-3 text-xs text-rose-200">
          {error}
        </div>
      )}

      {session ? (
        <div className="flex min-h-0 flex-1 flex-col gap-3">
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-slate-800 bg-[#1E293B]/70 px-4 py-2 text-xs">
            <div className="flex items-center gap-3">
              <span className="font-semibold text-[#F8FAFC]">{session.deviceName}</span>
              <span className="font-mono text-[#94A3B8]">
                {metrics?.videoWidth ?? session.width}×{metrics?.videoHeight ?? session.height}
              </span>
              <span className="rounded bg-[#0D9488]/20 px-2 py-0.5 font-mono text-[11px] text-[#14B8A6]">
                {metrics?.mode === "webcodecs"
                  ? `WebCodecs (${metrics.codecString ?? session.codec})`
                  : metrics?.mode === "fallback"
                    ? "Fallback Mode"
                    : "Connecting..."}
              </span>
              {session.audioCodec && (
                <span className="rounded bg-slate-800 px-2 py-0.5 font-mono text-[11px] text-[#94A3B8]">
                  Audio: {session.audioCodec.toUpperCase()} ({audioMuted ? "muted" : audioStatus})
                </span>
              )}
            </div>
            <div className="flex items-center gap-4 font-mono text-[#94A3B8]">
              <span>FPS: <strong className="text-[#14B8A6]">{metrics?.fps ?? 0}</strong></span>
              <span>Decoded: <strong className="text-[#F8FAFC]">{metrics?.decodedFrames ?? 0}</strong></span>
              <span>Packets: <strong className="text-[#F8FAFC]">{stats?.packetsReceived ?? 0}</strong></span>
            </div>
          </div>

          {metrics?.diagnostic && (
            <div className="rounded-lg border border-amber-500/40 bg-amber-950/30 px-4 py-2 text-xs text-amber-200">
              {metrics.diagnostic}
            </div>
          )}

          <div
            className={`relative flex min-h-0 flex-1 items-center justify-center rounded-xl border bg-[#070B14] p-3 transition-colors ${
              isDragOver ? "border-[#14B8A6] ring-2 ring-[#0D9488]/50" : "border-slate-800"
            }`}
          >
            {isDragOver && (
              <div className="pointer-events-none absolute inset-0 z-10 flex flex-col items-center justify-center rounded-xl bg-[#0F172A]/85 text-center">
                <Upload className="h-10 w-10 text-[#14B8A6]" />
                <p className="mt-2 text-sm font-semibold text-[#F8FAFC]">
                  Drop File or APK Here
                </p>
                <p className="mt-1 text-xs text-[#94A3B8]">
                  .apk installs automatically • other files push to /sdcard/Download
                </p>
              </div>
            )}
            <canvas
              ref={canvasRef}
              tabIndex={0}
              onPointerDown={handlePointerDown}
              onPointerMove={handlePointerMove}
              onPointerUp={handlePointerUp}
              onPointerCancel={handlePointerUp}
              onWheel={handleWheel}
              onKeyDown={handleKeyDown}
              onKeyUp={handleKeyUp}
              className="max-h-full max-w-full cursor-crosshair rounded-lg bg-black shadow-2xl outline-none focus:ring-2 focus:ring-[#0D9488]/60"
            />
          </div>
        </div>
      ) : (
        <div className="flex flex-1 flex-col items-center justify-center rounded-xl border border-slate-800 bg-[#0B1120] p-8 text-center">
          <MonitorOff className="h-12 w-12 text-[#94A3B8]" />
          <h3 className="mt-4 text-sm font-semibold text-[#F8FAFC]">
            Mirroring Viewport Ready
          </h3>
          <p className="mt-1 max-w-md text-xs text-[#94A3B8]">
            Start a session above (or click Mirror on an authorized device in My Devices) to stream real-time video and control the device with mouse, touch, scroll, and keyboard.
          </p>
        </div>
      )}
    </div>
  );
}

function NavButton({
  icon,
  label,
  disabled,
  onClick,
}: {
  icon: React.ReactNode;
  label: string;
  disabled: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={onClick}
      className="inline-flex items-center gap-1 rounded-lg border border-slate-700 bg-[#0F172A] px-2.5 py-1.5 text-xs text-[#F8FAFC] transition-colors hover:border-[#0D9488] hover:text-[#14B8A6] disabled:cursor-not-allowed disabled:opacity-40"
    >
      {icon}
      <span>{label}</span>
    </button>
  );
}
