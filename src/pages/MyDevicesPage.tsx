import { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Link2,
  MonitorPlay,
  PlugZap,
  RefreshCw,
  Smartphone,
  Star,
  Unplug,
  Usb,
  Wifi,
  X,
} from "lucide-react";
import type {
  DeviceAuthState,
  DeviceInventory,
  DeviceRecord,
  DiscoveredDevice,
} from "../types/ipc";
import {
  connectWirelessDevice,
  disconnectWirelessDevice,
  enableDeviceTcpip,
  extractErrorMessage,
  listSavedDevices,
  pairWirelessDevice,
  scanDevices,
  toggleFavoriteDevice,
} from "../services/tauriClient";

function formatAuthBadge(state: DeviceAuthState) {
  if (state === "device") {
    return {
      label: "Authorized",
      className: "bg-[#0D9488]/20 text-[#14B8A6] border-[#0D9488]/40",
      icon: CheckCircle2,
    };
  }
  if (state === "unauthorized") {
    return {
      label: "Unauthorized — Accept RSA prompt on phone",
      className: "bg-amber-500/15 text-amber-300 border-amber-500/40",
      icon: AlertTriangle,
    };
  }
  if (state === "offline") {
    return {
      label: "Offline",
      className: "bg-slate-700/60 text-[#94A3B8] border-slate-600",
      icon: AlertTriangle,
    };
  }
  return {
    label: `Unknown (${state.unknown})`,
    className: "bg-rose-500/15 text-rose-300 border-rose-500/40",
    icon: AlertTriangle,
  };
}

export function MyDevicesPage({
  onSelectMirrorDevice,
}: {
  onSelectMirrorDevice?: (serial: string) => void;
}) {
  const [inventory, setInventory] = useState<DeviceInventory | null>(null);
  const [scanning, setScanning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [showWirelessPanel, setShowWirelessPanel] = useState(false);
  const [wirelessTab, setWirelessTab] = useState<"connect" | "pair">("connect");
  const [host, setHost] = useState("");
  const [port, setPort] = useState("5555");
  const [pairingCode, setPairingCode] = useState("");
  const [wirelessBusy, setWirelessBusy] = useState(false);

  const handleScan = useCallback(async () => {
    setScanning(true);
    setError(null);
    try {
      const result = await scanDevices();
      setInventory(result);
    } catch (err) {
      setError(extractErrorMessage(err));
    } finally {
      setScanning(false);
    }
  }, []);

  useEffect(() => {
    void listSavedDevices().then(setInventory);
    void handleScan();
  }, [handleScan]);

  const savedBySerial = useMemo(() => {
    const map = new Map<string, DeviceRecord>();
    for (const d of inventory?.savedDevices ?? []) {
      map.set(d.serial, d);
    }
    return map;
  }, [inventory]);

  const liveSerials = useMemo(() => {
    return new Set((inventory?.liveDevices ?? []).map((d) => d.serial));
  }, [inventory]);

  const offlineSaved = useMemo(() => {
    return (inventory?.savedDevices ?? []).filter((d) => !liveSerials.has(d.serial));
  }, [inventory, liveSerials]);

  const favoritesSet = useMemo(() => {
    return new Set(inventory?.favoriteDeviceIds ?? []);
  }, [inventory]);

  async function handleToggleFavorite(deviceId: string) {
    try {
      const isFav = await toggleFavoriteDevice(deviceId);
      setInventory((prev) => {
        if (!prev) return prev;
        const nextFavs = isFav
          ? [...prev.favoriteDeviceIds, deviceId]
          : prev.favoriteDeviceIds.filter((id) => id !== deviceId);
        return { ...prev, favoriteDeviceIds: nextFavs };
      });
    } catch (err) {
      setError(extractErrorMessage(err));
    }
  }

  async function handleWirelessSubmit(e: React.FormEvent) {
    e.preventDefault();
    const parsedPort = Number.parseInt(port, 10);
    if (!Number.isInteger(parsedPort) || parsedPort < 1 || parsedPort > 65535) {
      setError("Port must be a number between 1 and 65535.");
      return;
    }

    setWirelessBusy(true);
    setError(null);
    setNotice(null);
    try {
      if (wirelessTab === "pair") {
        const res = await pairWirelessDevice(host, parsedPort, pairingCode);
        setNotice(`${res.message} — Switch to Connect tab with the device's main Wireless Debugging port.`);
        setPairingCode("");
        setWirelessTab("connect");
      } else {
        const res = await connectWirelessDevice(host, parsedPort);
        setNotice(res.message);
        setShowWirelessPanel(false);
        await handleScan();
      }
    } catch (err) {
      setError(extractErrorMessage(err));
    } finally {
      setWirelessBusy(false);
    }
  }

  async function handleQuickConnect(ip: string, targetPort: number) {
    setError(null);
    setNotice(null);
    setWirelessBusy(true);
    try {
      const res = await connectWirelessDevice(ip, targetPort);
      setNotice(res.message);
      await handleScan();
    } catch (err) {
      setError(extractErrorMessage(err));
    } finally {
      setWirelessBusy(false);
    }
  }

  async function handleDisconnect(serial: string) {
    setError(null);
    setNotice(null);
    try {
      const res = await disconnectWirelessDevice(serial);
      setNotice(res.message);
      await handleScan();
    } catch (err) {
      setError(extractErrorMessage(err));
    }
  }

  async function handleEnableTcpip(serial: string) {
    setError(null);
    setNotice(null);
    try {
      const res = await enableDeviceTcpip(serial, 5555);
      setNotice(`${res.message}. You can now connect wirelessly using the phone's IP and port 5555.`);
    } catch (err) {
      setError(extractErrorMessage(err));
    }
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-800 bg-[#1E293B] p-4">
        <div>
          <h3 className="text-sm font-semibold text-[#F8FAFC]">Device Discovery</h3>
          <p className="text-xs text-[#94A3B8]">
            {inventory?.scannedAt
              ? `Last ADB scan: ${inventory.scannedAt}`
              : "Scan attached USB and active Wireless ADB devices"}
          </p>
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => void handleScan()}
            disabled={scanning}
            className="inline-flex items-center gap-2 rounded-lg bg-[#0D9488] px-3.5 py-2 text-xs font-semibold text-white transition-colors hover:bg-[#14B8A6] disabled:cursor-not-allowed disabled:opacity-50"
          >
            <RefreshCw className={`h-4 w-4 ${scanning ? "animate-spin" : ""}`} />
            <span>{scanning ? "Scanning..." : "Scan USB Devices"}</span>
          </button>
          <button
            type="button"
            onClick={() => {
              setShowWirelessPanel((prev) => !prev);
              setError(null);
            }}
            className="inline-flex items-center gap-2 rounded-lg border border-slate-700 bg-[#0F172A] px-3.5 py-2 text-xs font-medium text-[#F8FAFC] transition-colors hover:border-[#0D9488] hover:text-[#14B8A6]"
          >
            <Wifi className="h-4 w-4" />
            <span>Wireless ADB</span>
          </button>
        </div>
      </div>

      {showWirelessPanel && (
        <form
          onSubmit={handleWirelessSubmit}
          className="rounded-xl border border-[#0D9488]/40 bg-[#1E293B] p-5 space-y-4"
        >
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <button
                type="button"
                onClick={() => setWirelessTab("connect")}
                className={`rounded-lg px-3 py-1.5 text-xs font-semibold transition-colors ${
                  wirelessTab === "connect"
                    ? "bg-[#0D9488] text-white"
                    : "bg-[#0F172A] text-[#94A3B8] hover:text-[#F8FAFC]"
                }`}
              >
                Connect (IP:Port)
              </button>
              <button
                type="button"
                onClick={() => setWirelessTab("pair")}
                className={`rounded-lg px-3 py-1.5 text-xs font-semibold transition-colors ${
                  wirelessTab === "pair"
                    ? "bg-[#0D9488] text-white"
                    : "bg-[#0F172A] text-[#94A3B8] hover:text-[#F8FAFC]"
                }`}
              >
                Pair (Android 11+ Code)
              </button>
            </div>
            <button
              type="button"
              onClick={() => setShowWirelessPanel(false)}
              className="rounded p-1 text-[#94A3B8] hover:bg-[#0F172A] hover:text-[#F8FAFC]"
            >
              <X className="h-4 w-4" />
            </button>
          </div>

          <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
            <div>
              <label className="block text-xs font-medium text-[#94A3B8]">
                Device IP / Host
              </label>
              <input
                type="text"
                required
                placeholder="192.168.1.45"
                value={host}
                onChange={(e) => setHost(e.target.value)}
                className="mt-1 w-full rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-2 font-mono text-xs text-[#F8FAFC] outline-none focus:border-[#0D9488]"
              />
            </div>
            <div>
              <label className="block text-xs font-medium text-[#94A3B8]">
                {wirelessTab === "pair" ? "Pairing Port" : "ADB Port"}
              </label>
              <input
                type="number"
                required
                min={1}
                max={65535}
                value={port}
                onChange={(e) => setPort(e.target.value)}
                className="mt-1 w-full rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-2 font-mono text-xs text-[#F8FAFC] outline-none focus:border-[#0D9488]"
              />
            </div>
            {wirelessTab === "pair" && (
              <div>
                <label className="block text-xs font-medium text-[#94A3B8]">
                  6-Digit Pairing Code
                </label>
                <input
                  type="text"
                  required
                  placeholder="482910"
                  value={pairingCode}
                  onChange={(e) => setPairingCode(e.target.value)}
                  className="mt-1 w-full rounded-lg border border-slate-700 bg-[#0F172A] px-3 py-2 font-mono text-xs text-[#F8FAFC] outline-none focus:border-[#0D9488]"
                />
              </div>
            )}
          </div>

          <div className="flex items-center justify-end gap-2">
            <button
              type="submit"
              disabled={wirelessBusy}
              className="inline-flex items-center gap-2 rounded-lg bg-[#0D9488] px-4 py-2 text-xs font-semibold text-white transition-colors hover:bg-[#14B8A6] disabled:opacity-50"
            >
              <Link2 className="h-3.5 w-3.5" />
              <span>
                {wirelessBusy
                  ? "Working..."
                  : wirelessTab === "pair"
                    ? "Pair Device"
                    : "Connect Device"}
              </span>
            </button>
          </div>
        </form>
      )}

      {notice && (
        <div className="rounded-xl border border-[#0D9488]/40 bg-[#0D9488]/10 p-4 text-xs text-[#14B8A6]">
          {notice}
        </div>
      )}

      {error && (
        <div className="rounded-xl border border-rose-500/40 bg-rose-950/30 p-4 text-xs text-rose-200">
          {error}
        </div>
      )}

      {inventory && inventory.liveDevices.length > 0 ? (
        <section className="space-y-3">
          <h4 className="text-xs font-semibold uppercase tracking-wider text-[#94A3B8]">
            Attached Devices ({inventory.liveDevices.length})
          </h4>
          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            {inventory.liveDevices.map((dev: DiscoveredDevice) => {
              const saved = savedBySerial.get(dev.serial);
              const isFav = saved ? favoritesSet.has(saved.id) : false;
              const badge = formatAuthBadge(dev.state);
              const BadgeIcon = badge.icon;
              const displayTitle =
                dev.marketName ?? dev.model ?? dev.product ?? dev.serial;

              return (
                <div
                  key={dev.serial}
                  className="rounded-xl border border-slate-800 bg-[#1E293B] p-4"
                >
                  <div className="flex items-start justify-between gap-3">
                    <div className="flex items-center gap-3">
                      <div className="flex h-10 w-10 items-center justify-center rounded-lg bg-[#0F172A] text-[#14B8A6]">
                        {dev.connectionType === "wireless" ? (
                          <Wifi className="h-5 w-5" />
                        ) : (
                          <Usb className="h-5 w-5" />
                        )}
                      </div>
                      <div>
                        <h5 className="text-sm font-semibold text-[#F8FAFC]">
                          {displayTitle}
                        </h5>
                        <p className="font-mono text-xs text-[#94A3B8]">
                          {dev.serial}
                        </p>
                      </div>
                    </div>

                    {saved && (
                      <button
                        type="button"
                        onClick={() => void handleToggleFavorite(saved.id)}
                        title={isFav ? "Remove from favorites" : "Add to favorites"}
                        className="rounded-lg p-1.5 text-[#94A3B8] transition-colors hover:bg-[#0F172A] hover:text-[#14B8A6]"
                      >
                        <Star
                          className={`h-4 w-4 ${
                            isFav ? "fill-[#14B8A6] text-[#14B8A6]" : ""
                          }`}
                        />
                      </button>
                    )}
                  </div>

                  <div className="mt-3 flex flex-wrap items-center gap-2">
                    <span
                      className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-[11px] font-medium ${badge.className}`}
                    >
                      <BadgeIcon className="h-3 w-3" />
                      {badge.label}
                    </span>
                    <span className="rounded-full bg-[#0F172A] px-2.5 py-0.5 text-[11px] font-medium uppercase text-[#94A3B8]">
                      {dev.connectionType}
                    </span>
                    {dev.androidVersion && (
                      <span className="rounded-full bg-[#0F172A] px-2.5 py-0.5 text-[11px] text-[#94A3B8]">
                        Android {dev.androidVersion}
                        {dev.sdkVersion ? ` (API ${dev.sdkVersion})` : ""}
                      </span>
                    )}
                  </div>

                  <div className="mt-4 flex flex-wrap items-center justify-between gap-2 border-t border-slate-700/60 pt-3 text-xs text-[#94A3B8]">
                    <span>
                      {dev.manufacturer ? `${dev.manufacturer} • ` : ""}
                      {dev.deviceCodename ?? "Unknown codename"}
                    </span>
                    <div className="flex items-center gap-2">
                      {dev.connectionType === "usb" && dev.state === "device" && (
                        <button
                          type="button"
                          onClick={() => void handleEnableTcpip(dev.serial)}
                          className="inline-flex items-center gap-1 rounded-lg border border-slate-700 bg-[#0F172A] px-2.5 py-1.5 text-xs text-[#F8FAFC] transition-colors hover:border-[#0D9488] hover:text-[#14B8A6]"
                        >
                          <PlugZap className="h-3.5 w-3.5" />
                          <span>TCP/IP 5555</span>
                        </button>
                      )}
                      {dev.connectionType === "wireless" && (
                        <button
                          type="button"
                          onClick={() => void handleDisconnect(dev.serial)}
                          className="inline-flex items-center gap-1 rounded-lg border border-rose-500/40 bg-rose-950/30 px-2.5 py-1.5 text-xs text-rose-200 transition-colors hover:bg-rose-900/40"
                        >
                          <Unplug className="h-3.5 w-3.5" />
                          <span>Disconnect</span>
                        </button>
                      )}
                      <button
                        type="button"
                        disabled={dev.state !== "device"}
                        onClick={() => onSelectMirrorDevice?.(dev.serial)}
                        title={
                          dev.state === "device"
                            ? "Open in Screen Mirroring (scrcpy v2.7)"
                            : "Device must be authorized before mirroring"
                        }
                        className="inline-flex items-center gap-1.5 rounded-lg bg-[#0D9488] px-3 py-1.5 text-xs font-semibold text-white transition-colors hover:bg-[#14B8A6] disabled:cursor-not-allowed disabled:bg-[#0D9488]/20 disabled:text-[#14B8A6]/60"
                      >
                        <MonitorPlay className="h-3.5 w-3.5" />
                        <span>Mirror</span>
                      </button>
                    </div>
                  </div>
                </div>
              );
            })}
          </div>
        </section>
      ) : (
        <div className="flex flex-col items-center justify-center rounded-xl border border-dashed border-slate-700 bg-[#1E293B]/40 px-6 py-12 text-center">
          <Smartphone className="h-10 w-10 text-[#94A3B8]" />
          <h4 className="mt-3 text-sm font-semibold text-[#F8FAFC]">
            No Attached Android Devices Detected
          </h4>
          <p className="mt-1 max-w-md text-xs text-[#94A3B8]">
            Connect a USB cable with USB Debugging enabled, or use{" "}
            <strong className="text-[#F8FAFC]">Wireless ADB</strong> to pair and connect over Wi-Fi.
          </p>
        </div>
      )}

      {offlineSaved.length > 0 && (
        <section className="space-y-3">
          <h4 className="text-xs font-semibold uppercase tracking-wider text-[#94A3B8]">
            Previously Seen Devices ({offlineSaved.length})
          </h4>
          <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
            {offlineSaved.map((dev) => (
              <div
                key={dev.id}
                className="flex items-center justify-between rounded-xl border border-slate-800 bg-[#1E293B]/60 px-4 py-3 text-xs"
              >
                <div>
                  <div className="font-semibold text-[#F8FAFC]">
                    {dev.name ?? dev.model ?? dev.serial}
                  </div>
                  <div className="font-mono text-[#94A3B8]">{dev.serial}</div>
                </div>
                {dev.connectionType === "wireless" && dev.ipAddress && dev.port ? (
                  <button
                    type="button"
                    disabled={wirelessBusy}
                    onClick={() =>
                      void handleQuickConnect(dev.ipAddress!, dev.port!)
                    }
                    className="inline-flex items-center gap-1.5 rounded-lg border border-[#0D9488]/40 bg-[#0D9488]/15 px-3 py-1.5 text-xs font-medium text-[#14B8A6] hover:bg-[#0D9488]/25 disabled:opacity-50"
                  >
                    <Wifi className="h-3.5 w-3.5" />
                    <span>Reconnect</span>
                  </button>
                ) : (
                  <span className="rounded bg-slate-800 px-2 py-0.5 text-[11px] text-[#94A3B8]">
                    Disconnected
                  </span>
                )}
              </div>
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
