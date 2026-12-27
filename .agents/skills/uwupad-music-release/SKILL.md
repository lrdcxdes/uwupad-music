---
name: uwupad-music-release
description: >-
  Use this skill when building, signing, releasing, or auto-deploying updates
  for the UwUpad Music desktop app (`c:\Users\daniel\PycharmProjects\uwupad-music`),
  uploading release artifacts and `latest.json` to Cloudflare R2
  (`https://cdn.uwupad.me/apps/music/`), updating download links on `uwupad.me/music`,
  or tagging a GitHub release on `lrdcxdes/uwupad-music`.
---

# UwUpad Music Desktop — Build, R2 Upload & Release Playbook

## Paths & Endpoints

- **Desktop repo:** `c:\Users\daniel\PycharmProjects\uwupad-music`
- **Main website repo:** `c:\Users\daniel\PycharmProjects\uwupad`
- **GitHub releases repo:** `https://github.com/lrdcxdes/uwupad-music`
- **R2 bucket / prefix:** `uwupad` / `apps/music/`
- **Public CDN base:** `https://cdn.uwupad.me/apps/music/`
- **Primary updater manifest:** `https://cdn.uwupad.me/apps/music/latest.json`
- **Secondary updater manifest:** `https://github.com/lrdcxdes/uwupad-music/releases/latest/download/latest.json`
- **Tauri signing key (local):** `%USERPROFILE%\.tauri\uwupad-music.key` (NEVER commit!)

---

## 1. Bump Version

Update `"version"` in both:
1. `c:\Users\daniel\PycharmProjects\uwupad-music\src-tauri\Cargo.toml`
2. `c:\Users\daniel\PycharmProjects\uwupad-music\src-tauri\tauri.conf.json`

## 2. Run Tests (and Optional Live Discord RPC Smoke Test)

```powershell
cargo test --manifest-path "c:\Users\daniel\PycharmProjects\uwupad-music\src-tauri\Cargo.toml"

# Optional (requires Discord desktop running locally):
cargo test --manifest-path "c:\Users\daniel\PycharmProjects\uwupad-music\src-tauri\Cargo.toml" live_discord_rpc_smoke -- --ignored --nocapture
```

## 3. Build Signed Release + Updater Signature (Windows)

```powershell
Set-Location "c:\Users\daniel\PycharmProjects\uwupad-music"
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content -Raw "$env:USERPROFILE\.tauri\uwupad-music.key"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""

cargo tauri build --config '{"bundle":{"createUpdaterArtifacts":true}}'
```

Self-sign Windows executables (`.exe` + NSIS installer):

```powershell
powershell -ExecutionPolicy Bypass -File .\scripts\sign-self-signed.ps1
```

Outputs (for version `<VER>`):
- `src-tauri\target\release\bundle\nsis\UwUpad Music_<VER>_x64-setup.exe`
- `src-tauri\target\release\bundle\nsis\UwUpad Music_<VER>_x64-setup.exe.sig`
- `src-tauri\target\release\uwupad-music.exe`

## 4. Upload Artifacts & `latest.json` to Cloudflare R2

Upload to server temp dir, push to R2 via `/root/uwupad/venv/bin/python` (reusing credentials from `/root/uwupad/utils/sounds/r2.py`), delete temp dir, and verify `HTTP/2 200` on all 3 URLs:

```powershell
$ver = "1.0.1"
ssh uwupad "mkdir -p /tmp/uwupad_music_upload"
scp "src-tauri\target\release\bundle\nsis\UwUpad Music_${ver}_x64-setup.exe" "uwupad:/tmp/uwupad_music_upload/UwUpad-Music-${ver}-x64-setup.exe"
scp "src-tauri\target\release\bundle\nsis\UwUpad Music_${ver}_x64-setup.exe.sig" "uwupad:/tmp/uwupad_music_upload/UwUpad-Music-${ver}-x64-setup.exe.sig"
scp "src-tauri\target\release\uwupad-music.exe" "uwupad:/tmp/uwupad_music_upload/UwUpad-Music-${ver}-x64-portable.exe"
```

Run upload script with `boto3.client("s3", ...)`:
- `apps/music/UwUpad-Music-${ver}-x64-setup.exe` (`CacheControl="public, max-age=31536000, immutable"`)
- `apps/music/UwUpad-Music-${ver}-x64-portable.exe` (`CacheControl="public, max-age=31536000, immutable"`)
- `apps/music/latest.json` (`CacheControl="public, max-age=300"`, containing `version`, `notes`, `pub_date`, and `platforms["windows-x86_64"]` with `signature` + `url`)

Verify with `curl -sS -I https://cdn.uwupad.me/apps/music/UwUpad-Music-${ver}-x64-setup.exe`, portable `.exe`, and `latest.json`.

## 5. Update `uwupad.me/music` Download Links & Deploy

1. In `c:\Users\daniel\PycharmProjects\uwupad\static\music\js\ui\modal.js`, update `DESKTOP_APP_RELEASES` (`version`, `windowsInstaller`, `windowsPortable`, and any Linux/macOS URLs once built).
2. In `c:\Users\daniel\PycharmProjects\uwupad\html\music\index.html`, update the `.music-app-sidebar-badge` version label (e.g. `v1.0.1`).
3. Follow the `uwupad-deploy-rollback` skill: diff, backup to `/root/uwupad_backups/<YYYYMMDD>_music_app_<ver>/`, `scp` files, run `/root/uwupad/venv/bin/python -m pytest tests/test_music_seo.py -q`, restart `uwupad.service`, verify `active` + `200` on `http://127.0.0.1:8000/music/`, then commit and push `uwupad`.

## 6. Commit, Tag & Push to GitHub (Triggers Multi-OS CI)

```powershell
Set-Location "c:\Users\daniel\PycharmProjects\uwupad-music"
git add -A
git commit -m "chore(release): v<VER>"
git tag "v<VER>"
git push origin master --tags
```

GitHub Actions (`.github/workflows/release.yml`) automatically builds and publishes signed artifacts for:
- Windows (`.exe`)
- Linux (`.deb`, `.AppImage`)
- macOS (`.dmg` arm64 + x86_64)

Required GitHub Actions secrets in `lrdcxdes/uwupad-music`:
- `TAURI_SIGNING_PRIVATE_KEY` (contents of `%USERPROFILE%\.tauri\uwupad-music.key`)
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (empty string if generated without password)
