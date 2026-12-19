import { useCallback, useEffect, useMemo, useState } from "react";
import { save } from "@tauri-apps/plugin-dialog";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  ArrowLeft,
  Camera,
  Circle,
  ClipboardPaste,
  LayoutGrid,
  Maximize2,
  Minimize2,
  MonitorOff,
  MonitorPlay,
  Pin,
  PinOff,
  Plus,
  Power,
  RefreshCw,
  RotateCcw,
  Square,
  SquareStack,
  Upload,
  Video,
  Volume1,
  Volume2,
} from "lucide-react";
import type {
  DiscoveredDevice,
  ScrcpyLaunchConfig,
  ScrcpySessionInfo,
} from "../types/ipc";
import {
  captureScreenshot,
  extractErrorMessage,
  installApkOnDevice,
  listActiveSessions,
  pushFileToDevice,
  scanDevices,
  sendClipboardText,
  sendDeviceAction,
  setWindowAlwaysOnTop,
  setWindowFullscreen,
  startMirrorSession,
  startRecording,
  stopMirrorSession,
  stopRecording,
} from "../services/tauriClient";
import { type DeviceNavAction } from "../engine/inputMapper";
import { DeviceMirrorPane } from "../components/mirror/DeviceMirrorPane";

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
  const [devices, setDevices] = useState<DiscoveredDevice[]>([]);
  const [serialInput, setSerialInput] = useState(selectedSerial ?? "");
  const [qualityPreset, setQualityPreset] = useState<QualityPreset>("balanced");
  const [sessions, setSessions] = useState<ScrcpySessionInfo[]>([]);
  const [focusedSessionId, setFocusedSessionId] = useState<string | null>(null);
  const [viewMode, setViewMode] = useState<"grid" | "focus">("grid");
  const [autoReconnect, setAutoReconnect] = useState(true);
  const [alwaysOnTop, setAlwaysOnTop] = useState(false);
  const [busy, setBusy] = useState(false);
  const [recordingSessionId, setRecordingSessionId] = useState<string | null>(null);
  const [clipboardText, setClipboardText] = useState("");
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [isDragOver, setIsDragOver] = useState(false);

  const focusedSession = useMemo(() => {
    if (sessions.length === 0) return null;
    return (
      sessions.find((s) => s.sessionId === focusedSessionId) ?? sessions[0]
    );
  }, [sessions, focusedSessionId]);

  const refreshDevices = useCallback(async () => {
    try {
      const inv = await scanDevices();
      const authorized = inv.liveDevices.filter((d) => d.state === "device");
      setDevices(authorized);
      setSerialInput((prev) => {
        if (prev.trim()) return prev;
        return selectedSerial ?? authorized[0]?.serial ?? "";
      });
    } catch {
      // Ignore if ADB unavailable
    }
  }, [selectedSerial]);

  useEffect(() => {
    if (selectedSerial) {
      setSerialInput(selectedSerial);
      const existing = sessions.find((s) => s.serial === selectedSerial);
      if (existing) {
        setFocusedSessionId(existing.sessionId);
      }
    }
  }, [selectedSerial, sessions]);

  useEffect(() => {
    void refreshDevices();
    void listActiveSessions().then((list) => {
      if (list.length > 0) {
        setSessions(list);
        setFocusedSessionId((prev) => prev ?? list[0].sessionId);
      }
    });
  }, [refreshDevices]);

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
          const target = focusedSession?.serial ?? serialInput.trim();
          if (!target) {
            setError("Select or connect a device before dropping files.");
            return;
          }
          setError(null);
          setNotice(`Transferring dropped file(s) to ${target}...`);
          try {
            for (const filePath of event.payload.paths) {
              const name = filePath.split(/[/\\]/).pop() ?? filePath;
              if (filePath.toLowerCase().endsWith(".apk")) {
                await installApkOnDevice(target, filePath);
                setNotice(`Installed APK on ${target}: ${name}`);
              } else {
                const rec = await pushFileToDevice(target, filePath, "/sdcard/Download");
                setNotice(`Pushed ${name} to ${target}: ${rec.remotePath}`);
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
  }, [focusedSession?.serial, serialInput]);

  async function handleStartOrAdd() {
    const target = serialInput.trim();
    if (!target) {
      setError("Select an authorized device or enter a device serial.");
      return;
    }

    const existing = sessions.find((s) => s.serial === target);
    if (existing) {
      setFocusedSessionId(existing.sessionId);
      setNotice(`${existing.deviceName} is already mirroring.`);
      return;
    }

    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const info = await startMirrorSession(target, QUALITY_PRESETS[qualityPreset]);
      setSessions((prev) => {
        const filtered = prev.filter((s) => s.sessionId !== info.sessionId);
        return [...filtered, info];
      });
      setFocusedSessionId(info.sessionId);

      // Auto-pick next unmirrored device in selector for convenience
      const nextUnmirrored = devices.find(
        (d) => d.serial !== target && !sessions.some((s) => s.serial === d.serial)
      );
      if (nextUnmirrored) {
        setSerialInput(nextUnmirrored.serial);
      }
    } catch (err) {
      setError(extractErrorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleStopSession(sessionId: string) {
    setBusy(true);
    setError(null);
    try {
      await stopMirrorSession(sessionId);
      setSessions((prev) => prev.filter((s) => s.sessionId !== sessionId));
      if (recordingSessionId === sessionId) {
        setRecordingSessionId(null);
      }
      if (focusedSessionId === sessionId) {
        setFocusedSessionId(null);
      }
    } catch (err) {
      setError(extractErrorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  async function handleStopAll() {
    setBusy(true);
    setError(null);
    try {
      for (const s of sessions) {
        await stopMirrorSession(s.sessionId);
      }
      setSessions([]);
      setFocusedSessionId(null);
      setRecordingSessionId(null);
    } catch (err) {
      setError(extractErrorMessage(err));
    } finally {
      setBusy(false);
    }
  }

  function handleSessionReplaced(oldId: string, next: ScrcpySessionInfo) {
    setSessions((prev) => prev.map((s) => (s.sessionId === oldId ? next : s)));
    setFocusedSessionId((prev) => (prev === oldId ? next.sessionId : prev));
  }

  function triggerNav(action: DeviceNavAction) {
    if (!focusedSession) return;
    void sendDeviceAction(focusedSession.sessionId, action).catch((err) => {
      setError(extractErrorMessage(err));
    });
  }

  async function handleScreenshot() {
    const target = focusedSession?.serial ?? serialInput.trim();
    if (!target) {
      setError("Select or start a device first.");
      return;
    }
    setError(null);
    setNotice(null);
    try {
      const ts = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
      const chosenPath = await save({
        defaultPath: `AryoMirror_Screenshot_${ts}.png`,
        filters: [{ name: "PNG Image", extensions: ["png"] }],
        title: `Save Screenshot (${target})`,
      });
      if (!chosenPath) return;

      const rec = await captureScreenshot(target, focusedSession?.sessionId, chosenPath);
      setNotice(`Screenshot saved: ${rec.filePath}`);
    } catch (err) {
      setError(extractErrorMessage(err));
    }
  }

  async function handleToggleRecording() {
    if (!focusedSession) return;
    setError(null);
    setNotice(null);
    try {
      if (!recordingSessionId) {
        const ts = new Date().toISOString().replace(/[:.]/g, "-").slice(0, 19);
        const chosenPath = await save({
          defaultPath: `AryoMirror_Recording_${ts}.mp4`,
          filters: [{ name: "MP4 Video", extensions: ["mp4"] }],
          title: `Save Screen Recording (${focusedSession.deviceName})`,
        });
        if (!chosenPath) return;

        const path = await startRecording(focusedSession.sessionId, chosenPath);
        setRecordingSessionId(focusedSession.sessionId);
        setNotice(`Recording ${focusedSession.deviceName}: ${path}`);
      } else {
        const rec = await stopRecording(recordingSessionId);
        setRecordingSessionId(null);
        setNotice(`Recording saved (${(rec.fileSizeBytes / 1024).toFixed(1)} KB): ${rec.filePath}`);
      }
    } catch (err) {
      setRecordingSessionId(null);
      setError(extractErrorMessage(err));
    }
  }

  async function handleSendClipboard(e: React.FormEvent) {
    e.preventDefault();
    if (!focusedSession || !clipboardText.trim()) return;
    setError(null);
    try {
      await sendClipboardText(focusedSession.sessionId, clipboardText, true);
      setNotice(`Clipboard synced to ${focusedSession.deviceName}.`);
      setClipboardText("");
    } catch (err) {
      setError(extractErrorMessage(err));
    }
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

  const displayedSessions =
    viewMode === "focus" && focusedSession ? [focusedSession] : sessions;

  const gridColsClass =
    displayedSessions.length <= 1
      ? "grid-cols-1"
      : displayedSessions.length === 2
        ? "grid-cols-1 md:grid-cols-2"
        : "grid-cols-1 md:grid-cols-2 xl:grid-cols-3";

  return (
    <div className="flex h-full flex-col gap-3">
      <div className="flex flex-wrap items-center justify-between gap-2.5 rounded-xl border border-slate-800 bg-[#1E293B] px-4 py-3">
        <div className="flex flex-wrap items-center gap-2">
          {devices.length > 0 ? (
            <select
              value={serialInput}
              onChange={(e) => setSerialInput(e.target.value)}
              className="w-52 rounded-lg border border-slate-700 bg-[#0F172A] px-2.5 py-1.5 text-xs text-[#F8FAFC] outline-none focus:border-[#0D9488]"
            >
              {devices.map((d) => {
                const active = sessions.some((s) => s.serial === d.serial);
                return (
                  <option key={d.serial} value={d.serial}>
                    {d.marketName ?? d.model ?? d.serial} ({d.serial})
                    {active ? " • Active" : ""}
                  </option>
                );
              })}
            </select>
          ) : (
            <input
              type="text"
              placeholder="Device serial (e.g. R5CT123456A)"
              value={serialInput}
              onChange={(e) => setSerialInput(e.target.value)}
              className="w-48 rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-1.5 font-mono text-xs text-[#F8FAFC] outline-none focus:border-[#0D9488]"
            />
          )}

          <button
            type="button"
            onClick={() => void refreshDevices()}
            title="Refresh connected devices"
            className="rounded-lg border border-slate-700 bg-[#0F172A] p-1.5 text-[#94A3B8] hover:border-[#0D9488] hover:text-[#14B8A6]"
          >
            <RefreshCw className="h-3.5 w-3.5" />
          </button>

          <select
            value={qualityPreset}
            onChange={(e) => setQualityPreset(e.target.value as QualityPreset)}
            title="Stream quality & latency preset for next device"
            className="rounded-lg border border-slate-700 bg-[#0F172A] px-2.5 py-1.5 text-xs text-[#F8FAFC] outline-none focus:border-[#0D9488]"
          >
            <option value="low_latency">Low Latency (720p • 2.5M)</option>
            <option value="balanced">Balanced (1280p • 4M)</option>
            <option value="high">High (1920p • 8M)</option>
          </select>

          <button
            type="button"
            onClick={() => void handleStartOrAdd()}
            disabled={busy}
            className="inline-flex items-center gap-1.5 rounded-lg bg-[#0D9488] px-3.5 py-1.5 text-xs font-semibold text-white transition-colors hover:bg-[#14B8A6] disabled:opacity-50"
          >
            {sessions.length > 0 ? (
              <Plus className="h-3.5 w-3.5" />
            ) : (
              <MonitorPlay className="h-3.5 w-3.5" />
            )}
            <span>
              {busy
                ? "Starting..."
                : sessions.length > 0
                  ? "Add / Start Mirror"
                  : "Start Mirroring"}
            </span>
          </button>

          {sessions.length > 1 && (
            <>
              <button
                type="button"
                onClick={() =>
                  setViewMode((prev) => (prev === "grid" ? "focus" : "grid"))
                }
                className="inline-flex items-center gap-1 rounded-lg border border-slate-700 bg-[#0F172A] px-2.5 py-1.5 text-xs text-[#14B8A6] hover:border-[#0D9488]"
              >
                <LayoutGrid className="h-3.5 w-3.5" />
                <span>{viewMode === "grid" ? "Grid View" : "Focus View"}</span>
              </button>
              <button
                type="button"
                onClick={() => void handleStopAll()}
                disabled={busy}
                className="inline-flex items-center gap-1 rounded-lg bg-rose-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-rose-500 disabled:opacity-50"
              >
                <Square className="h-3 w-3" />
                <span>Stop All ({sessions.length})</span>
              </button>
            </>
          )}

          <label className="ml-1 inline-flex cursor-pointer items-center gap-1.5 text-xs text-[#94A3B8]">
            <input
              type="checkbox"
              checked={autoReconnect}
              onChange={(e) => setAutoReconnect(e.target.checked)}
              className="rounded border-slate-600 bg-[#0F172A] accent-[#0D9488]"
            />
            <span>Auto-Reconnect</span>
          </label>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {focusedSession && sessions.length > 1 && (
            <span className="mr-1 rounded bg-[#0D9488]/15 px-2 py-1 text-[11px] font-medium text-[#14B8A6]">
              Target: {focusedSession.deviceName}
            </span>
          )}
          <NavButton
            icon={<ArrowLeft className="h-3.5 w-3.5" />}
            label="Back"
            disabled={!focusedSession}
            onClick={() => triggerNav("back")}
          />
          <NavButton
            icon={<Circle className="h-3.5 w-3.5" />}
            label="Home"
            disabled={!focusedSession}
            onClick={() => triggerNav("home")}
          />
          <NavButton
            icon={<SquareStack className="h-3.5 w-3.5" />}
            label="Recents"
            disabled={!focusedSession}
            onClick={() => triggerNav("recents")}
          />
          <NavButton
            icon={<Volume2 className="h-3.5 w-3.5" />}
            label="Vol+"
            disabled={!focusedSession}
            onClick={() => triggerNav("volume_up")}
          />
          <NavButton
            icon={<Volume1 className="h-3.5 w-3.5" />}
            label="Vol-"
            disabled={!focusedSession}
            onClick={() => triggerNav("volume_down")}
          />
          <NavButton
            icon={<RotateCcw className="h-3.5 w-3.5" />}
            label="Rotate"
            disabled={!focusedSession}
            onClick={() => triggerNav("rotate")}
          />
          <NavButton
            icon={<Power className="h-3.5 w-3.5" />}
            label="Power"
            disabled={!focusedSession}
            onClick={() => triggerNav("power")}
          />
          <button
            type="button"
            onClick={() => void handleScreenshot()}
            disabled={!focusedSession && !serialInput.trim()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-[#0F172A] px-2.5 py-1.5 text-xs text-[#F8FAFC] transition-colors hover:border-[#0D9488] hover:text-[#14B8A6] disabled:cursor-not-allowed disabled:opacity-40"
          >
            <Camera className="h-3.5 w-3.5" />
            <span>Screenshot</span>
          </button>
          <button
            type="button"
            onClick={() => void handleToggleRecording()}
            disabled={!focusedSession}
            className={`inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 text-xs transition-colors disabled:cursor-not-allowed disabled:opacity-40 ${
              recordingSessionId
                ? "border-rose-500 bg-rose-600/20 text-rose-200"
                : "border-slate-700 bg-[#0F172A] text-[#F8FAFC] hover:border-[#0D9488] hover:text-[#14B8A6]"
            }`}
          >
            <Video className="h-3.5 w-3.5" />
            <span>{recordingSessionId ? "Stop Rec" : "Record"}</span>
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
            {alwaysOnTop ? <Pin className="h-3.5 w-3.5" /> : <PinOff className="h-3.5 w-3.5" />}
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

      {focusedSession && !isFullscreen && (
        <form
          onSubmit={handleSendClipboard}
          className="flex items-center gap-2 rounded-xl border border-slate-800 bg-[#1E293B] px-4 py-2"
        >
          <input
            type="text"
            placeholder={`Sync & paste clipboard to ${focusedSession.deviceName}...`}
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

      {sessions.length > 0 ? (
        <div
          className={`relative grid min-h-0 flex-1 gap-3 ${gridColsClass} ${
            isDragOver ? "rounded-xl ring-2 ring-[#0D9488]/60" : ""
          }`}
        >
          {isDragOver && (
            <div className="pointer-events-none absolute inset-0 z-10 flex flex-col items-center justify-center rounded-xl bg-[#0F172A]/85 text-center">
              <Upload className="h-10 w-10 text-[#14B8A6]" />
              <p className="mt-2 text-sm font-semibold text-[#F8FAFC]">
                Drop File or APK Here ({focusedSession?.deviceName ?? "Device"})
              </p>
              <p className="mt-1 text-xs text-[#94A3B8]">
                .apk installs automatically • other files push to /sdcard/Download
              </p>
            </div>
          )}

          {displayedSessions.map((sess) => (
            <DeviceMirrorPane
              key={sess.sessionId}
              session={sess}
              isFocused={focusedSession?.sessionId === sess.sessionId}
              autoReconnect={autoReconnect}
              onFocus={() => setFocusedSessionId(sess.sessionId)}
              onStop={(id) => void handleStopSession(id)}
              onSessionReplaced={handleSessionReplaced}
              onError={setError}
              onNotice={setNotice}
            />
          ))}
        </div>
      ) : (
        <div className="flex flex-1 flex-col items-center justify-center rounded-xl border border-slate-800 bg-[#0B1120] p-8 text-center">
          <MonitorOff className="h-12 w-12 text-[#94A3B8]" />
          <h3 className="mt-4 text-sm font-semibold text-[#F8FAFC]">
            Mirroring Viewport Ready
          </h3>
          <p className="mt-1 max-w-md text-xs text-[#94A3B8]">
            Select a connected device above and click <strong>Start Mirroring</strong>. You can add 2 or more devices simultaneously in Grid View.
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
