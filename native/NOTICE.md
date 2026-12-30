# Notices and Credits — Jinx Native (`native/`)

This directory holds the **Jinx Native PC Engine** (`jinx_native.dll`, `jinx-native.exe`, `jinx-pack.exe`, and the `jinx-native-*` / `jinx-archive` / `jinx-pack` crates), an isolated Windows Direct3D 12 native runtime built alongside Jinx Classic (`jinx.exe`).

## License Boundary (Classic vs. Native)

- **Jinx Classic (`apps/larp`, `crates/larp-*`, `jinx.exe`)** is free software licensed under the **GNU General Public License, version 3 or later (`GPL-3.0-or-later`)**.
- **Jinx Native (`native/apps/game`, `jinx_native.dll`, and combined native distributions)** links **TrueKeys** by FiveNine, which is licensed under **`GPL-3.0-only`**. Consequently, combined Jinx Native binaries (`jinx_native.dll` and native runtime packages) are licensed under the **GNU General Public License, version 3 only (`GPL-3.0-only`)**. See [`LICENSE`](LICENSE) and [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md).
- Individual workspace crates inside `native/crates/` and `native/shaders/` retain their stated licenses (`GPL-3.0-or-later` unless marked otherwise in their manifest or header).

## Excluded / Stripped Subsystems

To keep Jinx Native focused on single-player rendering, performance, and input parity with Jinx Classic, the following upstream Darner subsystems are **not** included or linked in `native/`:

- **Online / Multiplayer** (`darner-coop`, `darner-mp`, `darner-mp-relay`, and Menyoo DX12 multiplayer code/tables)
- **Trainer** (`worldsmith` by worldsmithh / WorldSmithTrainerVI and trainer weapon catalogues)
- **Achievements** (`Meritline` by SumoNoir / iamdopamine and achievement pause-hub UI)

Because none of those subsystems are present in this repository's `native/` workspace, their code and assets are intentionally omitted from the shipped credits below.

## Upstream Projects & Subsystems Retained

- **Hustler** by **CoinTosser** (`https://git.gtahub.st/skodar/CoinTosser`, `GPL-3.0-or-later`) — native Windows executable design (`jinx-native.exe pc-program` / `jinx_native.dll`), direct Direct3D 12 renderer, root-signature ABI planner (`jinx-native-shader` `emit/abi.rs`, `emit/lower/tables.rs`), and lean shader lowering passes (`emit/bitcode/opt/lean.rs`).
- **Darner** by **TrustNo1 & contributors** (`https://git.gtahub.st/TrustNo1/Darner`, commit `87efae05ddd92f58d4bc775ec840533999052207`, `GPL-3.0-or-later`) — native engine integration, `jinx-pack` / `jinx-archive` (`HUSTLER2` offline shader packs), 6 GB VRAM heap reclamation (`render/files_card.rs`, `render/host_cache.rs`, `render/space.rs`, `render/away.rs`), mirror Ray Reconstruction guide fix, Beer RR pack switching, Frame Warp integration, AMD/NVIDIA/Wine stability fixes, and `native/locales/` translations.
- **TrueKeys** by **FiveNine** (`https://github.com/FiveNine/truekeys`, version `0.6.2`, commit `4393c80`, **`GPL-3.0-only`**) — keyboard and mouse controls, key prompts, and mouse camera in `native/truekeys/` (including Darner keypad binding and glyph-frame patches by Badjo). Ships with button/key artwork by **Kenney** (`www.kenney.nl`, **CC0 1.0**) and flattened polygon outlines after **DejaVu Sans Bold** (**Bitstream Vera / DejaVu** license). See [`truekeys/THIRD-PARTY.md`](truekeys/THIRD-PARTY.md).
- **PengVIn** by the **PengVIn contributors** (`https://git.gtahub.st/Panzanella/PengVIn`, Radicle `rad:z2K8fticzSEZb5PF9YDFk2GHY3V3b`, commit `868b0c824a88fde6517187d9b02a0397a2e3ffbc`, 0.3.3 hotfix, `GPL-3.0-or-later`) — Fast Simulation (`engine/fast_sim/`), water order (`engine/water_order.rs`), and fog/water reflection filters (`render/smooth.rs`, `shaders/fog_even.hlsl`, `shaders/water_gather.hlsl`).
- **Vodka** by **skuza** (`https://git.gtahub.st/skuza/vodka` / `https://github.com/skuza-oss/vodka`, `GPL-3.0-or-later`) — Frame Warp (adapted from `tomk134/vodka-fw`, `GPL-3.0-or-later`, and `chasmlol/reflex2-framewarp-reshade`, MIT), DLSS 5 neural HDR10 bridge, ray-traced local shadow fixes, shader translator speedups, AMD ray-query/branch/view-index guards, DualSense haptics/triggers/speaker/touchpad parity (by twinsticks, building on `Chris346logo/dualsense-ps5-parity` 1.3), XeSS frame generation call flow (from `jaxe-gpu`), FSR frame generation HDR10 metadata, frame pacing ideas, script guards, first-person prompt, and reflection tile fixes.
- **LarpCity & Original `larp` Base** — original `larp` source by **CNF** (commit `1c2a608`, `GPL-3.0-or-later`) and **LarpCity** (`https://github.com/larpcity/larp`, commit `0fb659f67`, `GPL-3.0-or-later`), including earlier community forks credited upstream (VIctory and forks, VI-Patch, funk-larp, Tequila, Visix, DropItLikeItsHot, larp-more-better).
- **Raw Reflections (Beer RR) & Steady Indirect Light** — Beer (`larp-more-better` v0.8.1 / Vodka, `GPL-3.0-or-later`) for `rr_raw` (`jinx-native-shader` `emit/lower/raw_rays.rs`, `jinx-pack`, `render/rr/light.rs`, `rr_light.hlsl`) and `steady_light` (`shaders/replace/gi_steady.hlsli`); **ntsthay** for raw-reflection light sampling (`emit/lower/raw_light.rs`).
- **LarpSandwich Native** by **MochaMishu** (`https://git.gtahub.st/MochaMishu/LarpSandwich_Native`, `GPL-3.0-or-later`) — DLSS hair strand preservation (`emit/strands.rs`, `render/hair.rs`) and hair in sun shadows (`engine/hair_shadow.rs`).
- **Mandy** (`https://git.gtahub.st/Mandy/Mandy`, commits `9ed213056` and `afa6250e3` by OreoFR, `GPL-3.0-or-later`) — group-memory idle-lane shader list and particle dispatch guard (`render/groups.rs`).
- **Coroq** (`https://git.gtahub.st/InternalEXE/coroq`, commit `7ee90311`, `GPL-3.0-or-later`) — DLSS 5 light brightness retention (`shaders/neural.hlsl`), phone photos layout (`player/photos.rs`), and 5.1 back-channel mapping (`jinx-native-sound/src/backs.rs`, originally from VIctory-Bogdy `a23ad57`).
- **Water & Lighting Replacements** — GCSC666 / funk-larp (GIMZZY) water transmission safeguards, Elijah-J water lamp tiles, pixzl & VictorGabb car-outline fix, LooN foliage indirect light, Zedjones / fromthemoonx / hodenbaer local shadow fixes, kelvaroq >4096 px sunlight tiles, iws322112 / lanjak / lucasreis1 / m0rsec AMD face rig fix, and recompdev/Tequila colored-caster sun shadow optimization.
- **Input & Haptics Contributors** — **ImpulseTriggersVI** by okone1995 (`GPL-3.0`), **XboxRumble-gun-triggers** by gravel-owl / **LMB-Xbox-trigger-vibration** by SkullboyNL (`GPL-3.0-or-later`), **Fidelity** by 808squigg (`GPL-3.0`), and **Steam Controller 2026** support in `jinx-native-grips` / `jinx-native-input` (SMT's Darner patch, `GPL-3.0-or-later`).
- **Ultrawide Interface & Map Cursor** — interface bounds (`engine/wide_interface.rs`) and map cursor (`engine/map_cursor.rs`) informed by outcome's VI-Ultrawide (map fix MIT license, Copyright (c) 2026 PicaroDL).
- **Localisation** — Brazilian Portuguese wording (`native/locales/pt-BR.json`) largely by StonecatCollie; remaining translations from Darner `87efae0`.

## Protocol References

No proprietary or incompatible code was copied from these references; implementations follow documented protocol or API descriptions:

- **DualSense haptics over Bluetooth** — SAxense by Sdore (`https://apps.sdore.me/SAxense`, MPL-2.0) and `vingt-2/dualsense-companion` (MIT) for Bluetooth audio report layout.
- **Adaptive Speed Limiter** — StuartVoid's DualSense PS5 Compatibility v1.3.0 / Chris346logo's DualSense PS5 Parity 1.3 (`GPL-3.0-or-later`).
- **Steam Controller 2026** — report formats documented by `iczero/steam-controller-stuff` (MIT) and SDL (zlib).
- **NVIDIA Reflex Frame Warp** — NGX feature ID, parameter names, and camera ordering documented by `chasmlol/reflex2-framewarp-reshade` (MIT, Copyright (c) 2026 chasmlol).
- **Intel XeSS Frame Generation** — API call sequence from Vodka's `xefg.rs` / MrEikka's `jaxe` (`GPL-3.0`).

## Third-Party Libraries & External SDKs

Bundled source libraries and Cargo dependencies are listed with full license texts in [`THIRD-PARTY-NOTICES.md`](THIRD-PARTY-NOTICES.md):

- **libdeflate 1.27** (`MIT`) — `native/third-party/libdeflate-1.27/`
- **Opus 1.5.2** (`BSD-3-Clause`) — `native/third-party/opus-1.5.2/` and `opus-pure`
- **fast-bcpack 0.2.0** (`MIT OR Apache-2.0`) — `jinx-native-formats`
- **NVIDIA Image Scaling SDK 1.0.3** (`MIT`) — `native/crates/jinx-native-pc/shaders/nis/`
- **mimalloc** (`MIT`), **iced-x86** (`MIT`), **zlib-rs** (`Zlib`)

Redistributable runtime SDK binaries (**D3D12 Agility SDK**, **NVIDIA DLSS / Streamline**, **AMD FidelityFX FSR**, **Intel XeSS**, **SDL3**, and user-supplied `nvngx_latewarp.dll`) are **not** stored in this repository and remain under their respective vendors' licenses.

No game executables, shaders, textures, keys, or other copyrighted title assets are stored in this repository.
