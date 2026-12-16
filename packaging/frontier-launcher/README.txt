larp-more-better v0.4.2 (Wave 4 Bugfixes #2-#20, #24, #27, #34 + Audio & AMD Hardening + VISE 0.3.1, Universal)
=================================================================================================================

Overview
--------
Universal Windows package (v0.4.2) combining the Wave 4 engine
(x86-64-v3 + AMD Zen 5 auto-select PGO builds, engine commit ba57a1d),
integrated runtime/shader/audio/AMD/input/launcher fixes (#2-#20, #24, #27,
#34, native FG pacing/VSync, Skodar startup init, Bink TV playback, and
DLSS-RR denoiser hardening), VISE 0.3.1, and the clean 101-shader
upstream/Frontier replacement set (zero hand-written performance overrides).

Up-to-Date NVIDIA Drivers Required
----------------------------------
If you use an NVIDIA GPU, you must have up-to-date NVIDIA drivers installed
before running this build. Outdated drivers can cause crashes, DLSS / Frame
Generation errors or visual artifacts.

Driver and memory checks
------------------------
Driver & XMP/EXPO check defaults to on in the Windows launcher's
Diagnostics options. If your driver is outdated it will warn you but will
still allow you to play the game. Turning this check off can be done via
options.ini with system_checks = off.

- NVIDIA                    Driver below 572.00 or over 180 days old
- AMD / Intel discrete GPU  Driver over 180 days old
- Desktop DIMM or SODIMM    Configured speed below the reported rating
- Desktop DIMM              DDR5 at 4800 MT/s or less, DDR4 at 2400 or less
- logs\system.log           RAM speed in MT/s (BIOS profile unknown)

v0.4.2 defaults for open-world frame pacing and RT memory
-------------------------------------------------------
larp-more-better v0.4.2 has a few default changes to how things work when
launching the game. It enables ordered RT BLAS auto-compaction and coherent
transient descriptor table memoization. These should reduce the amount of
VRAM used, as well as CPU usage and improve frame pacing.

The shader cache can be kept if upgrading from v0.4.0 or v0.4.1.
There are two defaults that can be turned off either through environment
variables or an `env.ini` file.
- `LARP_RT_OWN_COMPACTION=0` would turn off the auto-compaction.
- `LARP_TABLE_MEMO=0` would turn off the memoization.

v0.4.1 Hotfix Changes
---------------------
- Restored `Default` and `XSX` (`series-x.cmd`) presets to DLSS `quality` +
  Preset `K` (`launcher.dlss_preset = k`, `upscaler_mode = quality`) to
  eliminate foliage/hair temporal boiling on the Series X profile.
- Updated `Series S` (`series-s.cmd`) to DLSS Preset `K` while keeping
  `upscaler_mode = balanced` for 8 GB VRAM safety, and updated default
  `options.ini` to `dlss_preset = k`.
- Updated `THIRD-PARTY.txt` attributions and corresponding source metadata.
- Engine binaries (`bin\larp.exe`, `bin\larp-znver5.exe`) and `High End PC`
  preset visuals are unchanged from v0.4.0 (`ba57a1d`).

Quick Start
-----------
1. Run `launcher.cmd`, select your game folder (`game_scarlett_master.exe`) on
   the Setup tab, pick a profile (`High End PC`, `PS5 Pro`, `XSX`, `Series S`,
   or `Low-End (6 GB)`), and click Play.
2. Or double-click a 1-click profile launcher (all profiles share `data\`):
   - `high-end-pc.cmd` — 16-32 GB GPUs (Series X, 4K, Ultra+ LODs/textures,
     DLSS Ray Reconstruction Balanced with filtered RT denoiser, default RR
     preset/world-height shadows/TAA/gamma, stock RT denoiser stability,
     12 GB streaming pool).
   - `ps5-pro.cmd`     — 12-16 GB+ GPUs (Series X profile, 1440p, community
     PS5 Pro preset after Feroz: Ultra BVH + High GI/reflections/RT shadows +
     High/Medium raster, DLSS Ray Reconstruction Balanced with filtered RT
     denoiser, ~10 GB VRAM).
   - `series-x.cmd`    — 12-16 GB+ GPUs (Series X retail LODs/graphics, 1440p
     default, DLSS Quality with Preset K, sharpening off, Experimental RT off,
     Streamline FG, 12 GB pool).
   - `series-s.cmd`    — 8-12 GB GPUs / max FPS (Series S profile, 1440p,
     default stream budget and kept-texture policy, automatic VRAM paging,
     DLSS Balanced with Preset K, 12 GB pool OFF, Streamline FG).

Included Fixes (#2-#20, #24, #27, #34, Audio, AMD/Zen 4, Skodar & Visuals)
--------------------------------------------------------------------------
- Audio & 6-core CPU safety (#2, #3): decoded-ahead XMA PCM buffer
  (`LARP_AUDIO_BUFFER_MS=60`) with immediate non-blocking ring refill,
  300 ms dry-voice overlap hold (`LARP_XMA_HOLD_MS=300`), optional WASAPI
  shared-mode device buffer floor (`audio_buffer` -> `LARP_AUDIO_DEVICE_MS`),
  MMCSS Pro Audio scheduling (`audio_priority`), and automatic subrender
  worker scaling (`<=12` logical threads -> 5, `13-15` -> 6, `>=16` -> 8).
- AMD RX 7000 & Zen 4 CPU guard (#20): AMD world-entry `LARP_NO_LIVE_QUADS`
  for the three hang pixel shaders, globally coherent `LARP_BVH_FENCES`
  atomic UAV ordering for spilled BVH builders on AMD, NVIDIA-only Streamline
  interposer gating, full `LARP_AMD_LEAVE_OUT` list support, and fail-fast
  CPUID/XGETBV ISA verification in `larp.exe` / `larp-znver5.exe` (prevents
  Zen 4 `0xC000001D` mid-run crashes without fragile CPU name allowlists).
- Mods & Kerosene (#6): delay-loaded XInput with post-TLS deferred loading
  for ViceHook/Kerosene (both `mods\` and beside-exe `bin\` layouts) and VISE.
- VRAM, DISCARD & textures (#3, #8, #11): pooled and non-pooled alias-pool
  DISCARD zeroing (`LARP_DISCARD_ZERO=auto`) including typeless render-target
  formats and next-frame retry after memory pressure, replaced alias-pool
  reclamation, <16 GiB share-by-need budgeting, Series S default stream budget,
  mip eviction floor fix, 1 Hz trim hygiene, D3D12 texture dimension/slice
  limits, and epoch-scoped `read_late` upload reservations.
- Shaders, RT & tone mapping (#4, #5, #7, #27): 53-pass per-hash sound
  legacy-multiply lowering (`SOUND_LEGACY_MULS`, including shadow mask,
  shadow denoiser, RT spatial/temporal filter, bloom, alpha-transmission, and
  screen-probe passes), bitwise abs/neg and exact
  `v_cvt_rpi_i32_f32` / `image_get_lod` fixes, group-wide `any_live` +
  `RWBuffer<uint>` padded-row fixes in the shipped 16x16 raster shadow tile
  classifiers (`eae3498e6553afa8`, `b8f3f7979d6bbc50`; RT sibling sources
  `67353810417f6c19`, `4e9b58cc637d9272` updated in source as well), FP16
  pixel-input interpolation fix in `io.rs` (reverts false-positive
  `nointerpolation` / `attributeAtVertex.f16` promotions back to hardware
  `linear` `loadInput.f16`, fixing corrupted G-buffer normals on cloth
  banners, vehicle liveries, decals, and PTFX), GPU-owned CBV read guard in
  `rrhit`, NIS linear-HDR NaN/Inf guards, SDR/HDR composite bloom + decal
  clamps, and `rr_rt_blend = auto` defaulting to filtered RT denoising.
- Frame generation, Skodar, TVs & presets (#9, #10, #15, #24, #34): fixed
  `frame_generator = skodar` startup init order (applies before upscaler/
  sampler state, no `LARP_TEXTURE_BIAS = 0` workaround needed) with F10
  restart metadata; restricted `movies = once` to startup logos/intro only
  and filled skipped Bink YUV planes with neutral broadcast black (`16,128,128`)
  to fix bright-green in-world TVs (#34); High End PC `rt_ultra = off`,
  `rr_rt_blend = off`, `rr_preset = default`, `world_height_shadow_quality =
  default`, `taa = default`, default gamma; Default/XSX DLSS Quality +
  Preset K, Series S DLSS Balanced + Preset K, Default/XSX/Series S
  `rt_ultra = off` (keeps stock RT denoiser stability and always-on Q3
  NaN/double-free guards), Default/XSX sharpening off and Experimental RT
  off; startup saved frame cap (editable in F10); native FG slot reservation
  + explicit VSync; and RTX 40 Ada DLSS-G preload + MFG wiring.
- DualSense, map cursor, launcher & locale (#13, #14, #16-#19): native Sony
  PlayStation HID alongside SDL, adaptive trigger strength scaling, +20 dB
  default DualSense haptics gain, duplicate Windows map cursor suppression,
  launcher GUI startup fixes, pre-set `LARP_FLM3` env respect, and
  Turkish-locale ASCII-safe `env.ini` / options parsing.

Recommended Presets by GPU VRAM & System RAM
--------------------------------------------
| Preset          | Target VRAM | Target RAM  | Resolution | Frame Cap / FG | Upscaler Mode |
|-----------------|-------------|-------------|------------|----------------|---------------|
| Low-End (6 GB)  | <= 6.5 GB   | 8-16 GB     | 1920x1080  | 30 fps / off   | Performance   |
| Series S        | 6.5-8.5 GB  | 16 GB       | 2560x1440  | Unlimited / 2x | Balanced      |
| Default / XSX   | 10-16 GB+   | 16-32 GB+   | 2560x1440  | 60 fps / 2x    | Quality       |
| PS5 Pro         | 12-16 GB+   | 16-32 GB+   | 2560x1440  | 60 fps / 2x    | RR Balanced   |
| High End PC     | 16-24 GB+   | 32 GB+      | 3840x2160  | 60 fps / 2x    | RR Balanced   |

- Fresh first-run launch (no existing `settings.ini`, `options.ini`, or saved
  profile) automatically picks `Low-End (6 GB)` at <= 6.5 GB VRAM and
  `Series S` at <= 8.5 GB VRAM, persisting the selection across subsequent runs
  without overwriting existing customized settings or GUI choices.
- Systems with <= 16 GB RAM automatically set `MIMALLOC_PURGE_DELAY=10`, and
  startup checks warn in `logs\system.log` when the Windows page file is
  missing (< 1 GB) or total commit limit is low (< 28 GB on <= 16 GB RAM, or
  < 24 GB overall).

CPU Auto-Select & VISE 0.3.1
----------------------------
- `bin\launch.ps1` automatically selects `bin\larp-znver5.exe` on AMD Zen 5
  CPUs (Ryzen 9000 / AI 300 / EPYC 9005), `bin\larp-alderlake.exe` (when
  bundled) on Intel 12th Gen+ / Core Ultra hybrid CPUs (AVX-VNNI + GFNI + VAES
  + VPCLMULQDQ), and universal `bin\larp.exe` (`x86-64-v3`) everywhere else.
  Set `LARP_CPU_VARIANT=znver5`, `alderlake`, or `x86-64-v3` in `env.ini` to
  force a specific binary.
- VISE 0.3.1 (`bin\mods\vise_loader.dll` + `bin\vise\`) is enabled by
  default; press `F4` or `Insert` in-game to open the menu. Disable with
  `vise = off` in `options.ini` or `LARP_VISE = 0` in `env.ini`.

Clean Shader Set & Cache Isolation
----------------------------------
- `bin\shader-replace\` ships only the 101 source-compiled upstream/Frontier
  and #4602 bugfix shaders (no hand-written performance shader packs).
- Shader cache folder (shared format since v0.4.0)
  `cache-w4-bugfixes-2to19-w7-w10\`
- Native HDR is opt-in via the Display tab (`hdr = on`); auto-updates are
  disabled; custom switches can be added as `LARP_KEY=VALUE` in `env.ini`.
