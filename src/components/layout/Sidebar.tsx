import {
  BookOpen,
  Heart,
  LayoutDashboard,
  Smartphone,
  MonitorPlay,
  FolderKanban,
  Video,
  History,
  Settings,
} from "lucide-react";
import type { NavSection } from "../../types/ipc";
import { openSupportUrl } from "../../services/tauriClient";

interface SidebarProps {
  activeSection: NavSection;
  onSelectSection: (section: NavSection) => void;
  appVersion: string;
}

const NAV_ITEMS: { id: NavSection; label: string; icon: typeof LayoutDashboard }[] = [
  { id: "dashboard", label: "Dashboard", icon: LayoutDashboard },
  { id: "devices", label: "My Devices", icon: Smartphone },
  { id: "mirroring", label: "Screen Mirroring", icon: MonitorPlay },
  { id: "files", label: "File Manager", icon: FolderKanban },
  { id: "recordings", label: "Recordings", icon: Video },
  { id: "history", label: "History", icon: History },
  { id: "guide", label: "User Guide", icon: BookOpen },
  { id: "settings", label: "Settings", icon: Settings },
];

export function Sidebar({ activeSection, onSelectSection, appVersion }: SidebarProps) {
  return (
    <aside className="flex h-full w-64 shrink-0 flex-col border-r border-slate-800 bg-[#111827]">
      <div className="flex items-center gap-3 border-b border-slate-800 px-5 py-4">
        <img
          src="/logo.png"
          alt="AryoMirror Logo"
          className="h-9 w-9 rounded-lg object-cover ring-1 ring-[#0D9488]/40"
        />
        <div>
          <h1 className="text-base font-semibold tracking-tight text-[#F8FAFC]">
            AryoMirror
          </h1>
          <p className="text-xs text-[#94A3B8]">v{appVersion} • Windows x64</p>
        </div>
      </div>

      <nav className="flex-1 space-y-1 p-3" aria-label="Primary Navigation">
        {NAV_ITEMS.map((item) => {
          const Icon = item.icon;
          const isActive = activeSection === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onSelectSection(item.id)}
              className={`flex w-full items-center gap-3 rounded-lg px-3 py-2.5 text-sm font-medium transition-colors ${
                isActive
                  ? "bg-[#0D9488]/15 text-[#14B8A6] ring-1 ring-[#0D9488]/35"
                  : "text-[#94A3B8] hover:bg-[#1E293B] hover:text-[#F8FAFC]"
              }`}
            >
              <Icon className="h-4 w-4 shrink-0" />
              <span>{item.label}</span>
            </button>
          );
        })}
      </nav>

      <div className="space-y-2.5 border-t border-slate-800 p-4">
        <button
          type="button"
          onClick={() => void openSupportUrl()}
          title="Dukung pengembang di Saweria (https://saweria.co/aryocoding)"
          className="flex w-full items-center justify-between rounded-lg border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-xs font-medium text-amber-200 transition-colors hover:border-amber-400/60 hover:bg-amber-500/20"
        >
          <span className="flex items-center gap-2">
            <Heart className="h-3.5 w-3.5 text-amber-400" />
            <span>Dukung via Saweria</span>
          </span>
          <span className="text-[10px] text-amber-300/80">aryocoding</span>
        </button>

        <div className="rounded-lg bg-[#1E293B]/80 p-3 text-xs">
          <div className="flex items-center justify-between">
            <span className="font-medium text-[#F8FAFC]">Engine Target</span>
            <span className="rounded bg-[#0D9488]/20 px-1.5 py-0.5 text-[10px] font-semibold text-[#14B8A6]">
              scrcpy 2.7
            </span>
          </div>
          <p className="mt-1 text-[#94A3B8]">
            Custom Rust protocol client
          </p>
        </div>
      </div>
    </aside>
  );
}
