---
name: uwupad-music-release
description: >-
  Use this skill when building, tagging, or releasing updates for the
  UwUpad Music desktop app (`c:\Users\daniel\PycharmProjects\uwupad-music`)
  via GitHub Releases (`lrdcxdes/uwupad-music`), updating download links on
  `uwupad.me/music`, or testing Discord RPC.
---

# UwUpad Music Desktop — GitHub Releases Playbook

## Paths & Endpoints

- **Desktop repo:** `c:\Users\daniel\PycharmProjects\uwupad-music`
- **Main website repo:** `c:\Users\daniel\PycharmProjects\uwupad`
- **GitHub releases repo:** `https://github.com/lrdcxdes/uwupad-music`
- **Updater manifest:** `https://github.com/lrdcxdes/uwupad-music/releases/latest/download/latest.json`
- **Public distribution policy:** host binaries **only** on GitHub Releases (do **not** upload `.exe` files to `cdn.uwupad.me` / Cloudflare R2 and do **not** use self-signed Authenticode certs on public builds, to protect `uwupad.me` domain reputation and avoid extra AV heuristics).
- **Tauri updater signing key (local):** `%USERPROFILE%\.tauri\uwupad-music.key` (stored in GitHub Actions secrets `TAURI_SIGNING_PRIVATE_KEY` & `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`; NEVER commit).

---

## 1. Bump Version

Update `"version"` in both:
1. `c:\Users\daniel\PycharmProjects\uwupad-music\src-tauri\Cargo.toml`
2. `c:\Users\daniel\PycharmProjects\uwupad-music\src-tauri\tauri.conf.json`

## 2. Run Tests

```powershell
cargo test --manifest-path "c:\Users\daniel\PycharmProjects\uwupad-music\src-tauri\Cargo.toml"

# Optional (requires Discord desktop running locally):
cargo test --manifest-path "c:\Users\daniel\PycharmProjects\uwupad-music\src-tauri\Cargo.toml" live_discord_rpc_smoke -- --ignored --nocapture
```

## 3. Commit, Tag & Push to GitHub (Triggers Multi-OS CI)

```powershell
Set-Location "c:\Users\daniel\PycharmProjects\uwupad-music"
git add -A
git commit -m "chore(release): v<VER>"
git tag "v<VER>"
git push origin master --tags
```

GitHub Actions (`.github/workflows/release.yml`) automatically builds and publishes signed updater artifacts + `latest.json` for:
- Windows (`.exe` NSIS installer)
- Linux (`.deb`, `.AppImage`)
- macOS (`.dmg` arm64 + x86_64)

## 4. Verify Release

```powershell
Invoke-RestMethod "https://api.github.com/repos/lrdcxdes/uwupad-music/actions/runs?per_page=3" |
  Select-Object -ExpandProperty workflow_runs |
  Select-Object id, status, conclusion, head_branch, html_url

Invoke-RestMethod "https://api.github.com/repos/lrdcxdes/uwupad-music/releases/latest" |
  Select-Object tag_name, html_url, @{N='assets';E={($_.assets | ForEach-Object {$_.name}) -join ', '}}
```

The download modal on `https://uwupad.me/music` automatically fetches `releases/latest` from GitHub API, so no website redeploy is needed for routine app releases!
