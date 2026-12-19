import { RefreshCw, CheckCircle2, AlertTriangle } from "lucide-react";
import type { EnvironmentStatus, NavSection } from "../../types/ipc";

interface TopBarProps {
  activeSection: NavSection;
  env: EnvironmentStatus | null;
  loading: boolean;
  onRefresh: () => void;
}

const SECTION_TITLES: Record<NavSection, { title: string; subtitle: string }> = {
  dashboard: {
    title: "Dashboard",
    subtitle: "System readiness, environment diagnostics, and architecture status",
  },
  devices: {
    title: "My Devices",
    subtitle: "USB and Wireless ADB device management",
  },
  mirroring: {
    title: "Screen Mirroring",
    subtitle: "Low-latency WebCodecs viewport and remote input control",
  },
  files: {
    title: "File Manager",
    subtitle: "Bidirectional Android device file transfer",
  },
  recordings: {
    title: "Recordings",
    subtitle: "Captured screen recordings and PNG screenshots",
  },
  history: {
    title: "History",
    subtitle: "Recent mirroring sessions and optional diagnostic logs",
  },
  guide: {
    title: "Cara Penggunaan (User Guide)",
    subtitle: "Panduan lengkap menghubungkan HP Android, mirroring, dan transfer file",
  },
  settings: {
    title: "Settings",
    subtitle: "Application preferences persisted in SQLite",
  },
};

export function TopBar({ activeSection, env, loading, onRefresh }: TopBarProps) {
  const meta = SECTION_TITLES[activeSection];

  return (
    <header className="flex items-center justify-between border-b border-slate-800 bg-[#0F172A] px-6 py-4">
      <div>
        <h2 className="text-lg font-semibold text-[#F8FAFC]">{meta.title}</h2>
        <p className="text-xs text-[#94A3B8]">{meta.subtitle}</p>
      </div>

      <div className="flex items-center gap-3">
        {env ? (
          <div className="flex items-center gap-2 rounded-full border border-slate-700 bg-[#1E293B] px-3 py-1.5 text-xs">
            {env.adb.available ? (
              <>
                <CheckCircle2 className="h-3.5 w-3.5 text-[#14B8A6]" />
                <span className="text-[#F8FAFC]">ADB Detected</span>
              </>
            ) : (
              <>
                <AlertTriangle className="h-3.5 w-3.5 text-amber-400" />
                <span className="text-amber-200">ADB Not Found</span>
              </>
            )}
          </div>
        ) : (
          <div className="rounded-full border border-slate-700 bg-[#1E293B] px-3 py-1.5 text-xs text-[#94A3B8]">
            Web Preview Mode
          </div>
        )}

        <button
          type="button"
          onClick={onRefresh}
          disabled={loading}
          className="inline-flex items-center gap-2 rounded-lg border border-slate-700 bg-[#1E293B] px-3 py-1.5 text-xs font-medium text-[#F8FAFC] transition-colors hover:border-[#0D9488] hover:text-[#14B8A6] disabled:cursor-not-allowed disabled:opacity-50"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          <span>Refresh</span>
        </button>
      </div>
    </header>
  );
}
