# AryoMirror

**AryoMirror** is a production-quality Windows 10/11 x64 desktop application for Android screen mirroring, remote control, bidirectional file transfer, and session management.

Built with **Rust**, **Tauri 2**, **React**, **TypeScript**, **Vite**, **Tailwind CSS**, **SQLite**, and a custom Rust client implementing the official **Genymobile/scrcpy v2.7** protocol.

---

## Features

- **USB & Wireless ADB Discovery**: Automatic ADB binary resolution (`configured -> bundled -> Android SDK -> PATH`), `adb devices -l` parsing, authorization state tracking, and `getprop` device metadata enrichment.
- **Wireless ADB Pairing & Connection**: Android 11+ `adb pair`, `adb connect` / `disconnect`, `adb tcpip 5555`, and one-click reconnect for saved wireless devices.
- **Custom scrcpy v2.7 Protocol Client**: SHA-256 verified `scrcpy-server-v2.7` deployment, `adb forward` tunneling, protocol handshake, and bounded-queue video packet demuxing.
- **Authenticated Loopback Binary Streaming**: `127.0.0.1` WebSocket server with 256-bit CSPRNG per-session token authentication and WebCodecs `VideoDecoder` + `<canvas>` rendering (with automatic fallback diagnostics).
- **Remote Input & Navigation**: Mouse/touch injection, scroll wheel, keyboard & text input, clipboard sync (`SET_CLIPBOARD`), and Android navigation controls (`Back`, `Home`, `Recents`, `Vol+`, `Vol-`, `Rotate`, `Power`).
- **Media & File Management**: PNG screenshot capture, local `.h264` stream recording, and bidirectional ADB file manager (`ls`, `push`, `pull`) with path-traversal protection.
- **SQLite Persistence**: Versioned migrations for `devices`, `device_profiles`, `sessions`, `recordings`, `transfers`, `settings`, `favorites`, and `app_logs`.

---

## Prerequisites

- **OS**: Windows 10 / 11 x64
- **WebView2 Runtime** (pre-installed on Windows 11)
- **Rust** (stable `x86_64-pc-windows-msvc`, 1.77+)
- **Node.js** (v20+ / v22+) & **npm**
- **Android Platform Tools (`adb.exe`)**: Bundled in the Windows installer (`resources/adb/adb.exe`), with fallback to `%LOCALAPPDATA%\Android\Sdk\platform-tools\adb.exe`, system `PATH`, or a custom path in **Settings**.

---

## Commands

```powershell
# Install frontend dependencies
npm install

# Type-check and build frontend
npm run build

# Run Rust unit & integration tests
cargo test --manifest-path src-tauri/Cargo.toml

# Run in development mode (Tauri + Vite)
npm run tauri dev

# Build release binary and Windows NSIS installer
npm run tauri build
```

---

## Third-Party Components

- **Genymobile/scrcpy** (`v2.7`, `Apache-2.0`) — see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) and [src-tauri/resources/scrcpy/LICENSE](src-tauri/resources/scrcpy/LICENSE).

---

## Known Limitations

- Live mirroring, input injection, screenshot capture, and file transfer require a physical Android device (or emulator) with **USB Debugging** / **Wireless Debugging** enabled.
- WebCodecs hardware decoding depends on WebView2 GPU/codec support on the host machine; unsupported environments automatically fall back to diagnostic mode.

---

## Support the Developer

If you find **AryoMirror** useful, you can support ongoing development via Saweria:
- **Saweria**: https://saweria.co/aryocoding
