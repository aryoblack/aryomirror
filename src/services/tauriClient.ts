import { invoke } from "@tauri-apps/api/core";
import type {
  AdbProbeResult,
  AppLogEntry,
  DeviceInventory,
  EnvironmentStatus,
  MediaRecord,
  RemoteFileEntry,
  ScrcpyLaunchConfig,
  ScrcpySessionInfo,
  ScrcpySessionStats,
  SessionHistoryRecord,
  SettingEntry,
  TransferRecord,
  UpdateCheckResult,
  WirelessCommandResult,
} from "../types/ipc";

function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function extractErrorMessage(err: unknown): string {
  if (typeof err === "object" && err !== null && "message" in err) {
    return String((err as { message: unknown }).message);
  }
  if (err instanceof Error) {
    return err.message;
  }
  return String(err);
}

export async function fetchEnvironmentStatus(): Promise<EnvironmentStatus | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return invoke<EnvironmentStatus>("get_environment_status");
}

export async function fetchSettings(): Promise<SettingEntry[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return invoke<SettingEntry[]>("get_settings");
}

export async function saveSetting(key: string, value: string): Promise<SettingEntry> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active; cannot persist settings.");
  }
  return invoke<SettingEntry>("update_setting", { key, value });
}

export async function setAdbPath(adbPath: string | null): Promise<AdbProbeResult> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active; cannot configure ADB.");
  }
  return invoke<AdbProbeResult>("set_adb_path", { adbPath });
}

export async function fetchRecentLogs(limit = 50): Promise<AppLogEntry[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return invoke<AppLogEntry[]>("get_recent_logs", { limit });
}

export async function scanDevices(): Promise<DeviceInventory> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active; cannot run ADB scan.");
  }
  return invoke<DeviceInventory>("scan_devices");
}

export async function listSavedDevices(): Promise<DeviceInventory> {
  if (!isTauriRuntime()) {
    return {
      liveDevices: [],
      savedDevices: [],
      favoriteDeviceIds: [],
      scannedAt: "",
    };
  }
  return invoke<DeviceInventory>("list_saved_devices");
}

export async function toggleFavoriteDevice(deviceId: string): Promise<boolean> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active.");
  }
  return invoke<boolean>("toggle_favorite_device", { deviceId });
}

export async function pairWirelessDevice(
  host: string,
  port: number,
  pairingCode: string
): Promise<WirelessCommandResult> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active.");
  }
  return invoke<WirelessCommandResult>("pair_wireless_device", {
    host,
    port,
    pairingCode,
  });
}

export async function connectWirelessDevice(
  host: string,
  port: number
): Promise<WirelessCommandResult> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active.");
  }
  return invoke<WirelessCommandResult>("connect_wireless_device", { host, port });
}

export async function disconnectWirelessDevice(
  serial: string
): Promise<WirelessCommandResult> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active.");
  }
  return invoke<WirelessCommandResult>("disconnect_wireless_device", { serial });
}

export async function enableDeviceTcpip(
  serial: string,
  port = 5555
): Promise<WirelessCommandResult> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active.");
  }
  return invoke<WirelessCommandResult>("enable_device_tcpip", { serial, port });
}

export async function startMirrorSession(
  serial: string,
  config?: ScrcpyLaunchConfig
): Promise<ScrcpySessionInfo> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active.");
  }
  return invoke<ScrcpySessionInfo>("start_mirror_session", { serial, config });
}

export async function stopMirrorSession(sessionId: string): Promise<boolean> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active.");
  }
  return invoke<boolean>("stop_mirror_session", { sessionId });
}

export async function getMirrorSessionStats(
  sessionId: string
): Promise<ScrcpySessionStats> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active.");
  }
  return invoke<ScrcpySessionStats>("get_mirror_session_stats", { sessionId });
}

export async function sendTouchEvent(
  sessionId: string,
  action: number,
  x: number,
  y: number,
  screenWidth: number,
  screenHeight: number
): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("send_touch_event", {
    sessionId,
    action,
    x,
    y,
    screenWidth,
    screenHeight,
  });
}

export async function sendScrollEvent(
  sessionId: string,
  x: number,
  y: number,
  screenWidth: number,
  screenHeight: number,
  hscroll: number,
  vscroll: number
): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("send_scroll_event", {
    sessionId,
    x,
    y,
    screenWidth,
    screenHeight,
    hscroll,
    vscroll,
  });
}

export async function sendKeycodeEvent(
  sessionId: string,
  action: number,
  keycode: number,
  metastate = 0
): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("send_keycode_event", {
    sessionId,
    action,
    keycode,
    metastate,
  });
}

export async function sendTextInput(
  sessionId: string,
  text: string
): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("send_text_input", { sessionId, text });
}

export async function sendDeviceAction(
  sessionId: string,
  action: string
): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("send_device_action", { sessionId, action });
}

export async function sendClipboardText(
  sessionId: string,
  text: string,
  paste = false
): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("send_clipboard_text", { sessionId, text, paste });
}

export async function captureScreenshot(
  serial: string,
  sessionId?: string,
  outputPath?: string | null
): Promise<MediaRecord> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active.");
  }
  return invoke<MediaRecord>("capture_screenshot", {
    serial,
    sessionId,
    outputPath: outputPath ?? null,
  });
}

export async function startRecording(
  sessionId: string,
  outputPath?: string | null
): Promise<string> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active.");
  }
  return invoke<string>("start_recording", {
    sessionId,
    outputPath: outputPath ?? null,
  });
}

export async function stopRecording(sessionId: string): Promise<MediaRecord> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active.");
  }
  return invoke<MediaRecord>("stop_recording", { sessionId });
}

export async function listRecordings(limit = 50): Promise<MediaRecord[]> {
  if (!isTauriRuntime()) return [];
  return invoke<MediaRecord[]>("list_recordings", { limit });
}

export async function deleteRecording(id: string): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>("delete_recording", { id });
}

export async function listRemoteFiles(
  serial: string,
  remotePath: string
): Promise<RemoteFileEntry[]> {
  if (!isTauriRuntime()) return [];
  return invoke<RemoteFileEntry[]>("list_remote_files", { serial, remotePath });
}

export async function pushFileToDevice(
  serial: string,
  localPath: string,
  remoteDir: string
): Promise<TransferRecord> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active.");
  }
  return invoke<TransferRecord>("push_file_to_device", {
    serial,
    localPath,
    remoteDir,
  });
}

export async function pullFileFromDevice(
  serial: string,
  remotePath: string,
  localPath?: string | null
): Promise<TransferRecord> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active.");
  }
  return invoke<TransferRecord>("pull_file_from_device", {
    serial,
    remotePath,
    localPath: localPath ?? null,
  });
}

export async function listTransfers(limit = 50): Promise<TransferRecord[]> {
  if (!isTauriRuntime()) return [];
  return invoke<TransferRecord[]>("list_transfers", { limit });
}

export async function listActiveSessions(): Promise<ScrcpySessionInfo[]> {
  if (!isTauriRuntime()) return [];
  return invoke<ScrcpySessionInfo[]>("list_active_sessions");
}

export async function listSessionHistory(limit = 50): Promise<SessionHistoryRecord[]> {
  if (!isTauriRuntime()) return [];
  return invoke<SessionHistoryRecord[]>("list_session_history", { limit });
}

export async function clearSessionHistory(): Promise<number> {
  if (!isTauriRuntime()) return 0;
  return invoke<number>("clear_session_history");
}

export async function setWindowFullscreen(fullscreen: boolean): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("set_window_fullscreen", { fullscreen });
}

export async function setWindowAlwaysOnTop(alwaysOnTop: boolean): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("set_window_always_on_top", { alwaysOnTop });
}

export async function installApkOnDevice(
  serial: string,
  localPath: string
): Promise<string> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active.");
  }
  return invoke<string>("install_apk_on_device", { serial, localPath });
}

export async function revealInExplorer(filePath: string): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("reveal_in_explorer", { filePath });
}

export async function checkForUpdates(repo: string): Promise<UpdateCheckResult> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active.");
  }
  return invoke<UpdateCheckResult>("check_for_updates", { repo });
}

export async function downloadAndInstallUpdate(
  installerUrl: string,
  installerName: string
): Promise<string> {
  if (!isTauriRuntime()) {
    throw new Error("Tauri runtime is not active.");
  }
  return invoke<string>("download_and_install_update", {
    installerUrl,
    installerName,
  });
}

export async function openSupportUrl(): Promise<void> {
  if (!isTauriRuntime()) {
    window.open("https://saweria.co/aryocoding", "_blank", "noopener,noreferrer");
    return;
  }
  return invoke<void>("open_support_url");
}
