import { useEffect, useRef, useState } from "react";
import { Square, Volume2, VolumeX } from "lucide-react";
import type { ScrcpySessionInfo, ScrcpySessionStats } from "../../types/ipc";
import {
  extractErrorMessage,
  getMirrorSessionStats,
  sendKeycodeEvent,
  sendScrollEvent,
  sendTextInput,
  sendTouchEvent,
  startMirrorSession,
} from "../../services/tauriClient";
import {
  ScrcpyCanvasRenderer,
  type RendererMetrics,
} from "../../engine/videoRenderer";
import { ScrcpyAudioPlayer, type AudioStatus } from "../../engine/audioPlayer";
import {
  KEY_DOWN,
  KEY_UP,
  mapPointerToDevice,
  mapSpecialKeyToAndroidKeycode,
  normalizeWheelDeltaToI16,
  TOUCH_DOWN,
  TOUCH_MOVE,
  TOUCH_UP,
} from "../../engine/inputMapper";

interface DeviceMirrorPaneProps {
  session: ScrcpySessionInfo;
  isFocused: boolean;
  autoReconnect: boolean;
  onFocus: () => void;
  onStop: (sessionId: string) => void;
  onSessionReplaced: (oldSessionId: string, nextSession: ScrcpySessionInfo) => void;
  onError: (msg: string) => void;
  onNotice: (msg: string) => void;
}

export function DeviceMirrorPane({
  session,
  isFocused,
  autoReconnect,
  onFocus,
  onStop,
  onSessionReplaced,
  onError,
  onNotice,
}: DeviceMirrorPaneProps) {
  const [stats, setStats] = useState<ScrcpySessionStats | null>(null);
  const [metrics, setMetrics] = useState<RendererMetrics | null>(null);
  const [audioMuted, setAudioMuted] = useState(false);
  const [audioStatus, setAudioStatus] = useState<AudioStatus>("idle");
  const [isPointerDown, setIsPointerDown] = useState(false);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const audioPlayerRef = useRef<ScrcpyAudioPlayer | null>(null);
  const autoReconnectRef = useRef(autoReconnect);

  useEffect(() => {
    autoReconnectRef.current = autoReconnect;
  }, [autoReconnect]);

  useEffect(() => {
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
            onNotice(`Stream ${nextMetrics.mode}; reconnecting ${session.deviceName}...`);
            window.setTimeout(() => {
              if (!cancelled) {
                void startMirrorSession(session.serial)
                  .then((reconnected) => {
                    if (!cancelled) {
                      onSessionReplaced(session.sessionId, reconnected);
                      onNotice(`Reconnected to ${reconnected.deviceName}.`);
                    }
                  })
                  .catch((err) => {
                    if (!cancelled) {
                      onError(
                        `Auto-reconnect failed (${session.serial}): ${extractErrorMessage(err)}`
                      );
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
            onError(`${session.deviceName}: ${nextStats.lastError}`);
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
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [session.sessionId]);

  function activeDimensions() {
    const w = metrics?.videoWidth || session.width || 1080;
    const h = metrics?.videoHeight || session.height || 1920;
    return { w, h };
  }

  function handlePointerDown(e: React.PointerEvent<HTMLCanvasElement>) {
    onFocus();
    if (!canvasRef.current) return;
    canvasRef.current.focus();
    canvasRef.current.setPointerCapture(e.pointerId);
    setIsPointerDown(true);
    const { w, h } = activeDimensions();
    const pos = mapPointerToDevice(canvasRef.current, e.clientX, e.clientY, w, h);
    void sendTouchEvent(session.sessionId, TOUCH_DOWN, pos.x, pos.y, w, h);
  }

  function handlePointerMove(e: React.PointerEvent<HTMLCanvasElement>) {
    if (!canvasRef.current || !isPointerDown) return;
    const { w, h } = activeDimensions();
    const pos = mapPointerToDevice(canvasRef.current, e.clientX, e.clientY, w, h);
    void sendTouchEvent(session.sessionId, TOUCH_MOVE, pos.x, pos.y, w, h);
  }

  function handlePointerUp(e: React.PointerEvent<HTMLCanvasElement>) {
    if (!canvasRef.current || !isPointerDown) return;
    setIsPointerDown(false);
    const { w, h } = activeDimensions();
    const pos = mapPointerToDevice(canvasRef.current, e.clientX, e.clientY, w, h);
    void sendTouchEvent(session.sessionId, TOUCH_UP, pos.x, pos.y, w, h);
  }

  function handleWheel(e: React.WheelEvent<HTMLCanvasElement>) {
    if (!canvasRef.current) return;
    const { w, h } = activeDimensions();
    const pos = mapPointerToDevice(canvasRef.current, e.clientX, e.clientY, w, h);
    const hscroll = normalizeWheelDeltaToI16(e.deltaX);
    const vscroll = normalizeWheelDeltaToI16(e.deltaY);
    void sendScrollEvent(session.sessionId, pos.x, pos.y, w, h, hscroll, vscroll);
  }

  function handleKeyDown(e: React.KeyboardEvent<HTMLCanvasElement>) {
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
    const special = mapSpecialKeyToAndroidKeycode(e.code);
    if (special !== null) {
      e.preventDefault();
      void sendKeycodeEvent(session.sessionId, KEY_UP, special);
    }
  }

  function handleToggleMute(e: React.MouseEvent) {
    e.stopPropagation();
    const next = !audioMuted;
    setAudioMuted(next);
    audioPlayerRef.current?.setMuted(next);
  }

  return (
    <div
      onClick={onFocus}
      className={`flex min-h-0 flex-col overflow-hidden rounded-xl border bg-[#0B1120] transition-colors ${
        isFocused
          ? "border-[#14B8A6] ring-1 ring-[#0D9488]/60"
          : "border-slate-800 hover:border-slate-700"
      }`}
    >
      <div className="flex flex-wrap items-center justify-between gap-2 border-b border-slate-800 bg-[#1E293B]/80 px-3 py-2 text-xs">
        <div className="flex min-w-0 items-center gap-2">
          <span
            className={`h-2 w-2 shrink-0 rounded-full ${
              isFocused ? "bg-[#14B8A6]" : "bg-slate-500"
            }`}
          />
          <span className="truncate font-semibold text-[#F8FAFC]">
            {session.deviceName}
          </span>
          <span className="hidden font-mono text-[11px] text-[#94A3B8] sm:inline">
            {session.serial}
          </span>
          <span className="rounded bg-[#0D9488]/20 px-1.5 py-0.5 font-mono text-[10px] text-[#14B8A6]">
            {metrics?.mode === "webcodecs"
              ? `${metrics.fps} FPS`
              : metrics?.mode === "fallback"
                ? "Fallback"
                : "..."}
          </span>
        </div>

        <div className="flex items-center gap-2">
          <span className="hidden font-mono text-[11px] text-[#94A3B8] md:inline">
            {metrics?.videoWidth ?? session.width}×{metrics?.videoHeight ?? session.height} •{" "}
            {metrics?.decodedFrames ?? 0}/{stats?.packetsReceived ?? 0}
          </span>
          <button
            type="button"
            onClick={handleToggleMute}
            disabled={audioStatus === "unsupported"}
            title={audioMuted ? "Unmute audio" : "Mute audio"}
            className={`rounded border p-1 transition-colors disabled:opacity-40 ${
              audioMuted
                ? "border-amber-500/50 bg-amber-950/30 text-amber-200"
                : "border-slate-700 bg-[#0F172A] text-[#F8FAFC] hover:border-[#0D9488]"
            }`}
          >
            {audioMuted ? (
              <VolumeX className="h-3.5 w-3.5" />
            ) : (
              <Volume2 className="h-3.5 w-3.5" />
            )}
          </button>
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onStop(session.sessionId);
            }}
            title="Stop this device stream"
            className="inline-flex items-center gap-1 rounded bg-rose-600/80 px-2 py-1 text-[11px] font-semibold text-white hover:bg-rose-500"
          >
            <Square className="h-3 w-3" />
            <span>Stop</span>
          </button>
        </div>
      </div>

      {metrics?.diagnostic && (
        <div className="border-b border-amber-500/30 bg-amber-950/30 px-3 py-1.5 text-[11px] text-amber-200">
          {metrics.diagnostic}
        </div>
      )}

      <div className="flex min-h-0 flex-1 items-center justify-center bg-[#070B14] p-2">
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
          className="max-h-full max-w-full cursor-crosshair rounded bg-black shadow-xl outline-none focus:ring-2 focus:ring-[#0D9488]/60"
        />
      </div>
    </div>
  );
}
