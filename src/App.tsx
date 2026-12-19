import { useCallback, useEffect, useState } from "react";
import { Sidebar } from "./components/layout/Sidebar";
import { TopBar } from "./components/layout/TopBar";
import { DashboardPage } from "./pages/DashboardPage";
import { FileManagerPage } from "./pages/FileManagerPage";
import { GuidePage } from "./pages/GuidePage";
import { MyDevicesPage } from "./pages/MyDevicesPage";
import { RecordingsPage } from "./pages/RecordingsPage";
import { ScreenMirroringPage } from "./pages/ScreenMirroringPage";
import { HistoryPage, SettingsPage } from "./pages/FeaturePages";
import {
  checkForUpdates,
  fetchEnvironmentStatus,
  fetchSettings,
} from "./services/tauriClient";
import type { EnvironmentStatus, NavSection, UpdateCheckResult } from "./types/ipc";

export function App() {
  const [activeSection, setActiveSection] = useState<NavSection>("dashboard");
  const [selectedMirrorSerial, setSelectedMirrorSerial] = useState<string | null>(null);
  const [isFullscreen, setIsFullscreen] = useState(false);
  const [env, setEnv] = useState<EnvironmentStatus | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [availableUpdate, setAvailableUpdate] = useState<UpdateCheckResult | null>(null);

  const loadEnvironment = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const result = await fetchEnvironmentStatus();
      setEnv(result);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadEnvironment();
    void fetchSettings()
      .then((entries) => {
        const repo =
          entries.find((e) => e.key === "github_repo")?.value?.trim() ||
          "aryoblack/aryomirror";
        const auto = entries.find((e) => e.key === "auto_check_updates")?.value;
        if (repo && auto !== "false") {
          return checkForUpdates(repo).then((res) => {
            if (res.updateAvailable) {
              setAvailableUpdate(res);
            }
          });
        }
      })
      .catch(() => {
        // Silent ignore on startup update check failure
      });
  }, [loadEnvironment]);

  function renderPage() {
    switch (activeSection) {
      case "dashboard":
        return (
          <DashboardPage
            env={env}
            error={error}
            onNavigate={setActiveSection}
            onMirrorDevice={(serial) => {
              setSelectedMirrorSerial(serial);
              setActiveSection("mirroring");
            }}
            onBrowseFiles={(serial) => {
              setSelectedMirrorSerial(serial);
              setActiveSection("files");
            }}
          />
        );
      case "devices":
        return (
          <MyDevicesPage
            onSelectMirrorDevice={(serial) => {
              setSelectedMirrorSerial(serial);
              setActiveSection("mirroring");
            }}
          />
        );
      case "mirroring":
        return (
          <ScreenMirroringPage
            selectedSerial={selectedMirrorSerial}
            isFullscreen={isFullscreen}
            onFullscreenChange={setIsFullscreen}
          />
        );
      case "files":
        return <FileManagerPage selectedSerial={selectedMirrorSerial} />;
      case "recordings":
        return <RecordingsPage />;
      case "history":
        return <HistoryPage />;
      case "guide":
        return <GuidePage />;
      case "settings":
        return (
          <SettingsPage
            appVersion={env?.appVersion ?? "0.2.0"}
            onAdbUpdated={() => void loadEnvironment()}
          />
        );
    }
  }

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[#0F172A] text-[#F8FAFC]">
      {!isFullscreen && (
        <Sidebar
          activeSection={activeSection}
          onSelectSection={setActiveSection}
          appVersion={env?.appVersion ?? "0.2.0"}
        />
      )}

      <div className="flex min-w-0 flex-1 flex-col">
        {!isFullscreen && (
          <TopBar
            activeSection={activeSection}
            env={env}
            loading={loading}
            onRefresh={() => void loadEnvironment()}
          />
        )}
        {!isFullscreen && availableUpdate && (
          <div className="flex items-center justify-between border-b border-[#0D9488]/40 bg-[#0D9488]/15 px-6 py-2 text-xs text-[#F8FAFC]">
            <span>
              New version <strong className="text-[#14B8A6]">v{availableUpdate.latestVersion}</strong> is available on GitHub.
            </span>
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => setActiveSection("settings")}
                className="rounded bg-[#0D9488] px-2.5 py-1 text-[11px] font-semibold text-white hover:bg-[#14B8A6]"
              >
                Update in Settings
              </button>
              <button
                type="button"
                onClick={() => setAvailableUpdate(null)}
                className="text-[11px] text-[#94A3B8] hover:text-[#F8FAFC]"
              >
                Dismiss
              </button>
            </div>
          </div>
        )}
        <main className={`flex-1 overflow-y-auto ${isFullscreen ? "p-2" : "p-6"}`}>
          {renderPage()}
        </main>
      </div>
    </div>
  );
}

export default App;
