# Third-Party Notices — Jinx Native (`native/`)

This document reproduces copyright and license notices for third-party source libraries, shaders, and assets included in or directly linked by `native/`.

---

## TrueKeys (`native/truekeys/`, `GPL-3.0-only`)

TrueKeys by **FiveNine** (`https://github.com/FiveNine/truekeys`, v0.6.2, commit `4393c80`) is licensed under the **GNU General Public License, version 3 only (`GPL-3.0-only`)**. Linking TrueKeys into `jinx_native.dll` places combined Jinx Native binaries under **`GPL-3.0-only`**.

Third-party content bundled within `native/truekeys/` is documented verbatim in [`truekeys/THIRD-PARTY.md`](truekeys/THIRD-PARTY.md):

- **Kenney "Input Prompts" 1.5a (`CC0 1.0`)** — controller button icons, mouse scroll icon, and keyboard/mouse keycaps by Kenney (`www.kenney.nl`).
- **ClearW0lf's truekeys bindings editor (`GPL-3.0-or-later`)** — ported keybind editor logic.
- **DejaVu Sans Bold (`Bitstream Vera / DejaVu` license)** — flattened polygon outlines in `meter_font.rs` (copyright (c) 2003 Bitstream, Inc.; DejaVu changes public domain). Font file is not included.
- **Noto Sans (`SIL Open Font License 1.1`)** — numpad keycap labels (font file is not included).

---

## libdeflate 1.27 (`native/third-party/libdeflate-1.27/`, `MIT`)

```text
Copyright 2016 Eric Biggers
Copyright 2024 Google LLC

Permission is hereby granted, free of charge, to any person
obtaining a copy of this software and associated documentation files
(the "Software"), to deal in the Software without restriction,
including without limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of the Software,
and to permit persons to whom the Software is furnished to do so,
subject to the following conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS
BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN
ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

---

## Opus 1.5.2 (`native/third-party/opus-1.5.2/`, `BSD-3-Clause`)

```text
Copyright 2001-2023 Xiph.Org, Skype Limited, Octasic,
                    Jean-Marc Valin, Timothy B. Terriberry,
                    CSIRO, Gregory Maxwell, Mark Borgerding,
                    Erik de Castro Lopo, Mozilla, Amazon

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:

- Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.

- Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.

- Neither the name of Internet Society, IETF or IETF Trust, nor the
names of specific contributors, may be used to endorse or promote
products derived from this software without specific prior written
permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS
``AS IS'' AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY, FITNESS FOR
A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT,
INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING,
BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT
LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN
ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE
POSSIBILITY OF SUCH DAMAGE.
```

Opus is subject to the royalty-free patent licenses specified at:
- Xiph.Org Foundation: <https://datatracker.ietf.org/ipr/1524/>
- Microsoft Corporation: <https://datatracker.ietf.org/ipr/1914/>
- Broadcom Corporation: <https://datatracker.ietf.org/ipr/1526/>

The pure-Rust `opus-pure` crate (`0.2.4`, used in `jinx-native-input`) is also licensed under `BSD-3-Clause`.

---

## NVIDIA Image Scaling SDK 1.0.3 (`native/crates/jinx-native-pc/shaders/nis/`, `MIT`)

```text
The MIT License (MIT)

Copyright (c) 2022 NVIDIA CORPORATION & AFFILIATES. All rights reserved.

Permission is hereby granted, free of charge, to any person obtaining a copy of
this software and associated documentation files (the "Software"), to deal in
the Software without restriction, including without limitation the rights to
use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software is furnished to do so,
subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS
FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

---

## `fast-bcpack` 0.2.0 (`MIT OR Apache-2.0`)

`jinx-native-formats` uses Sergey Aksenov's `fast-bcpack` crate (`=0.2.0`, `MIT OR Apache-2.0`) for BCPack texture decoding (`src/bcpack.rs`). The bundled reference table (`src/bcpack/bcpack-tables.bin`) and frozen test oracle (`src/bcpack/bcpack.rs`) retain their upstream parity identity; BC2 tables are not used by the title and are not included.

---

## VI-Ultrawide Map Cursor Adaptation (`MIT`)

```text
MIT License

Copyright (c) 2026 PicaroDL

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

---

## Additional Native Cargo Dependencies

- **`mimalloc` 0.1.52 (`MIT`)** — Microsoft's allocator used as the global allocator inside `jinx_native.dll`.
- **`iced-x86` 1.22.0 (`MIT`)** — x86-64 instruction decoder used by `jinx-native-loader`.
- **`zlib-rs` 0.6.8 (`Zlib`)** — SIMD-accelerated zlib/deflate implementation.
- **`blake3` 1.8.7 (`CC0-1.0 OR Apache-2.0`)** — executable and shader-pack hashing.

---

## External Redistributable SDKs (Not Included in Repository)

These files are supplied outside the repository and remain governed by their respective vendor licenses:

- **Microsoft Direct3D 12 Agility SDK** (`D3D12\D3D12Core.dll`)
- **NVIDIA DLSS / Ray Reconstruction / Streamline** (`nvngx_dlss*.dll`, `dlss\`, `streamline\`, `reflex2\`)
- **AMD FidelityFX SDK (FSR)** (`fsr\`)
- **Intel XeSS SDK** (`xess\`)
- **SDL3** (`SDL3.dll`, `zlib` license)
- **NVIDIA Reflex Frame Warp runtime** (`nvngx_latewarp.dll`, user-supplied; not bundled or downloaded)
