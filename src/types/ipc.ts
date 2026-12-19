export type NavSection =
  | "dashboard"
  | "devices"
  | "mirroring"
  | "files"
  | "recordings"
  | "history"
  | "guide"
  | "settings";

export interface AdbProbeResult {
  available: boolean;
  resolvedPath: string | null;
  source: string;
  versionLine: string | null;
}

export interface ScrcpyEngineInfo {
  pinnedVersion: string;
  upstreamRepo: string;
  license: string;
  serverVerified: boolean;
  protocolReady: boolean;
}

export interface ScrcpyLaunchConfig {
  maxSize: number;
  videoBitRate: number;
  maxFps: number;
  videoCodec: string;
  audio: boolean;
  control: boolean;
}

export interface ScrcpySessionInfo {
  sessionId: string;
  serial: string;
  deviceName: string;
  codec: string;
  width: number;
  height: number;
  localPort: number;
  wsPort: number;
  audioWsPort: number;
  audioCodec: string | null;
  streamToken: string;
}

export interface ScrcpySessionStats {
  sessionId: string;
  serial: string;
  packetsReceived: number;
  bytesReceived: number;
  active: boolean;
  lastError: string | null;
}

export interface EnvironmentStatus {
  appName: string;
  appVersion: string;
  os: string;
  arch: string;
  startedAt: string;
  currentPhase: string;
  dbPath: string;
  migrationsApplied: number;
  activeStreams: number;
  adb: AdbProbeResult;
  scrcpy: ScrcpyEngineInfo;
}

export interface SettingEntry {
  key: string;
  value: string;
  updatedAt: string;
}

export interface AppLogEntry {
  id: number;
  level: string;
  module: string;
  message: string;
  contextJson: string | null;
  createdAt: string;
}

export type DeviceAuthState =
  | "device"
  | "unauthorized"
  | "offline"
  | { unknown: string };

export interface DiscoveredDevice {
  serial: string;
  state: DeviceAuthState;
  connectionType: string;
  ipAddress: string | null;
  port: number | null;
  model: string | null;
  manufacturer: string | null;
  marketName: string | null;
  androidVersion: string | null;
  sdkVersion: number | null;
  product: string | null;
  deviceCodename: string | null;
  transportId: string | null;
}

export interface DeviceRecord {
  id: string;
  serial: string;
  name: string | null;
  model: string | null;
  manufacturer: string | null;
  androidVersion: string | null;
  sdkVersion: number | null;
  connectionType: string;
  ipAddress: string | null;
  port: number | null;
  lastSeenAt: string;
  createdAt: string;
  updatedAt: string;
}

export interface DeviceInventory {
  liveDevices: DiscoveredDevice[];
  savedDevices: DeviceRecord[];
  favoriteDeviceIds: string[];
  scannedAt: string;
}

export interface WirelessCommandResult {
  success: boolean;
  target: string;
  message: string;
}

export interface MediaRecord {
  id: string;
  sessionId: string | null;
  deviceId: string;
  mediaType: "recording" | "screenshot";
  filePath: string;
  fileSizeBytes: number;
  durationMs: number | null;
  width: number | null;
  height: number | null;
  createdAt: string;
}

export interface RemoteFileEntry {
  name: string;
  path: string;
  isDir: boolean;
  sizeBytes: number;
  permissions: string;
}

export interface TransferRecord {
  id: string;
  deviceId: string;
  direction: "push" | "pull";
  localPath: string;
  remotePath: string;
  fileSizeBytes: number;
  status: string;
  errorMessage: string | null;
  startedAt: string;
  completedAt: string | null;
}

export interface SessionHistoryRecord {
  id: string;
  deviceId: string;
  deviceName: string | null;
  serial: string | null;
  connectionType: string;
  status: string;
  startedAt: string;
  endedAt: string | null;
  errorMessage: string | null;
}

export interface UpdateCheckResult {
  currentVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  releaseUrl: string;
  releaseNotes: string;
  installerUrl: string | null;
  installerName: string | null;
  installerSizeBytes: number | null;
  publishedAt: string | null;
}

export interface SerializedAppError {
  code: string;
  message: string;
}
