# Notices and Credits — Jinx

This repository contains two side-by-side Windows Direct3D 12 runtimes plus the Tauri v2 desktop launcher:

## Licensing Summary

| Component | Path | License |
| --- | --- | --- |
| **Jinx Classic** (`jinx.exe`) | `apps/larp/`, `crates/larp-*/`, `shaders/` | **GPL-3.0-or-later** ([`LICENSE`](LICENSE)) |
| **Jinx Launcher** (`jinx-launcher.exe`) | `launcher/` | **GPL-3.0-or-later** ([`LICENSE`](LICENSE)) |
| **Jinx Native** (`jinx_native.dll` and native runtime distributions) | `native/` | **GPL-3.0-only** ([`native/LICENSE`](native/LICENSE), due to linked **TrueKeys**) |

## Jinx Classic Attribution

- Built on **`larp-more-better`** (upstream commit `09feacdc11b6d36702fc414a8f4ec00280c3ba21`, `GPL-3.0-or-later`) and the original **`larp`** Direct3D 12 translation foundation (`GPL-3.0-or-later`).
- Built-in varied weather engine (`crates/larp-weather/`) ported from **Beer 0.13.0** (`GPL-3.0-or-later`).
- Bundled third-party sources in `third-party/` retain their respective licenses (`libdeflate-1.27` MIT).

## Jinx Native Attribution

Full credits, excluded-subsystem list, protocol references, and third-party license texts for the isolated `native/` workspace live in:

- [`native/NOTICE.md`](native/NOTICE.md)
- [`native/THIRD-PARTY-NOTICES.md`](native/THIRD-PARTY-NOTICES.md)
- [`native/truekeys/THIRD-PARTY.md`](native/truekeys/THIRD-PARTY.md)

Key upstream sources retained in `native/`:

- **Hustler** by **CoinTosser** (`https://git.gtahub.st/skodar/CoinTosser`, `GPL-3.0-or-later`)
- **Darner** by **TrustNo1 & contributors** (`https://git.gtahub.st/TrustNo1/Darner`, commit `87efae05ddd92f58d4bc775ec840533999052207`, `GPL-3.0-or-later`)
- **TrueKeys** by **FiveNine** (`https://github.com/FiveNine/truekeys`, **`GPL-3.0-only`**) with **Kenney** icons (`CC0 1.0`) and **DejaVu Sans Bold** outlines (`Bitstream Vera / DejaVu`)
- **PengVIn** (`https://git.gtahub.st/Panzanella/PengVIn`, commit `868b0c8`, `GPL-3.0-or-later`)
- **Vodka** (`https://git.gtahub.st/skuza/vodka`, `GPL-3.0-or-later`), **LarpCity** (`https://github.com/larpcity/larp`, `GPL-3.0-or-later`), **libdeflate-1.27** (`MIT`), **Opus 1.5.2** (`BSD-3-Clause`), **fast-bcpack** (`MIT OR Apache-2.0`), and **NVIDIA Image Scaling SDK 1.0.3** (`MIT`)

Note: Upstream Darner multiplayer (`darner-coop` / `darner-mp` / `darner-mp-relay` / Menyoo DX12), trainer (`worldsmith`), and achievements (`Meritline`) subsystems are **excluded** from `native/` and are not shipped.

No game executables, assets, keys, or proprietary vendor SDK binaries are stored in this repository.
