import { useCallback, useEffect, useState } from "react";
import { Clock, Download, RefreshCw, Save, Terminal, Trash2, Usb, Wifi } from "lucide-react";
import type {
  AppLogEntry,
  SessionHistoryRecord,
  SettingEntry,
  UpdateCheckResult,
} from "../types/ipc";
import {
  checkForUpdates,
  clearSessionHistory,
  downloadAndInstallUpdate,
  extractErrorMessage,
  fetchRecentLogs,
  fetchSettings,
  listSessionHistory,
  saveSetting,
  setAdbPath,
} from "../services/tauriClient";

function formatLocalTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString(undefined, {
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
}

function formatDuration(startedAt: string, endedAt: string | null): string {
  if (!endedAt) return "Ongoing";
  const start = new Date(startedAt).getTime();
  const end = new Date(endedAt).getTime();
  if (Number.isNaN(start) || Number.isNaN(end) || end < start) return "—";
  const totalSec = Math.floor((end - start) / 1000);
  if (totalSec < 60) return `${totalSec}s`;
  const mins = Math.floor(totalSec / 60);
  const secs = totalSec % 60;
  if (mins < 60) return `${mins}m ${secs}s`;
  const hrs = Math.floor(mins / 60);
  return `${hrs}h ${mins % 60}m`;
}

export function HistoryPage() {
  const [tab, setTab] = useState<"sessions" | "logs">("sessions");
  const [logs, setLogs] = useState<AppLogEntry[]>([]);
  const [sessions, setSessions] = useState<SessionHistoryRecord[]>([]);
  const [loading, setLoading] = useState(true);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const [logRows, sessionRows] = await Promise.all([
        fetchRecentLogs(50),
        listSessionHistory(50),
      ]);
      setLogs(logRows);
      setSessions(sessionRows);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function handleClearHistory() {
    await clearSessionHistory();
    await load();
  }

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-800 bg-[#1E293B] p-3">
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => setTab("sessions")}
            className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-semibold transition-colors ${
              tab === "sessions"
                ? "bg-[#0D9488] text-white"
                : "bg-[#0F172A] text-[#94A3B8] hover:text-[#F8FAFC]"
            }`}
          >
            <Clock className="h-3.5 w-3.5" />
            <span>Mirroring History</span>
          </button>
          <button
            type="button"
            onClick={() => setTab("logs")}
            className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-semibold transition-colors ${
              tab === "logs"
                ? "bg-[#0D9488] text-white"
                : "bg-[#0F172A] text-[#94A3B8] hover:text-[#F8FAFC]"
            }`}
          >
            <Terminal className="h-3.5 w-3.5" />
            <span>Diagnostic Logs</span>
          </button>
        </div>

        <div className="flex items-center gap-2">
          {tab === "sessions" && sessions.some((s) => s.status !== "active") && (
            <button
              type="button"
              onClick={() => void handleClearHistory()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-1.5 text-xs text-[#94A3B8] hover:border-rose-500/50 hover:text-rose-300"
            >
              <Trash2 className="h-3.5 w-3.5" />
              <span>Clear History</span>
            </button>
          )}
          <button
            type="button"
            onClick={() => void load()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-1.5 text-xs text-[#F8FAFC] hover:border-[#0D9488]"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            <span>Refresh</span>
          </button>
        </div>
      </div>

      {tab === "sessions" ? (
        <div className="rounded-xl border border-slate-800 bg-[#1E293B] p-5">
          {loading ? (
            <p className="text-xs text-[#94A3B8]">Loading mirroring history...</p>
          ) : sessions.length === 0 ? (
            <div className="py-10 text-center text-xs text-[#94A3B8]">
              No mirroring sessions recorded yet.
            </div>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead className="border-b border-slate-700 text-[#94A3B8]">
                  <tr>
                    <th className="py-2.5 pr-4">Device</th>
                    <th className="py-2.5 pr-4">Connection</th>
                    <th className="py-2.5 pr-4">Started</th>
                    <th className="py-2.5 pr-4">Duration</th>
                    <th className="py-2.5">Status</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800">
                  {sessions.map((s) => (
                    <tr key={s.id}>
                      <td className="py-2.5 pr-4">
                        <div className="font-semibold text-[#F8FAFC]">
                          {s.deviceName ?? s.serial ?? "Unknown Device"}
                        </div>
                        {s.serial && s.deviceName !== s.serial && (
                          <div className="font-mono text-[11px] text-[#94A3B8]">
                            {s.serial}
                          </div>
                        )}
                      </td>
                      <td className="py-2.5 pr-4">
                        <span className="inline-flex items-center gap-1.5 rounded-full bg-[#0F172A] px-2.5 py-0.5 text-[11px] font-medium text-[#F8FAFC]">
                          {s.connectionType === "wireless" ? (
                            <Wifi className="h-3 w-3 text-[#14B8A6]" />
                          ) : (
                            <Usb className="h-3 w-3 text-[#14B8A6]" />
                          )}
                          {s.connectionType === "wireless" ? "Wi-Fi" : "USB"}
                        </span>
                      </td>
                      <td className="py-2.5 pr-4 text-[#94A3B8]">
                        {formatLocalTime(s.startedAt)}
                      </td>
                      <td className="py-2.5 pr-4 font-mono text-[#F8FAFC]">
                        {formatDuration(s.startedAt, s.endedAt)}
                      </td>
                      <td className="py-2.5">
                        <span
                          className={`rounded-full px-2.5 py-0.5 text-[11px] font-medium capitalize ${
                            s.status === "active"
                              ? "bg-[#0D9488]/20 text-[#14B8A6]"
                              : s.status === "failed"
                                ? "bg-rose-500/20 text-rose-300"
                                : "bg-slate-800 text-[#94A3B8]"
                          }`}
                        >
                          {s.status}
                        </span>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      ) : (
        <div className="rounded-xl border border-slate-800 bg-[#1E293B] p-5">
          {loading ? (
            <p className="text-xs text-[#94A3B8]">Loading diagnostic logs...</p>
          ) : logs.length === 0 ? (
            <p className="text-xs text-[#94A3B8]">No diagnostic logs recorded yet.</p>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead className="border-b border-slate-700 text-[#94A3B8]">
                  <tr>
                    <th className="py-2 pr-4">Time</th>
                    <th className="py-2 pr-4">Level</th>
                    <th className="py-2 pr-4">Module</th>
                    <th className="py-2">Message</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800">
                  {logs.map((log) => (
                    <tr key={log.id}>
                      <td className="py-2 pr-4 text-[#94A3B8]">
                        {formatLocalTime(log.createdAt)}
                      </td>
                      <td className="py-2 pr-4 font-mono uppercase text-[#14B8A6]">
                        {log.level}
                      </td>
                      <td className="py-2 pr-4 font-mono text-[#94A3B8]">{log.module}</td>
                      <td className="py-2 text-[#F8FAFC]">{log.message}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

const DEFAULT_PREFERENCES = [
  { key: "default_max_size", label: "Default Max Resolution", fallback: "1280" },
  { key: "default_bit_rate", label: "Default Video Bitrate (bps)", fallback: "4000000" },
  { key: "default_max_fps", label: "Default Max FPS", fallback: "60" },
];

export function SettingsPage({
  appVersion = "0.2.0",
  onAdbUpdated,
}: {
  appVersion?: string;
  onAdbUpdated?: () => void;
}) {
  const [values, setValues] = useState<Record<string, string>>({});
  const [statusMsg, setStatusMsg] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const [updateResult, setUpdateResult] = useState<UpdateCheckResult | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const [updateNotice, setUpdateNotice] = useState<string | null>(null);

  useEffect(() => {
    fetchSettings().then((entries: SettingEntry[]) => {
      const map: Record<string, string> = {};
      for (const item of entries) {
        map[item.key] = item.value;
      }
      setValues(map);
    });
  }, []);

  async function handleSave(e: React.FormEvent) {
    e.preventDefault();
    setSaving(true);
    setStatusMsg(null);
    setErrorMsg(null);
    try {
      for (const pref of DEFAULT_PREFERENCES) {
        const val = values[pref.key] ?? pref.fallback;
        await saveSetting(pref.key, val);
      }
      await saveSetting("github_repo", (values["github_repo"] ?? "aryoblack/aryomirror").trim());
      await saveSetting(
        "auto_check_updates",
        values["auto_check_updates"] ?? "true"
      );
      const adbInput = (values["adb_path"] ?? "").trim();
      const probe = await setAdbPath(adbInput.length > 0 ? adbInput : null);
      onAdbUpdated?.();
      setStatusMsg(
        probe.available
          ? `Settings saved. ADB verified (${probe.source}: ${probe.resolvedPath ?? "PATH"}).`
          : "Settings saved. ADB not detected on host."
      );
    } catch (err) {
      setErrorMsg(extractErrorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  async function handleCheckUpdates() {
    const repo = (values["github_repo"] ?? "aryoblack/aryomirror").trim();
    if (!repo) {
      setUpdateError("Enter your GitHub repository in 'owner/repo' format first.");
      return;
    }
    setCheckingUpdate(true);
    setUpdateError(null);
    setUpdateNotice(null);
    try {
      await saveSetting("github_repo", repo);
      const res = await checkForUpdates(repo);
      setUpdateResult(res);
    } catch (err) {
      setUpdateError(extractErrorMessage(err));
    } finally {
      setCheckingUpdate(false);
    }
  }

  async function handleInstallUpdate() {
    if (!updateResult?.installerUrl || !updateResult.installerName) {
      setUpdateError("This GitHub release does not contain a Windows .exe installer asset.");
      return;
    }
    setInstallingUpdate(true);
    setUpdateError(null);
    setUpdateNotice("Downloading update installer from GitHub...");
    try {
      const path = await downloadAndInstallUpdate(
        updateResult.installerUrl,
        updateResult.installerName
      );
      setUpdateNotice(`Installer launched from ${path}. Follow the setup wizard to finish updating.`);
    } catch (err) {
      setUpdateNotice(null);
      setUpdateError(extractErrorMessage(err));
    } finally {
      setInstallingUpdate(false);
    }
  }

  return (
    <div className="max-w-2xl space-y-6">
      <section className="space-y-4 rounded-xl border border-slate-800 bg-[#1E293B] p-6">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-semibold text-[#F8FAFC]">
              Version & GitHub Auto-Update
            </h3>
            <p className="mt-1 text-xs text-[#94A3B8]">
              Current version: <span className="font-mono text-[#14B8A6]">v{appVersion}</span>
            </p>
          </div>
          <button
            type="button"
            onClick={() => void handleCheckUpdates()}
            disabled={checkingUpdate}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[#0D9488]/50 bg-[#0D9488]/15 px-3 py-2 text-xs font-semibold text-[#14B8A6] hover:bg-[#0D9488]/25 disabled:opacity-50"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${checkingUpdate ? "animate-spin" : ""}`} />
            <span>{checkingUpdate ? "Checking..." : "Check for Updates"}</span>
          </button>
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div>
            <label className="block text-xs font-medium text-[#94A3B8]">
              GitHub Repository (owner/repo)
            </label>
            <input
              type="text"
              placeholder="aryoblack/aryomirror"
              value={values["github_repo"] ?? "aryoblack/aryomirror"}
              onChange={(e) =>
                setValues((prev) => ({ ...prev, github_repo: e.target.value }))
              }
              className="mt-1.5 w-full rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-2 font-mono text-xs text-[#F8FAFC] outline-none focus:border-[#0D9488]"
            />
          </div>
          <div className="flex items-end pb-2">
            <label className="inline-flex cursor-pointer items-center gap-2 text-xs text-[#CBD5E1]">
              <input
                type="checkbox"
                checked={(values["auto_check_updates"] ?? "true") !== "false"}
                onChange={(e) =>
                  setValues((prev) => ({
                    ...prev,
                    auto_check_updates: e.target.checked ? "true" : "false",
                  }))
                }
                className="rounded border-slate-600 bg-[#0F172A] accent-[#0D9488]"
              />
              <span>Automatically check for updates on startup</span>
            </label>
          </div>
        </div>

        {updateResult && (
          <div className="rounded-lg border border-slate-700 bg-[#0F172A]/80 p-4 text-xs">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                {updateResult.updateAvailable ? (
                  <span className="font-semibold text-[#14B8A6]">
                    Update available: v{updateResult.latestVersion}
                  </span>
                ) : (
                  <span className="font-semibold text-[#F8FAFC]">
                    You are on the latest version (v{updateResult.currentVersion}).
                  </span>
                )}
              </div>
              {updateResult.updateAvailable && updateResult.installerUrl && (
                <button
                  type="button"
                  onClick={() => void handleInstallUpdate()}
                  disabled={installingUpdate}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-[#0D9488] px-3 py-1.5 text-xs font-semibold text-white hover:bg-[#14B8A6] disabled:opacity-50"
                >
                  <Download className="h-3.5 w-3.5" />
                  <span>
                    {installingUpdate ? "Downloading..." : "Download & Install Update"}
                  </span>
                </button>
              )}
            </div>
            {updateResult.releaseNotes && (
              <p className="mt-2 whitespace-pre-wrap text-[11px] text-[#94A3B8]">
                {updateResult.releaseNotes}
              </p>
            )}
          </div>
        )}

        {updateNotice && <p className="text-xs text-[#14B8A6]">{updateNotice}</p>}
        {updateError && <p className="text-xs text-rose-400">{updateError}</p>}
      </section>

      <form
        onSubmit={handleSave}
        className="space-y-5 rounded-xl border border-slate-800 bg-[#1E293B] p-6"
      >
        <div>
          <h3 className="text-sm font-semibold text-[#F8FAFC]">
            Mirroring & ADB Settings
          </h3>
          <p className="mt-1 text-xs text-[#94A3B8]">
            Preferences and ADB binary path are validated in Rust and persisted in SQLite.
          </p>
        </div>

        <div className="space-y-4">
          <div>
            <label className="block text-xs font-medium text-[#94A3B8]">
              Custom ADB Executable Path (leave blank for auto-detection)
            </label>
            <input
              type="text"
              placeholder="e.g. C:\Android\platform-tools\adb.exe"
              value={values["adb_path"] ?? ""}
              onChange={(e) =>
                setValues((prev) => ({ ...prev, adb_path: e.target.value }))
              }
              className="mt-1.5 w-full rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-2 font-mono text-xs text-[#F8FAFC] outline-none focus:border-[#0D9488]"
            />
          </div>

          {DEFAULT_PREFERENCES.map((pref) => (
            <div key={pref.key}>
              <label className="block text-xs font-medium text-[#94A3B8]">
                {pref.label}
              </label>
              <input
                type="text"
                value={values[pref.key] ?? pref.fallback}
                onChange={(e) =>
                  setValues((prev) => ({ ...prev, [pref.key]: e.target.value }))
                }
                className="mt-1.5 w-full rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-2 text-sm text-[#F8FAFC] outline-none focus:border-[#0D9488]"
              />
            </div>
          ))}
        </div>

        {statusMsg && <p className="text-xs text-[#14B8A6]">{statusMsg}</p>}
        {errorMsg && <p className="text-xs text-rose-400">{errorMsg}</p>}

        <button
          type="submit"
          disabled={saving}
          className="inline-flex items-center gap-2 rounded-lg bg-[#0D9488] px-4 py-2 text-xs font-semibold text-white transition-colors hover:bg-[#14B8A6] disabled:opacity-50"
        >
          <Save className="h-4 w-4" />
          <span>{saving ? "Saving..." : "Save Preferences"}</span>
        </button>
      </form>
    </div>
  );
}
