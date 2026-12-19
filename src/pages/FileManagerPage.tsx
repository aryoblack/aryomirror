import { useCallback, useEffect, useMemo, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import {
  ArrowUp,
  ChevronRight,
  Download,
  File,
  Folder,
  FolderOpen,
  FolderSearch,
  Home,
  RefreshCw,
  Smartphone,
  Upload,
} from "lucide-react";
import type { DiscoveredDevice, RemoteFileEntry, TransferRecord } from "../types/ipc";
import {
  extractErrorMessage,
  installApkOnDevice,
  listRemoteFiles,
  listTransfers,
  pullFileFromDevice,
  pushFileToDevice,
  revealInExplorer,
  scanDevices,
} from "../services/tauriClient";

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

const QUICK_FOLDERS = [
  { label: "Internal (/sdcard)", path: "/sdcard" },
  { label: "Downloads", path: "/sdcard/Download" },
  { label: "Camera (DCIM)", path: "/sdcard/DCIM" },
  { label: "Documents", path: "/sdcard/Documents" },
];

export function FileManagerPage({ selectedSerial }: { selectedSerial: string | null }) {
  const [devices, setDevices] = useState<DiscoveredDevice[]>([]);
  const [serial, setSerial] = useState(selectedSerial ?? "");
  const [remotePath, setRemotePath] = useState("/sdcard");
  const [entries, setEntries] = useState<RemoteFileEntry[]>([]);
  const [selectedPaths, setSelectedPaths] = useState<string[]>([]);
  const [transfers, setTransfers] = useState<TransferRecord[]>([]);
  const [localPushPath, setLocalPushPath] = useState("");
  const [isDragOver, setIsDragOver] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  useEffect(() => {
    if (selectedSerial) {
      setSerial(selectedSerial);
    }
  }, [selectedSerial]);

  const loadTransfers = useCallback(async () => {
    try {
      const list = await listTransfers(30);
      setTransfers(list);
    } catch {
      // Ignore in web preview
    }
  }, []);

  const handleBrowse = useCallback(
    async (targetPath = remotePath, targetSerial = serial) => {
      const s = targetSerial.trim();
      if (!s) {
        setError("Select or connect an authorized Android device first.");
        return;
      }
      setLoading(true);
      setError(null);
      try {
        const list = await listRemoteFiles(s, targetPath);
        setRemotePath(targetPath);
        setEntries(list);
        setSelectedPaths([]);
      } catch (err) {
        setError(extractErrorMessage(err));
      } finally {
        setLoading(false);
      }
    },
    [serial, remotePath]
  );

  // Auto-detect connected devices and browse /sdcard on open
  useEffect(() => {
    void loadTransfers();
    void scanDevices()
      .then((inv) => {
        const authorized = inv.liveDevices.filter((d) => d.state === "device");
        setDevices(authorized);
        const initialSerial =
          selectedSerial && authorized.some((d) => d.serial === selectedSerial)
            ? selectedSerial
            : authorized[0]?.serial ?? "";
        if (initialSerial) {
          setSerial(initialSerial);
          void handleBrowse("/sdcard", initialSerial);
        }
      })
      .catch(() => {
        // Ignore if ADB unavailable
      });
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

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
          const s = serial.trim();
          if (!s) {
            setError("Select a connected device before dropping files.");
            return;
          }
          setLoading(true);
          setError(null);
          setNotice(null);
          try {
            for (const filePath of event.payload.paths) {
              if (filePath.toLowerCase().endsWith(".apk")) {
                await installApkOnDevice(s, filePath);
                setNotice(`Installed APK: ${filePath.split(/[/\\]/).pop()}`);
              } else {
                const rec = await pushFileToDevice(s, filePath, remotePath);
                setNotice(`Pushed to ${rec.remotePath} (${formatBytes(rec.fileSizeBytes)}).`);
              }
            }
            await loadTransfers();
            await listRemoteFiles(s, remotePath).then(setEntries);
          } catch (err) {
            setError(extractErrorMessage(err));
          } finally {
            setLoading(false);
          }
        }
      })
      .then((fn) => {
        unlisten = fn;
      });

    return () => {
      unlisten?.();
    };
  }, [serial, remotePath, loadTransfers]);

  async function handlePickLocalFile() {
    try {
      const selected = await open({
        multiple: false,
        title: "Select file to send or APK to install",
      });
      if (typeof selected === "string") {
        setLocalPushPath(selected);
      }
    } catch (err) {
      setError(extractErrorMessage(err));
    }
  }

  async function handlePush(e: React.FormEvent) {
    e.preventDefault();
    const s = serial.trim();
    const local = localPushPath.trim();
    if (!s || !local) return;

    setLoading(true);
    setError(null);
    setNotice(null);
    try {
      if (local.toLowerCase().endsWith(".apk")) {
        await installApkOnDevice(s, local);
        setNotice(`Installed APK: ${local.split(/[/\\]/).pop()}`);
      } else {
        const rec = await pushFileToDevice(s, local, remotePath);
        setNotice(`Sent to ${rec.remotePath} (${formatBytes(rec.fileSizeBytes)}).`);
      }
      setLocalPushPath("");
      await handleBrowse(remotePath, s);
      await loadTransfers();
    } catch (err) {
      setError(extractErrorMessage(err));
    } finally {
      setLoading(false);
    }
  }

  async function handlePull(filePath: string, fileName: string) {
    const s = serial.trim();
    if (!s) return;

    setError(null);
    setNotice(null);
    try {
      const chosenDest = await save({
        defaultPath: fileName,
        title: "Save file from Android device",
      });
      if (!chosenDest) {
        return; // User cancelled Save As dialog
      }

      setLoading(true);
      const rec = await pullFileFromDevice(s, filePath, chosenDest);
      setNotice(`Saved to ${rec.localPath} (${formatBytes(rec.fileSizeBytes)}).`);
      await loadTransfers();
    } catch (err) {
      setError(extractErrorMessage(err));
    } finally {
      setLoading(false);
    }
  }

  const selectableFiles = useMemo(
    () => entries.filter((e) => !e.isDir),
    [entries]
  );

  const selectedSet = useMemo(() => new Set(selectedPaths), [selectedPaths]);

  const allFilesSelected =
    selectableFiles.length > 0 &&
    selectableFiles.every((f) => selectedSet.has(f.path));

  function toggleFileSelection(path: string) {
    setSelectedPaths((prev) =>
      prev.includes(path) ? prev.filter((p) => p !== path) : [...prev, path]
    );
  }

  function toggleSelectAllFiles() {
    if (allFilesSelected) {
      setSelectedPaths([]);
    } else {
      setSelectedPaths(selectableFiles.map((f) => f.path));
    }
  }

  async function handlePullSelected() {
    const s = serial.trim();
    if (!s || selectedPaths.length === 0) return;

    setError(null);
    setNotice(null);
    try {
      const destFolder = await open({
        directory: true,
        multiple: false,
        title: `Select destination folder for ${selectedPaths.length} file(s)`,
      });
      if (typeof destFolder !== "string" || !destFolder) {
        return;
      }

      setLoading(true);
      let totalBytes = 0;
      let count = 0;
      const sep = destFolder.includes("\\") ? "\\" : "/";
      const cleanFolder = destFolder.replace(/[/\\]+$/, "");

      for (const entry of selectableFiles) {
        if (!selectedSet.has(entry.path)) continue;
        const targetLocal = `${cleanFolder}${sep}${entry.name}`;
        const rec = await pullFileFromDevice(s, entry.path, targetLocal);
        totalBytes += rec.fileSizeBytes;
        count += 1;
      }

      setNotice(
        `Saved ${count} file(s) (${formatBytes(totalBytes)}) to ${destFolder}.`
      );
      setSelectedPaths([]);
      await loadTransfers();
    } catch (err) {
      setError(extractErrorMessage(err));
    } finally {
      setLoading(false);
    }
  }

  function handleNavigateUp() {
    if (remotePath === "/" || remotePath === "") return;
    const parts = remotePath.split("/").filter(Boolean);
    parts.pop();
    const parent = parts.length === 0 ? "/" : `/${parts.join("/")}`;
    void handleBrowse(parent);
  }

  const breadcrumbs = useMemo(() => {
    const parts = remotePath.split("/").filter(Boolean);
    return parts.map((part, idx) => ({
      label: part,
      path: `/${parts.slice(0, idx + 1).join("/")}`,
    }));
  }, [remotePath]);

  return (
    <div className="space-y-4">
      <div className="space-y-3 rounded-xl border border-slate-800 bg-[#1E293B] p-4">
        <div className="flex flex-wrap items-center gap-2.5">
          <div className="flex items-center gap-2">
            <Smartphone className="h-4 w-4 text-[#14B8A6]" />
            {devices.length > 0 ? (
              <select
                value={serial}
                onChange={(e) => {
                  const next = e.target.value;
                  setSerial(next);
                  void handleBrowse("/sdcard", next);
                }}
                className="w-56 rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-2 text-xs text-[#F8FAFC] outline-none focus:border-[#0D9488]"
              >
                {devices.map((d) => (
                  <option key={d.serial} value={d.serial}>
                    {d.marketName ?? d.model ?? d.serial} ({d.serial})
                  </option>
                ))}
              </select>
            ) : (
              <input
                type="text"
                placeholder="Device serial"
                value={serial}
                onChange={(e) => setSerial(e.target.value)}
                className="w-52 rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-2 font-mono text-xs text-[#F8FAFC] outline-none focus:border-[#0D9488]"
              />
            )}
          </div>

          <input
            type="text"
            value={remotePath}
            onChange={(e) => setRemotePath(e.target.value)}
            className="min-w-[200px] flex-1 rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-2 font-mono text-xs text-[#F8FAFC] outline-none focus:border-[#0D9488]"
          />

          <button
            type="button"
            onClick={handleNavigateUp}
            className="inline-flex items-center gap-1 rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-2 text-xs text-[#F8FAFC] hover:border-[#0D9488]"
          >
            <ArrowUp className="h-3.5 w-3.5" />
            <span>Up</span>
          </button>
          <button
            type="button"
            onClick={() => void handleBrowse(remotePath)}
            disabled={loading}
            className="inline-flex items-center gap-1.5 rounded-lg bg-[#0D9488] px-3.5 py-2 text-xs font-semibold text-white hover:bg-[#14B8A6] disabled:opacity-50"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            <span>Browse</span>
          </button>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-slate-700/60 pt-2.5 text-xs">
          <div className="flex flex-wrap items-center gap-1.5">
            {QUICK_FOLDERS.map((qf) => (
              <button
                key={qf.path}
                type="button"
                onClick={() => void handleBrowse(qf.path)}
                className={`rounded-md px-2.5 py-1 text-[11px] font-medium transition-colors ${
                  remotePath === qf.path
                    ? "bg-[#0D9488]/20 text-[#14B8A6] ring-1 ring-[#0D9488]/40"
                    : "bg-[#0F172A] text-[#94A3B8] hover:text-[#F8FAFC]"
                }`}
              >
                {qf.label}
              </button>
            ))}
          </div>

          <div className="flex flex-wrap items-center gap-1 text-[11px] text-[#94A3B8]">
            <button
              type="button"
              onClick={() => void handleBrowse("/")}
              className="rounded p-1 hover:bg-[#0F172A] hover:text-[#14B8A6]"
              title="Root (/)"
            >
              <Home className="h-3.5 w-3.5" />
            </button>
            {breadcrumbs.map((bc) => (
              <span key={bc.path} className="inline-flex items-center gap-1">
                <ChevronRight className="h-3 w-3 text-slate-600" />
                <button
                  type="button"
                  onClick={() => void handleBrowse(bc.path)}
                  className="rounded px-1.5 py-0.5 hover:bg-[#0F172A] hover:text-[#14B8A6]"
                >
                  {bc.label}
                </button>
              </span>
            ))}
          </div>
        </div>
      </div>

      <form
        onSubmit={handlePush}
        className={`flex flex-wrap items-center gap-3 rounded-xl border p-4 transition-colors ${
          isDragOver
            ? "border-[#14B8A6] bg-[#0D9488]/15"
            : "border-slate-800 bg-[#1E293B]"
        }`}
      >
        <input
          type="text"
          placeholder="Choose a file, drop a file/APK here, or paste path..."
          value={localPushPath}
          onChange={(e) => setLocalPushPath(e.target.value)}
          className="min-w-[260px] flex-1 rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-2 font-mono text-xs text-[#F8FAFC] outline-none focus:border-[#0D9488]"
        />
        <button
          type="button"
          onClick={() => void handlePickLocalFile()}
          disabled={loading}
          className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-2 text-xs text-[#F8FAFC] hover:border-[#0D9488] hover:text-[#14B8A6] disabled:opacity-50"
        >
          <FolderSearch className="h-3.5 w-3.5" />
          <span>Choose File</span>
        </button>
        <button
          type="submit"
          disabled={loading || !localPushPath.trim()}
          className="inline-flex items-center gap-1.5 rounded-lg bg-[#0D9488] px-3.5 py-2 text-xs font-semibold text-white hover:bg-[#14B8A6] disabled:opacity-50"
        >
          <Upload className="h-3.5 w-3.5" />
          <span>Send to Device</span>
        </button>
      </form>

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

      <div className="rounded-xl border border-slate-800 bg-[#1E293B] p-4">
        <div className="flex flex-wrap items-center justify-between gap-2 text-xs font-semibold text-[#F8FAFC]">
          <div className="flex items-center gap-3">
            {selectableFiles.length > 0 && (
              <label className="inline-flex cursor-pointer items-center gap-1.5 text-[11px] font-medium text-[#94A3B8] hover:text-[#F8FAFC]">
                <input
                  type="checkbox"
                  checked={allFilesSelected}
                  onChange={toggleSelectAllFiles}
                  className="rounded border-slate-600 bg-[#0F172A] accent-[#0D9488]"
                />
                <span>Select All</span>
              </label>
            )}
            <div className="flex items-center gap-2">
              <FolderOpen className="h-4 w-4 text-[#14B8A6]" />
              <span>Device Folder: {remotePath}</span>
            </div>
          </div>
          <div className="flex items-center gap-3">
            {selectedPaths.length > 0 && (
              <button
                type="button"
                disabled={loading}
                onClick={() => void handlePullSelected()}
                className="inline-flex items-center gap-1.5 rounded-lg bg-[#0D9488] px-3 py-1.5 text-[11px] font-semibold text-white hover:bg-[#14B8A6] disabled:opacity-50"
              >
                <Download className="h-3.5 w-3.5" />
                <span>Save Selected ({selectedPaths.length})</span>
              </button>
            )}
            <span className="font-normal text-[#94A3B8]">{entries.length} item(s)</span>
          </div>
        </div>

        {entries.length === 0 ? (
          <p className="mt-4 text-xs text-[#94A3B8]">
            Folder is empty or no connected device selected.
          </p>
        ) : (
          <div className="mt-3 divide-y divide-slate-800 text-xs">
            {entries.map((entry) => {
              const isChecked = selectedSet.has(entry.path);
              return (
                <div
                  key={entry.path}
                  className={`flex items-center justify-between py-2 ${
                    isChecked ? "bg-[#0D9488]/5" : ""
                  }`}
                >
                  <div className="flex min-w-0 items-center gap-2.5">
                    {!entry.isDir ? (
                      <input
                        type="checkbox"
                        checked={isChecked}
                        onChange={() => toggleFileSelection(entry.path)}
                        className="rounded border-slate-600 bg-[#0F172A] accent-[#0D9488]"
                      />
                    ) : (
                      <span className="w-3.5 shrink-0" />
                    )}
                    <button
                      type="button"
                      onClick={() => {
                        if (entry.isDir) {
                          void handleBrowse(entry.path);
                        } else {
                          toggleFileSelection(entry.path);
                        }
                      }}
                      className={`flex items-center gap-2.5 text-left ${
                        entry.isDir
                          ? "font-medium text-[#14B8A6] hover:underline"
                          : "text-[#F8FAFC]"
                      }`}
                    >
                      {entry.isDir ? (
                        <Folder className="h-4 w-4 shrink-0" />
                      ) : (
                        <File className="h-4 w-4 shrink-0 text-[#94A3B8]" />
                      )}
                      <span>{entry.name}</span>
                    </button>
                  </div>

                  <div className="flex items-center gap-4">
                    <span className="font-mono text-[#94A3B8]">
                      {entry.isDir ? "Folder" : formatBytes(entry.sizeBytes)}
                    </span>
                    {!entry.isDir && (
                      <button
                        type="button"
                        onClick={() => void handlePull(entry.path, entry.name)}
                        className="inline-flex items-center gap-1.5 rounded-md border border-slate-700 bg-[#0F172A] px-2.5 py-1 text-[11px] font-medium text-[#F8FAFC] hover:border-[#0D9488] hover:text-[#14B8A6]"
                      >
                        <Download className="h-3 w-3" />
                        <span>Save As...</span>
                      </button>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {transfers.length > 0 && (
        <div className="rounded-xl border border-slate-800 bg-[#1E293B] p-4">
          <h4 className="text-xs font-semibold text-[#F8FAFC]">
            Recent Transfers
          </h4>
          <div className="mt-3 overflow-x-auto">
            <table className="w-full text-left text-xs">
              <thead className="border-b border-slate-700 text-[#94A3B8]">
                <tr>
                  <th className="py-2 pr-3">Action</th>
                  <th className="py-2 pr-3">PC Path</th>
                  <th className="py-2 pr-3">Device Path</th>
                  <th className="py-2 pr-3">Size</th>
                  <th className="py-2">Status</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-slate-800">
                {transfers.map((t) => (
                  <tr key={t.id}>
                    <td className="py-2 pr-3 font-mono uppercase text-[#14B8A6]">
                      {t.direction === "pull" ? "Download" : "Send"}
                    </td>
                    <td className="py-2 pr-3 font-mono text-[#F8FAFC]">
                      <button
                        type="button"
                        onClick={() => void revealInExplorer(t.localPath).catch((e) => setError(extractErrorMessage(e)))}
                        title="Open folder in Windows Explorer"
                        className="text-left hover:text-[#14B8A6] hover:underline"
                      >
                        {t.localPath}
                      </button>
                    </td>
                    <td className="py-2 pr-3 font-mono text-[#94A3B8]">{t.remotePath}</td>
                    <td className="py-2 pr-3 font-mono text-[#94A3B8]">
                      {formatBytes(t.fileSizeBytes)}
                    </td>
                    <td className="py-2 capitalize text-[#14B8A6]">{t.status}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}
    </div>
  );
}
