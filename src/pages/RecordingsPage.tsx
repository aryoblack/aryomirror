import { useCallback, useEffect, useState } from "react";
import { Camera, FolderOpen, RefreshCw, Trash2, Video } from "lucide-react";
import type { MediaRecord } from "../types/ipc";
import {
  deleteRecording,
  extractErrorMessage,
  listRecordings,
  revealInExplorer,
} from "../services/tauriClient";

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

function formatLocalTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString(undefined, {
    day: "2-digit",
    month: "short",
    year: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function RecordingsPage() {
  const [items, setItems] = useState<MediaRecord[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoading(true);
    try {
      const list = await listRecordings(50);
      setItems(list);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  async function handleDelete(id: string) {
    setError(null);
    await deleteRecording(id);
    await load();
  }

  async function handleOpenFolder(filePath: string) {
    setError(null);
    try {
      await revealInExplorer(filePath);
    } catch (err) {
      setError(extractErrorMessage(err));
    }
  }

  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between rounded-xl border border-slate-800 bg-[#1E293B] p-4">
        <div>
          <h3 className="text-sm font-semibold text-[#F8FAFC]">
            Captured Recordings & Screenshots
          </h3>
          <p className="text-xs text-[#94A3B8]">
            Saved screen recordings and screenshots
          </p>
        </div>
        <button
          type="button"
          onClick={() => void load()}
          className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-1.5 text-xs text-[#F8FAFC] hover:border-[#0D9488]"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          <span>Refresh</span>
        </button>
      </div>

      {error && (
        <div className="rounded-xl border border-rose-500/40 bg-rose-950/30 p-3 text-xs text-rose-200">
          {error}
        </div>
      )}

      {items.length === 0 ? (
        <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-slate-700 bg-[#1E293B]/40 px-6 py-16 text-center">
          <Video className="h-10 w-10 text-[#94A3B8]" />
          <h4 className="mt-3 text-sm font-semibold text-[#F8FAFC]">
            No Recordings or Screenshots Yet
          </h4>
          <p className="mt-1 max-w-md text-xs text-[#94A3B8]">
            Use Screenshot or Record in the Screen Mirroring toolbar to capture media from a connected device.
          </p>
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {items.map((item) => (
            <div
              key={item.id}
              className="flex items-start justify-between gap-3 rounded-xl border border-slate-800 bg-[#1E293B] p-4 text-xs"
            >
              <div className="flex min-w-0 items-start gap-3">
                <div className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-[#0F172A] text-[#14B8A6]">
                  {item.mediaType === "screenshot" ? (
                    <Camera className="h-4 w-4" />
                  ) : (
                    <Video className="h-4 w-4" />
                  )}
                </div>
                <div className="min-w-0">
                  <div className="font-semibold uppercase text-[#14B8A6]">
                    {item.mediaType}
                  </div>
                  <div className="mt-0.5 truncate font-mono text-[#F8FAFC]" title={item.filePath}>
                    {item.filePath}
                  </div>
                  <div className="mt-1 text-[#94A3B8]">
                    {formatSize(item.fileSizeBytes)}
                    {item.durationMs ? ` • ${(item.durationMs / 1000).toFixed(1)}s` : ""}
                    {` • ${formatLocalTime(item.createdAt)}`}
                  </div>
                </div>
              </div>
              <div className="flex shrink-0 items-center gap-1">
                <button
                  type="button"
                  onClick={() => void handleOpenFolder(item.filePath)}
                  title="Open folder in Windows Explorer"
                  className="inline-flex items-center gap-1 rounded-md border border-slate-700 bg-[#0F172A] px-2 py-1.5 text-[11px] text-[#F8FAFC] hover:border-[#0D9488] hover:text-[#14B8A6]"
                >
                  <FolderOpen className="h-3.5 w-3.5" />
                  <span>Open Folder</span>
                </button>
                <button
                  type="button"
                  onClick={() => void handleDelete(item.id)}
                  title="Delete record and file"
                  className="rounded p-1.5 text-[#94A3B8] hover:bg-[#0F172A] hover:text-rose-400"
                >
                  <Trash2 className="h-4 w-4" />
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
