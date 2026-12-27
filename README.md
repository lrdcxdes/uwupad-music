# UwUpad Music Desktop

Lightweight standalone desktop client for [UwUpad Music](https://uwupad.me/music) built with **Rust + Tauri v2**.

## Features

- **Strict URL allowlist**: allows only `uwupad.me/music*`, auth routes (`/login`, `/register`, `/logout`, `/auth/*`), Discord OAuth, and Turnstile/hCaptcha challenges. Other `uwupad.me` pages redirect back to `/music`; external links open in the default browser.
- **Discord Rich Presence** (`1448282290965970975`): uses `ActivityType::Listening` with live progress bar scaled to `playbackRate` (Nightcore / Slowed+Reverb), pause state (`Paused • <Artist>`) with timestamps removed, cover art fallback (`uwupad_logo`), `"Listen on UwUpad"` button, idle clear, and background auto-reconnect.
- **System tray & single instance**: close button minimizes to tray so playback continues; tray menu provides `Show / Hide`, `Check for Updates`, and `Quit`.
- **Auto-updater**: checks on startup (non-blocking) and manually from the tray menu via `tauri-plugin-updater`.

## Build Locally

Prerequisites: Rust (`cargo`), `tauri-cli` v2 (`cargo install tauri-cli --version "^2" --locked`), and WebView2 Runtime on Windows.

```powershell
# Run unit tests
cargo test --manifest-path src-tauri/Cargo.toml

# Build release binary + NSIS installer
cargo tauri build
```

Outputs:
- Executable: `src-tauri/target/release/uwupad-music.exe`
- NSIS Installer: `src-tauri/target/release/bundle/nsis/UwUpad Music_1.0.0_x64-setup.exe`

## Local Self-Signed Code Signing (Windows)

```powershell
# Sign built executable and NSIS installer (creates local cert if missing)
powershell -ExecutionPolicy Bypass -File .\scripts\sign-self-signed.ps1

# Optional: also trust the self-signed cert in CurrentUser\Root so Windows shows Status: Valid
powershell -ExecutionPolicy Bypass -File .\scripts\sign-self-signed.ps1 -TrustCert
```

## Updater Keypair Setup

1. Generate a signing keypair:
   ```powershell
   # PowerShell
   cargo tauri signer generate -w "$HOME\.tauri\uwupad-music.key"
   ```
   ```cmd
   :: Command Prompt (cmd.exe)
   cargo tauri signer generate -w "%USERPROFILE%\.tauri\uwupad-music.key"
   ```
2. Copy the generated **public key** into `src-tauri/tauri.conf.json` under `plugins.updater.pubkey`.
3. Update `plugins.updater.endpoints` to your GitHub repository's `latest.json` URL (or custom HTTPS endpoint).
4. Add repository secrets in GitHub:
   - `TAURI_SIGNING_PRIVATE_KEY` (contents of `uwupad-music.key`)
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (the password you set when generating the key)
5. Push a tag like `v1.0.0` to trigger `.github/workflows/release.yml`, which builds signed updater artifacts and `latest.json` for Windows, macOS, and Linux.
