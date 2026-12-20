# Setup, Quick Start & Save Migration Guide

> **Important:** This repository contains **only** the open-source `jinx.exe` runtime and **Jinx Launcher** (`GPL-3.0-or-later`). It contains **no** game files, assets, or proprietary SDK DLLs.

---

## 1. Prerequisites & Runtime Layout

To run the game, you need **two things**:
1. **Your unpacked game folder** containing `game_scarlett_master.exe`, the `.rpf` archives (`appdata0.rpf`, `common.rpf`, `levels.rpf`, etc.), and `data\ttdb\graphics\ttdb_graphics.ttpf`.
2. **A Jinx runtime folder** (e.g. `C:\Games\Jinx\runtime\`) containing `bin\jinx.exe`, `bin\SDL3.dll`, `bin\shader-replace\`, and your optional upscaler/frame-gen DLLs (`bin\dlss\`, `bin\fsr\`, `bin\streamline\`, `bin\D3D12\`).

Expected runtime folder layout:
```text
runtime\
├── data\
│   └── 7952987A\
│       ├── settings.ini     (synced two-way with Jinx Launcher & in-game F10 menu)
│       ├── saves\           (Xbox save container)
│       └── storage\         (Xbox profile/storage container)
├── cache\                   (compiled shaders & per-driver pipeline blobs; safe to delete)
├── logs\                    (play.log, play-1.log, ...)
├── mods\                    (optional — .dll / .asi mods)
└── bin\
    ├── jinx.exe
    ├── SDL3.dll
    ├── D3D12\               (Agility SDK 1.620+)
    ├── dlss\                (optional — nvngx_dlss.dll, nvngx_dlssd.dll)
    ├── fsr\                 (optional — AMD FidelityFX FSR DLLs)
    ├── streamline\          (optional — sl.interposer.dll, sl.common.dll, sl.dlss_g.dll, sl.reflex.dll, sl.pcl.dll)
    └── shader-replace\      (compiled HLSL shader replacements)
```

---

## 2. Quick Start With Jinx Launcher (Recommended)

1. Open **Jinx Launcher** (`jinx-launcher.exe`).
2. In **Settings / Configure**, select your **Game Folder** (containing `game_scarlett_master.exe`) and **Runtime Folder** (containing `bin\jinx.exe`).
3. Check the **System Health & DLL Installers** card:
   - Apply the **NVIDIA Shader Heap Fix** once as Administrator (NVIDIA GPUs only — avoids `0x887A0005` Device Removed after loading).
   - Verify your upscaler (`dlss\`, `fsr\`) and optional `streamline\` DLLs are detected.
4. Pick a **Console & Graphics Preset** (`Series S`, `Series X`, or `PS5 Pro`) and your input/prompt mode (`KB+M`, `Xbox`, or `PlayStation`). Every setting stays synced two-way with the in-game **`F10`** menu (`settings.ini`).
5. Use **Library → Smart Save Finder** (or the active save pill on the **Play** tab) to automatically detect and select your newest/most-progressed extracted save folder.
6. Click **Play** and wait for first-run shader compilation to reach `100%` (input is intentionally held until `pipelines: every queued one is made, the title gets its input`, followed by the Press Start / Enter idle screen).

> **Prefer standalone `.bat` / CLI launchers?** See [`docs/launchers/README.md`](launchers/README.md) for pure-ASCII `.bat` templates, or run `jinx.exe nv-profile --mb 2048` (`--mb 1024` on 6–10 GB cards) from an elevated PowerShell prompt.

---

## 3. Recommended Settings by GPU VRAM

Jinx's built-in 6 GB VRAM budgeting (lazy depth twins, `2 MiB` / `16 MiB` / `256 KiB` heap granularity, `48 MiB` ReBAR upload pool, dynamic kept-mip ceiling, and undispatched compute PSO skip) allows even 6 GB laptops to run the **Series X** preset cleanly without lowering texture detail.

| GPU VRAM | Recommended Console Profile | Recommended Settings (`Jinx Launcher` / `F10`) | Notes |
|---|---|---|---|
| **16–32 GB** (RTX 4080/4090/5070 Ti/5080/5090, RX 7900/9070 XT) | **Series X / PS5 Pro** | DLSS/FSR Quality, DLSS-RR Optional, Frame Gen 2x–4x, Reflex On | Leave `stream_budget = default` |
| **12 GB** (RTX 3060 12GB, 4070, 5070, RX 6700 XT / 9060 XT) | **Series X** | DLSS/FSR Quality or Balanced, Frame Gen 2x, Reflex On | Auto stream budget works out of the box |
| **8–10 GB** (RTX 3070, 3080 10GB, 4060 / 4060 Ti 8GB) | **Series X** or **Series S** | DLSS Balanced or Quality, Frame Gen 2x, Reflex On | Auto stream budget (`~2,880 MB` cap on tight budgets) |
| **6 GB** (RTX 2060, 3060 Laptop, 4050 Laptop) | **Series X** *(FG off)* or **Series S** *(with FG 2x)* | **Series X:** 1080p DLSS Balanced/Performance, **FG OFF**, Texture Bias `0` (`~4.8 GB` steady VRAM). **With DLSS-RR + FG 2x:** use **Series S** or **DLSS Performance** (`960×544`) to absorb Streamline's `~250–350 MB` VRAM overhead. | Close heavy background apps on 16 GB RAM laptops; leave `LARP_VRAM_AUDIT` **off** during normal play. |

### Laptop / Dual-GPU Selection
`jinx.exe` automatically prefers high-performance hardware D3D12 adapters supporting Enhanced Barriers. If Windows still routes `jinx.exe` to an integrated GPU, add `runtime\bin\jinx.exe` under **Windows Settings → System → Display → Graphics** and set it to **High Performance**.

---

## 4. Pipeline Cache, Driver Updates & Diagnostics

- **Per-driver pipeline cache scoping:** Native Windows pipeline blobs are automatically scoped by adapter, driver version, and PIX mode (`cache\pipelines\blobs-windows-v1-<adapter>-<driver>-plain`). Old driver folders can be deleted safely to reclaim disk space.
- **Move pipeline cache to another drive:** Set `LARP_PIPELINE_CACHE_DIR=D:\jinx-pipelines` or `pipeline_cache_dir = D:\jinx-pipelines` in `settings.ini`.
- **Deleting `cache\` never touches saves** — saves always live in `data\7952987A\`.
- **VRAM profiling (`LARP_VRAM_AUDIT=1`):** Enable temporarily in **Jinx Launcher → Configure → Advanced CPU & Runtime Flags** when capturing VRAM breakdown logs; turn it back **off** for everyday play so its 30-second lock walks do not cause periodic `~350 ms` blips.

---

## 5. Migrating Game Saves (Darner / VIctory / FoxHound ↔ Jinx)

You can either use **Jinx Launcher → Library → Smart Save Finder** to detect and activate extracted save folders automatically, or copy saves manually:

1. **Close the game completely.**
2. Locate your source save directory (e.g. `%LOCALAPPDATA%\darner\data\7952987A\` or `%LOCALAPPDATA%\victory\data\7952987A\`).
3. Copy **both** the **`saves`** folder and the **`storage`** folder into **`runtime\data\7952987A\`**:
   - `runtime\data\7952987A\saves\`
   - `runtime\data\7952987A\storage\`

> [!IMPORTANT]
> Always copy **both** `saves` and `storage` together at the exact `7952987A\` level (never nested as `7952987A\7952987A\saves`), and keep a backup before switching profiles.
