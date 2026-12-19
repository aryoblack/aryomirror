# AryoMirror Security Architecture & Threat Model

## 1. Security Principles

1. **Zero Arbitrary Shell Execution**:
   - The frontend never passes raw shell commands to Rust.
   - All ADB and scrcpy invocations use `std::process::Command` / `tokio::process::Command` with explicit argument arrays (`arg(...)`), never `cmd.exe /C` or shell interpolation.
2. **Strict Input Validation (`security/` module)**:
   - Device serials are validated against strict character/length rules (alphanumeric, `.:_-`).
   - Wireless IPv4/hostname and port inputs are validated before invoking `adb pair` or `adb connect`.
   - File transfer paths are canonicalized and checked against path traversal (`..` escape) and forbidden root paths.
   - Recording/screenshot output directories are constrained to user-configured or app-approved directories.
3. **Loopback-Only Authenticated Streaming**:
   - Local binary streaming endpoints bind exclusively to `127.0.0.1:0` (ephemeral loopback port).
   - Every mirroring session generates a cryptographically random bearer/handshake token (`getrandom` / `rand` CSPRNG).
   - Clients must present the exact session token during WebSocket/stream handshake; unauthorized connections are rejected immediately.
4. **Process & Resource Lifecycle Safety**:
   - Child processes (`adb`, `scrcpy-server` via `adb shell`) are tracked per session with `CancellationToken` and killed cleanly on disconnect, timeout, or application shutdown.
   - ADB port forwards (`adb forward --remove`) are cleaned up in drop/cleanup paths.
5. **Tauri Capabilities & CSP**:
   - Least-privilege Tauri 2 capability configuration (`src-tauri/capabilities/default.json`).
   - Content Security Policy (CSP) restricts script/connect origins to app assets and `127.0.0.1` loopback streaming.
6. **Third-Party License & Binary Integrity**:
   - Official `Genymobile/scrcpy` server binary is pinned to an exact release version with SHA-256 verification and preserved Apache-2.0 license notice.
   - ADB binary integrity and version are checked before use.

## 2. Threat Mitigations Summary

| Threat | Mitigation |
| :--- | :--- |
| Command injection via device serial or filename | Argument-array process spawning + strict regex/allowlist validation |
| Unauthorized local process reading screen stream | `127.0.0.1` bind + per-session CSPRNG token authentication |
| Path traversal during file pull/push | Path normalization, base-directory containment checks, filename sanitization |
| Orphaned `adb` / `scrcpy-server` processes | Session registry + `CancellationToken` + `kill_on_drop` |
| Unbounded memory growth under slow UI | Bounded `tokio::sync::mpsc` channels with frame-drop / backpressure policy |

## 3. Phase 9 Security Audit Checklist

- [x] Zero `cmd.exe`, `sh -c`, or shell interpolation in `src-tauri/src/`.
- [x] Zero `0.0.0.0` binds; loopback WS server binds exclusively to `127.0.0.1:0` with `?token=<256-bit OsRng>` verification (`401 Unauthorized` on mismatch).
- [x] All device serials, wireless hosts/ports/pairing codes, settings, and remote Android paths validated in `security/mod.rs`.
- [x] `tauri.conf.json` CSP restricts connections to `'self'`, `ws://127.0.0.1:*`, and `http://127.0.0.1:*`.
- [x] `capabilities/default.json` grants least-privilege `core:default` only.
- [x] `scrcpy-server-v2.7` verified against pinned SHA-256 on every session launch.
