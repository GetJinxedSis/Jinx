# Jinx Releases

Jinx publishes tagged Windows x64 builds on [GitHub Releases](https://github.com/GetJinxedSis/Jinx/releases) and mirrors them on [git.gtahub.st](https://git.gtahub.st/GetJinxedSis/Jinx/releases).

## Versioning

Jinx uses semantic versioning (`v0.1.0`, `v0.2.0`, etc.) independent of upstream [`larp-more-better`](https://git.gtahub.st/larp-more-better/larp-more-better) version numbers. Each release note states the exact upstream baseline commit it is built on.

## Release Assets

Releases provide:

- **`jinx-vX.Y.Z-windows-x64.exe`** — Thin LTO (`--release`) Windows x64 runtime binary built with Windows SDK `dxc.exe`.
- **`jinx-launcher-vX.Y.Z-windows-x64.exe`** *(when bundled)* — Native Tauri v2 desktop launcher (`launcher/`).
- **`SHA256SUMS.txt`** — SHA-256 checksums for verifying binary integrity.

> **No game files or proprietary SDKs are included.** You must supply your own legally obtained copy of `game_scarlett_master.exe` and runtime support files (`D3D12`, `shader-replace`, upscaler/Streamline DLLs).

## Verifying a Download

In PowerShell:

```powershell
Get-FileHash .\jinx-v0.2.0-windows-x64.exe -Algorithm SHA256
```

Compare the output hash against `SHA256SUMS.txt` from the release page.

## Building From Source

Every release is built directly from the tagged commit under **GPL-3.0-or-later**:

```powershell
# Runtime binary (Thin LTO + blob invariant test)
.\scripts\build-deploy.ps1 -RunTests

# Desktop launcher (optional)
cd launcher
npm install
npm run tauri build
```

See [`README.md`](../README.md) and [`AGENTS.md`](../AGENTS.md) for toolchain requirements and build invariants.
