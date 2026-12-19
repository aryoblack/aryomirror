# AryoMirror Architecture

## 1. Overview

**AryoMirror** is a Windows 10/11 x64 desktop application for Android screen mirroring, remote control, file transfer, and session management. It is built with **Tauri 2** (Rust backend) and **React + TypeScript + Vite + Tailwind CSS** (frontend), backed by **SQLite** for local persistence and a **custom Rust scrcpy client** integrating with the official **Genymobile/scrcpy** server protocol.

## 2. Core Architectural Principles

1. **Clear Ownership Boundaries**:
   - **Frontend (React / TypeScript)**: Presentation, user interaction, canvas/WebCodecs video rendering, audio playback, and typed IPC calls. Never executes shell commands or touches the filesystem directly.
   - **Backend (Rust / Tauri)**: Owns all ADB processes, device lifecycle, session management, TCP/ADB sockets, scrcpy binary protocol parsing, control message serialization, file operations, and SQLite persistence.
2. **High-Throughput Binary Streaming**:
   - Video frames are **never** sent over JSON Tauri events.
   - Video and audio streams use a dedicated loopback binary transport (authenticated local WebSocket or custom Tauri binary channel) with bounded queues and cancellation tokens (`tokio_util::sync::CancellationToken`).
   - Audio processing is decoupled from video processing on independent tasks/buffers.
3. **Protocol Isolation**:
   - All scrcpy wire protocol constants, handshake parsing, video/audio packet framing, and control message encoding live exclusively inside `src-tauri/src/engine/scrcpy/`.
   - Exact version pinning against `Genymobile/scrcpy` is enforced; backward compatibility is never assumed.
4. **Reliability & Resource Cleanup**:
   - Every mirroring session has a structured lifecycle (`Initializing -> Connecting -> Active -> Stopping -> Stopped | Failed`) governed by a `CancellationToken` and RAII cleanup guards so child processes, port forwards, and sockets are deterministically released on disconnect or app exit.
5. **Security by Default**:
   - Strict input validation in Rust for all Tauri command arguments (serials, paths, ports, settings).
   - No arbitrary shell execution exposed to the frontend.
   - Loopback-only (`127.0.0.1`) streaming endpoints with per-session cryptographic tokens.

## 3. System Context & Data Flow

```text
+-------------------------------------------------------------------+
|                        AryoMirror (Windows)                       |
|                                                                   |
|  +-------------------------+       +---------------------------+  |
|  |   React + TypeScript    |       |       Rust Backend        |  |
|  |      (WebView2 UI)      |       |         (Tauri 2)         |  |
|  |                         |       |                           |  |
|  | - Sidebar & Views       |<----->| - commands/ (Tauri IPC)   |  |
|  | - WebCodecs / Canvas    |  IPC  | - events/   (Lifecycle)   |  |
|  | - Input Capture         |       | - core/     (AppState)    |  |
|  | - AudioWorklet / Player |       | - services/ (Orchestration)| |
|  +------------+------------+       +-------------+-------------+  |
|               ^                                  |                |
|               | Binary Stream (127.0.0.1 + Token)|                |
|               +----------------------------------+                |
|               |                                  v                |
|  +------------+------------+       +-------------+-------------+  |
|  |   engine/stream/        |       |   adb/ & engine/scrcpy/   |  |
|  | - Bounded channels      |       | - ADB binary & forward    |  |
|  | - Loopback WS server    |       | - scrcpy-server deploy    |  |
|  +-------------------------+       | - Video/Audio/Control     |  |
|                                    +-------------+-------------+  |
|                                                  |                |
|  +-------------------------+                     |                |
|  |   database/ (SQLite)    |                     |                |
|  | - Migrations & Repos    |                     |                |
|  +-------------------------+                     |                |
+--------------------------------------------------|----------------+
                                                   | USB / TCP-IP
                                                   v
                                    +-----------------------------+
                                    |       Android Device        |
                                    |  (adbd + scrcpy-server.jar) |
                                    +-----------------------------+
```

## 4. Backend Module Layout (`src-tauri/src/`)

| Module | Responsibility |
| :--- | :--- |
| `commands/` | Tauri `#[tauri::command]` handlers; validates inputs and delegates to `services/` |
| `core/` | Application state (`AppState`), structured error types (`AppError`), config, and lifecycle |
| `adb/` | ADB binary discovery/verification, USB device listing, pairing, connect/disconnect, port forwarding, shell/file wrappers |
| `engine/scrcpy/` | Isolated Genymobile scrcpy protocol: server deployment, handshake, demuxing video/audio packets, control message serialization |
| `engine/stream/` | Bounded queues, backpressure handling, cancellation tokens, and authenticated loopback binary streaming server |
| `services/` | Business logic orchestrating ADB, scrcpy sessions, recordings, file transfers, clipboard, and database updates |
| `database/` | SQLite connection pool, embedded versioned migrations, and repository structs |
| `events/` | Typed Tauri event emitters for device changes, session state transitions, and transfer progress |
| `security/` | Input validators (serials, IPv4/port, safe paths), session token generation, and path traversal guards |
| `utils/` | Tracing/logging initialization, platform helpers, and time/formatting utilities |

## 5. Frontend Module Layout (`src/`)

| Directory | Responsibility |
| :--- | :--- |
| `types/` | TypeScript interfaces mirroring Rust DTOs and Tauri events |
| `services/` | Typed wrappers around `invoke` and Tauri event listeners |
| `hooks/` | React hooks for app status, device polling/events, session state, and settings |
| `components/layout/` | App shell, responsive sidebar navigation, top status bar |
| `components/common/` | Reusable UI primitives (badges, cards, buttons, empty states) |
| `pages/` | Top-level views: Dashboard, My Devices, Screen Mirroring, File Manager, Recordings, History, Settings |

## 6. Video & Audio Pipeline Strategy

- **Primary Video Decoder**: WebCodecs (`VideoDecoder`) inside WebView2 (Edge/Chromium-based) rendering `VideoFrame` directly to `<canvas>` for low-latency hardware-accelerated playback.
- **Fallback Strategy**: Feature-detect `VideoDecoder` + codec support (`VideoDecoder.isConfigSupported`) at runtime; fall back to a tested software/MSE or WASM H.264 decoder path if WebCodecs is unavailable or unsupported for a given profile.
- **Audio**: Separate stream and decoder path (Opus/AAC via WebCodecs `AudioDecoder` + `AudioWorklet`) so audio jitter never stalls video frame presentation.
