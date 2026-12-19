import { useCallback, useEffect, useState } from "react";
import {
  Activity,
  Camera,
  FolderKanban,
  MonitorPlay,
  RefreshCw,
  ShieldCheck,
  Smartphone,
  Usb,
  Video,
  Wifi,
} from "lucide-react";
import type {
  DeviceInventory,
  EnvironmentStatus,
  MediaRecord,
  NavSection,
  ScrcpySessionInfo,
} from "../types/ipc";
import {
  listActiveSessions,
  listRecordings,
  listSavedDevices,
  scanDevices,
} from "../services/tauriClient";

interface DashboardPageProps {
  env: EnvironmentStatus | null;
  error: string | null;
  onNavigate: (section: NavSection) => void;
  onMirrorDevice: (serial: string) => void;
  onBrowseFiles: (serial: string) => void;
}

export function DashboardPage({
  env,
  error,
  onNavigate,
  onMirrorDevice,
  onBrowseFiles,
}: DashboardPageProps) {
  const [inventory, setInventory] = useState<DeviceInventory | null>(null);
  const [activeSessions, setActiveSessions] = useState<ScrcpySessionInfo[]>([]);
  const [recordings, setRecordings] = useState<MediaRecord[]>([]);
  const [scanning, setScanning] = useState(false);

  const webCodecsSupported =
    typeof window !== "undefined" && "VideoDecoder" in window;

  const refreshOverview = useCallback(async () => {
    setScanning(true);
    try {
      const [saved, sessions, media] = await Promise.all([
        listSavedDevices(),
        listActiveSessions(),
        listRecordings(5),
      ]);
      setInventory(saved);
      setActiveSessions(sessions);
      setRecordings(media);

      if (env?.adb.available) {
        const live = await scanDevices();
        setInventory(live);
      }
    } catch {
      // Keep last known state
    } finally {
      setScanning(false);
    }
  }, [env?.adb.available]);

  useEffect(() => {
    void refreshOverview();
  }, [refreshOverview]);

  const liveDevices = inventory?.liveDevices ?? [];
  const authorizedCount = liveDevices.filter((d) => d.state === "device").length;

  return (
    <div className="space-y-6">
      {error && (
        <div className="rounded-xl border border-rose-500/40 bg-rose-950/30 p-4 text-sm text-rose-200">
          System diagnostics error: {error}
        </div>
      )}

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-4">
        <SummaryCard
          icon={<Smartphone className="h-5 w-5 text-[#14B8A6]" />}
          label="Connected Devices"
          value={String(liveDevices.length)}
          detail={
            liveDevices.length > 0
              ? `${authorizedCount} authorized • ${inventory?.savedDevices.length ?? 0} saved`
              : `${inventory?.savedDevices.length ?? 0} saved device(s)`
          }
        />
        <SummaryCard
          icon={<Activity className="h-5 w-5 text-[#14B8A6]" />}
          label="Active Mirroring"
          value={String(activeSessions.length)}
          detail={
            activeSessions.length > 0
              ? activeSessions.map((s) => s.deviceName).join(", ")
              : "No active stream"
          }
        />
        <SummaryCard
          icon={<Video className="h-5 w-5 text-[#14B8A6]" />}
          label="Recent Captures"
          value={String(recordings.length)}
          detail="Screenshots & MP4 recordings"
        />
        <SummaryCard
          icon={<ShieldCheck className="h-5 w-5 text-[#14B8A6]" />}
          label="Engine & Renderer"
          value={env?.adb.available ? "Ready" : "ADB Missing"}
          detail={`scrcpy v${env?.scrcpy.pinnedVersion ?? "2.7"} • ${
            webCodecsSupported ? "WebCodecs HW" : "Fallback"
          }`}
        />
      </div>

      <div className="grid grid-cols-1 gap-6 lg:grid-cols-2">
        <section className="rounded-xl border border-slate-800 bg-[#1E293B] p-5">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2.5">
              <MonitorPlay className="h-5 w-5 text-[#14B8A6]" />
              <h3 className="text-sm font-semibold text-[#F8FAFC]">
                Quick Launch Devices
              </h3>
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => void refreshOverview()}
                disabled={scanning}
                className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-[#0F172A] px-2.5 py-1.5 text-xs text-[#F8FAFC] hover:border-[#0D9488] disabled:opacity-50"
              >
                <RefreshCw className={`h-3.5 w-3.5 ${scanning ? "animate-spin" : ""}`} />
                <span>Scan</span>
              </button>
              <button
                type="button"
                onClick={() => onNavigate("devices")}
                className="rounded-lg bg-[#0D9488]/15 px-2.5 py-1.5 text-xs font-medium text-[#14B8A6] hover:bg-[#0D9488]/25"
              >
                Manage
              </button>
            </div>
          </div>

          {liveDevices.length > 0 ? (
            <div className="mt-4 space-y-2.5">
              {liveDevices.map((dev) => {
                const name = dev.marketName ?? dev.model ?? dev.product ?? dev.serial;
                const isReady = dev.state === "device";
                return (
                  <div
                    key={dev.serial}
                    className="flex items-center justify-between gap-3 rounded-lg bg-[#0F172A]/70 px-3.5 py-2.5 text-xs"
                  >
                    <div className="flex min-w-0 items-center gap-2.5">
                      {dev.connectionType === "wireless" ? (
                        <Wifi className="h-4 w-4 shrink-0 text-[#14B8A6]" />
                      ) : (
                        <Usb className="h-4 w-4 shrink-0 text-[#14B8A6]" />
                      )}
                      <div className="min-w-0">
                        <div className="truncate font-semibold text-[#F8FAFC]">
                          {name}
                        </div>
                        <div className="truncate font-mono text-[11px] text-[#94A3B8]">
                          {dev.serial} • {isReady ? "Authorized" : String(dev.state)}
                        </div>
                      </div>
                    </div>
                    <div className="flex shrink-0 items-center gap-1.5">
                      <button
                        type="button"
                        disabled={!isReady}
                        onClick={() => onBrowseFiles(dev.serial)}
                        className="inline-flex items-center gap-1 rounded-md border border-slate-700 bg-[#1E293B] px-2.5 py-1.5 text-[11px] text-[#F8FAFC] hover:border-[#0D9488] disabled:cursor-not-allowed disabled:opacity-40"
                      >
                        <FolderKanban className="h-3 w-3" />
                        <span>Files</span>
                      </button>
                      <button
                        type="button"
                        disabled={!isReady}
                        onClick={() => onMirrorDevice(dev.serial)}
                        className="inline-flex items-center gap-1 rounded-md bg-[#0D9488] px-2.5 py-1.5 text-[11px] font-semibold text-white hover:bg-[#14B8A6] disabled:cursor-not-allowed disabled:opacity-40"
                      >
                        <MonitorPlay className="h-3 w-3" />
                        <span>Mirror</span>
                      </button>
                    </div>
                  </div>
                );
              })}
            </div>
          ) : (
            <div className="mt-4 rounded-lg border border-dashed border-slate-700 bg-[#0F172A]/40 p-6 text-center text-xs">
              <p className="font-medium text-[#F8FAFC]">No Devices Connected</p>
              <p className="mt-1 text-[#94A3B8]">
                Connect an Android device via USB Debugging or pair via Wireless ADB in My Devices.
              </p>
              <button
                type="button"
                onClick={() => onNavigate("devices")}
                className="mt-3 inline-flex items-center gap-1.5 rounded-lg bg-[#0D9488] px-3 py-1.5 text-xs font-semibold text-white hover:bg-[#14B8A6]"
              >
                <Smartphone className="h-3.5 w-3.5" />
                <span>Open My Devices</span>
              </button>
            </div>
          )}
        </section>

        <section className="flex flex-col justify-between gap-4 rounded-xl border border-slate-800 bg-[#1E293B] p-5">
          <div>
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2.5">
                <Video className="h-5 w-5 text-[#14B8A6]" />
                <h3 className="text-sm font-semibold text-[#F8FAFC]">
                  Recent Captures
                </h3>
              </div>
              <button
                type="button"
                onClick={() => onNavigate("recordings")}
                className="rounded-lg bg-[#0D9488]/15 px-2.5 py-1.5 text-xs font-medium text-[#14B8A6] hover:bg-[#0D9488]/25"
              >
                View All
              </button>
            </div>

            {recordings.length > 0 ? (
              <ul className="mt-4 space-y-2 text-xs">
                {recordings.map((rec) => (
                  <li
                    key={rec.id}
                    className="flex items-center justify-between gap-3 rounded-lg bg-[#0F172A]/70 px-3 py-2"
                  >
                    <div className="flex min-w-0 items-center gap-2">
                      {rec.mediaType === "screenshot" ? (
                        <Camera className="h-3.5 w-3.5 shrink-0 text-[#14B8A6]" />
                      ) : (
                        <Video className="h-3.5 w-3.5 shrink-0 text-[#14B8A6]" />
                      )}
                      <span className="truncate font-mono text-[#F8FAFC]" title={rec.filePath}>
                        {rec.filePath.split(/[/\\]/).pop()}
                      </span>
                    </div>
                    <span className="shrink-0 font-mono text-[#94A3B8]">
                      {(rec.fileSizeBytes / 1024).toFixed(1)} KB
                    </span>
                  </li>
                ))}
              </ul>
            ) : (
              <p className="mt-4 text-xs text-[#94A3B8]">
                No screenshots or recordings captured yet.
              </p>
            )}
          </div>

          <div className="border-t border-slate-700/60 pt-3 text-[11px] text-[#94A3B8]">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span>
                ADB: <strong className="text-[#F8FAFC]">{env?.adb.source ?? "unknown"}</strong>
              </span>
              <span>
                Stream: <strong className="font-mono text-[#14B8A6]">127.0.0.1 + Token</strong>
              </span>
              <span>
                DB: <strong className="text-[#F8FAFC]">SQLite WAL</strong>
              </span>
            </div>
          </div>
        </section>
      </div>
    </div>
  );
}

function SummaryCard({
  icon,
  label,
  value,
  detail,
}: {
  icon: React.ReactNode;
  label: string;
  value: string;
  detail: string;
}) {
  return (
    <div className="rounded-xl border border-slate-800 bg-[#1E293B] p-4">
      <div className="flex items-center justify-between">
        <span className="text-xs font-medium text-[#94A3B8]">{label}</span>
        {icon}
      </div>
      <div className="mt-2 truncate text-base font-semibold text-[#F8FAFC]">
        {value}
      </div>
      <div className="mt-1 truncate text-xs text-[#94A3B8]" title={detail}>
        {detail}
      </div>
    </div>
  );
}
