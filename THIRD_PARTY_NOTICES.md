# Third-Party Notices

AryoMirror integrates with the following official third-party component:

## Genymobile/scrcpy (Server)

- **Repository**: https://github.com/Genymobile/scrcpy
- **Pinned Version**: `v2.7`
- **License**: Apache License 2.0 (see [src-tauri/resources/scrcpy/LICENSE](src-tauri/resources/scrcpy/LICENSE))
- **Binary**: `src-tauri/resources/scrcpy/scrcpy-server-v2.7`
- **SHA-256**: `a23c5659f36c260f105c022d27bcb3eafffa26070e7baa9eda66d01377a1adba`

AryoMirror deploys `scrcpy-server-v2.7` to the target Android device over ADB and implements a custom Rust protocol client in `src-tauri/src/engine/scrcpy/` matching the `v2.7` wire protocol.

## Android SDK Platform-Tools (ADB)

- **Source**: Google Android SDK Platform-Tools
- **License**: Apache License 2.0 (see [src-tauri/resources/adb/NOTICE.txt](src-tauri/resources/adb/NOTICE.txt))
- **Bundled Files**: `src-tauri/resources/adb/adb.exe`, `AdbWinApi.dll`, `AdbWinUsbApi.dll`
