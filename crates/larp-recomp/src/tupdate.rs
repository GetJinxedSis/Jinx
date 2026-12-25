//! Native chunked work-stealing replacement and pre-render prefetch for
//! `T_Update` pre-render bucket drain (`sub_144EEA9A0`, `+0x4eea9a0`).
//!
//! The guest loop executes a `LOCK XADD [bucket], 1` atomic on every single
//! 32-byte entity record. `LARP_TUPDATE_CHUNK` (default `8`, `0` disables,
//! `1` keeps the legacy in-place `prefetcht0` patch) replaces `+0x4eea9a0`
//! with a clean-room Rust detour that claims `chunk` indices per relaxed
//! `fetch_add`, prefetches two records ahead, preserves the exact unsigned
//! `u64 >> 8` (`shr r9, 8`) payload shift, and devirtualizes the same three
//! hot entity handlers (`+0x792d0`, `+0x8eee0`, `+0x4eeaa70`).
//!
//! Safety of cursor overshoot (`cursor > count`): verified via full xref audit
//! of `qword_1477AE178` (`0x140cc8170` alloc, `0x1426782b0` free, `0x1426786e0`
//! per-frame `{start, end}` reset, `0x1426777b0` dispatcher). Even the retail
//! loop overshoots `cursor` by 1 per worker; no reader expects `cursor == count`.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::Relaxed};

use super::{DetourPool, FunctionTarget, RecompStatus};

const BODY: usize = 0x04ee_a9a0;
const BODY_LEN: usize = 205;
const BODY_HASH: &str = "45f47cb8dab55d69db4cbedb32a0707c35425df3fa9306bf026103bbe8940e01";
const RECORD: usize = 0x04ee_aa03 - BODY;
const ABSENT: usize = 0x04ee_aa69 - BODY;
const BLOCK_LEN: usize = 0x4eeaa1b - 0x4eeaa03;

const FRAME_ID_RVA: usize = 0x077a_e494;
const RECORDS_PTR_RVA: usize = 0x077a_e168;
const HANDLER_A_RVA: usize = 0x0007_92d0;
const HANDLER_B_RVA: usize = 0x0008_eee0;
const HANDLER_C_RVA: usize = 0x04ee_aa70;

const DEFAULT_CHUNK: u32 = 8;
const MAX_CHUNK: u32 = 64;

const TUPDATE_PROLOGUE: &[u8] = &[
    0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec,
    0x28, 0xb8, 0x01, 0x00, 0x00, 0x00, 0x8b, 0x3d, 0xdc, 0x3a, 0x8c, 0x02,
];

const OLD: [u8; BLOCK_LEN] = [
    0x89, 0xc0, // mov eax,eax
    0x48, 0xc1, 0xe0, 0x05, // shl rax,5
    0xf6, 0x44, 0x03, 0x0c, 1, // test byte [rbx+rax+0xc],1
    0x74, 0x59, // je absent
    0x48, 0x8b, 0x14, 0x03, // mov rdx,[rbx+rax]
    0x48, 0x8b, 0x4a, 0x28, // mov rcx,[rdx+0x28]
    0x48, 0x01, 0xd8, // add rax,rbx
];

const NEW: [u8; BLOCK_LEN] = [
    0x48, 0xc1, 0xe0, 0x05, // shl rax,5
    0x48, 0x01, 0xd8, // add rax,rbx
    0x0f, 0x18, 0x48, 0x40, // prefetcht0 [rax+0x40]
    0xf6, 0x40, 0x0c, 1, // test byte [rax+0xc],1
    0x74, 0x55, // je absent
    0x48, 0x8b, 0x10, // mov rdx,[rax]
    0x48, 0x8b, 0x4a, 0x28, // mov rcx,[rdx+0x28]
];

const OLD_ABSENT: [u8; 4] = [0x31, 0xd2, 0xeb, 0xa7]; // xor edx,edx; jmp 0x4eeaa14
const NEW_ABSENT: [u8; 4] = [0x31, 0xd2, 0xeb, 0xaa]; // xor edx,edx; jmp 0x4eeaa17

static IMAGE_BASE: AtomicUsize = AtomicUsize::new(0);
static CHUNK_SIZE: AtomicU32 = AtomicU32::new(DEFAULT_CHUNK);

type EntityHandlerFn = unsafe extern "win64" fn(*mut u8, *mut u8, u32, u64);

fn requested(raw: Option<&std::ffi::OsStr>) -> bool {
    raw == Some(std::ffi::OsStr::new("1"))
}

fn parse_chunk(raw: Option<&str>) -> u32 {
    let Some(v) = raw.map(str::trim) else {
        return DEFAULT_CHUNK;
    };
    match v.to_ascii_lowercase().as_str() {
        "" | "default" | "auto" => DEFAULT_CHUNK,
        "0" | "off" | "false" | "no" => 0,
        other => other
            .parse::<u32>()
            .map(|n| n.min(MAX_CHUNK))
            .unwrap_or(DEFAULT_CHUNK),
    }
}

/// Core chunked bucket drain matching `sub_144EEA9A0` semantics bit-for-bit.
#[inline(always)]
unsafe fn tupdate_bucket_inner(
    bucket: *mut u32,
    records: *const u8,
    frame_id: u32,
    chunk: u32,
    fn_a: usize,
    fn_b: usize,
    fn_c: usize,
) -> u64 {
    // SAFETY: `bucket` points to `{ AtomicU32 cursor, u32 count }`, `records` to 32-byte records.
    unsafe {
        let count = *bucket.add(1);
        let cursor = &*(bucket as *const AtomicU32);
        let h_a: EntityHandlerFn = std::mem::transmute(fn_a);
        let h_b: EntityHandlerFn = std::mem::transmute(fn_b);
        let h_c: EntityHandlerFn = std::mem::transmute(fn_c);

        loop {
            let start = cursor.fetch_add(chunk, Relaxed);
            if start >= count {
                return u64::from(start);
            }
            let end = start.saturating_add(chunk).min(count);
            let mut idx = start;
            while idx < end {
                let rec = records.add((idx as usize) << 5);
                #[cfg(target_arch = "x86_64")]
                std::arch::x86_64::_mm_prefetch(rec.add(0x40).cast(), std::arch::x86_64::_MM_HINT_T0);

                let entity = if (*rec.add(0x0c) & 1) != 0 {
                    *(rec as *const *mut u8)
                } else {
                    std::ptr::null_mut()
                };
                let target = *(entity.add(0x28) as *const *mut u8);
                let payload = (*(rec.add(0x10) as *const u64)) >> 8;
                let vtable = *(target as *const *const usize);
                let vfn = *vtable.add(2);

                if vfn == fn_a {
                    h_a(target, entity, frame_id, payload);
                } else if vfn == fn_b {
                    h_b(target, entity, frame_id, payload);
                } else if vfn == fn_c {
                    h_c(target, entity, frame_id, payload);
                } else {
                    let f: EntityHandlerFn = std::mem::transmute(vfn);
                    f(target, entity, frame_id, payload);
                }
                idx += 1;
            }
        }
    }
}

/// Win64 ABI replacement for `sub_144EEA9A0` (`+0x4eea9a0`).
pub extern "win64" fn recomp_tupdate_bucket(bucket: *mut u32) -> u64 {
    let base = IMAGE_BASE.load(Relaxed);
    let chunk = CHUNK_SIZE.load(Relaxed).max(1);
    // SAFETY: globals verified against `+0x4eea9a0` disassembly (`0x1477AE494`, `0x1477AE168`).
    unsafe {
        let frame_id = *((base + FRAME_ID_RVA) as *const u32);
        let records = *((base + RECORDS_PTR_RVA) as *const *const u8);
        tupdate_bucket_inner(
            bucket,
            records,
            frame_id,
            chunk,
            base + HANDLER_A_RVA,
            base + HANDLER_B_RVA,
            base + HANDLER_C_RVA,
        )
    }
}

/// Installs either the native chunked detour (`LARP_TUPDATE_CHUNK >= 2`, default `8`)
/// or the legacy in-place pre-render prefetch (`LARP_TUPDATE_CHUNK=1`) independently
/// of the `LARP_RECOMP` modules.
///
/// # Safety
/// The entire image at `base` and of length `size` must be readable, and no
/// guest code may run until this function returns.
pub unsafe fn install(base: usize, size: usize) {
    if std::env::var_os("LARP_RECOMP_TUPDATE_OPT").is_some_and(|v| !requested(Some(v.as_os_str()))) {
        return;
    }
    let chunk = parse_chunk(std::env::var("LARP_TUPDATE_CHUNK").ok().as_deref());
    if chunk == 0 {
        tracing::info!("T_update: disabled (LARP_TUPDATE_CHUNK=0)");
        return;
    }
    if size < BODY + BODY_LEN {
        tracing::warn!("T_update: title image is too short");
        return;
    }
    let body = unsafe { std::slice::from_raw_parts((base + BODY) as *const u8, BODY_LEN) };
    if blake3::hash(body).to_hex().as_str() != BODY_HASH
        || body[RECORD..RECORD + BLOCK_LEN] != OLD
        || body[ABSENT..ABSENT + OLD_ABSENT.len()] != OLD_ABSENT
    {
        tracing::warn!("T_update: title body differs at 0x4eea9a0");
        return;
    }

    if chunk >= 2 {
        IMAGE_BASE.store(base, Relaxed);
        CHUNK_SIZE.store(chunk, Relaxed);
        if let Some(mut pool) = DetourPool::new(base) {
            let target = FunctionTarget {
                name: "TUPDATE_DrainBucket",
                offset: BODY,
                prologue: TUPDATE_PROLOGUE,
                replacement: recomp_tupdate_bucket as *const () as usize,
            };
            let status = unsafe { super::install_detour(base, size, &mut pool, &target) };
            if status == RecompStatus::Done {
                tracing::info!(
                    chunk,
                    offset = format_args!("{BODY:#x}"),
                    "T_update: native chunked bucket drain active (LARP_TUPDATE_CHUNK={chunk})"
                );
                return;
            }
            tracing::warn!(?status, "T_update: chunked detour unavailable, falling back to in-place prefetch");
        }
    }

    // Legacy `chunk == 1` (or detour pool fallback): in-place prefetch patch.
    let mut original = [0u8; BODY_LEN];
    original.copy_from_slice(body);
    let mut patched = original;
    patched[RECORD..RECORD + BLOCK_LEN].copy_from_slice(&NEW);
    patched[ABSENT..ABSENT + NEW_ABSENT.len()].copy_from_slice(&NEW_ABSENT);

    match unsafe { larp_loader::patch(base + BODY, &original, &patched) } {
        Ok(()) => tracing::info!("T_update: pre-render record prefetch active at 0x4eeaa03"),
        Err(error) => tracing::warn!(%error, "T_update pre-render hint unavailable"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;
    use std::sync::atomic::AtomicU64;
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{
        MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_EXECUTE_READWRITE, PAGE_NOACCESS, VirtualAlloc,
        VirtualFree, VirtualProtect,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    #[test]
    fn opt_in_and_chunk_parsing() {
        assert!(!requested(None));
        for v in ["0", "", " 1", "2"] {
            assert!(!requested(Some(OsStr::new(v))));
        }
        assert!(requested(Some(OsStr::new("1"))));

        assert_eq!(parse_chunk(None), DEFAULT_CHUNK);
        assert_eq!(parse_chunk(Some("0")), 0);
        assert_eq!(parse_chunk(Some("off")), 0);
        assert_eq!(parse_chunk(Some("1")), 1);
        assert_eq!(parse_chunk(Some("16")), 16);
        assert_eq!(parse_chunk(Some("999")), MAX_CHUNK);
    }

    static TEST_SUM: AtomicU64 = AtomicU64::new(0);
    static TEST_CALLS: AtomicU32 = AtomicU32::new(0);

    unsafe extern "win64" fn test_handler(_target: *mut u8, _entity: *mut u8, frame_id: u32, payload: u64) {
        TEST_CALLS.fetch_add(1, Relaxed);
        TEST_SUM.fetch_add(payload ^ u64::from(frame_id), Relaxed);
    }

    #[test]
    fn chunked_bucket_drains_all_records_exactly_once_with_unsigned_shift() {
        TEST_SUM.store(0, Relaxed);
        TEST_CALLS.store(0, Relaxed);

        let vtable: [usize; 4] = [0, 0, test_handler as *const () as usize, 0];
        let mut target_obj = [0usize; 2];
        target_obj[0] = vtable.as_ptr() as usize;

        let mut entity_obj = [0usize; 8];
        entity_obj[5] = target_obj.as_mut_ptr() as usize; // offset 0x28

        const N: usize = 37; // non-multiple of chunk=8
        let mut records = vec![0u8; N * 32];
        let mut expected_sum = 0u64;
        let frame_id = 0x1234u32;

        for i in 0..N {
            let rec = &mut records[i * 32..(i + 1) * 32];
            rec[0..8].copy_from_slice(&(entity_obj.as_mut_ptr() as usize).to_le_bytes());
            rec[12] = 1; // present bit
            // High bit set to verify UNSIGNED shr 8 (not sign-extending sar 8).
            let raw_payload = 0x8000_0000_0000_0000u64 | ((i as u64 + 1) << 8) | 0xAB;
            rec[16..24].copy_from_slice(&raw_payload.to_le_bytes());
            expected_sum = expected_sum.wrapping_add((raw_payload >> 8) ^ u64::from(frame_id));
        }

        let mut bucket = [0u32, N as u32];
        let fn_addr = test_handler as *const () as usize;
        unsafe {
            tupdate_bucket_inner(
                bucket.as_mut_ptr(),
                records.as_ptr(),
                frame_id,
                8,
                fn_addr,
                fn_addr + 16,
                fn_addr + 32,
            );
        }
        assert_eq!(TEST_CALLS.load(Relaxed), N as u32);
        assert_eq!(TEST_SUM.load(Relaxed), expected_sum);
        assert!(bucket[0] >= N as u32);
    }

    #[test]
    fn prefetch_preserves_claimed_address_handler_and_record_bytes() {
        type Probe = unsafe extern "win64" fn(
            *const u8,
            *mut [u32; 2],
            *const usize,
            *mut [usize; 4],
        ) -> usize;
        const PAGE: usize = 4096;
        const HEAD: &[u8] = &[
            0x53, 0x48, 0x89, 0xcb,
            0x48, 0xb8, 1, 0, 0, 0, 0xff, 0xff, 0xff, 0xff,
            0xf0, 0x0f, 0xc1, 0x02,
            0x3b, 0x42, 0x04,
            0x73, 0x00,
        ];
        const TAIL: &[u8] = &[
            0x49, 0x89, 0x01,
            0x49, 0x89, 0x49, 0x08,
            0x49, 0x89, 0x51, 0x10,
            0x9c, 0x41, 0x5a,
            0x4d, 0x89, 0x51, 0x18,
            0xb8, 1, 0, 0, 0,
            0x5b, 0xc3,
        ];
        const ABSENT_AT: usize = HEAD.len() + ABSENT - RECORD;
        let code = |block: &[u8], resume: u8| {
            let mut code = [HEAD, block, TAIL].concat();
            code.resize(ABSENT_AT, 0xcc);
            code.extend([0x4c, 0x89, 0xc2, 0xeb, resume]);
            code[HEAD.len() - 1] = (code.len() - HEAD.len()) as u8;
            code.extend([0x31, 0xc0, 0x5b, 0xc3]);
            code
        };
        let reference = code(&OLD, OLD_ABSENT[3].wrapping_sub(1));
        let optimized = code(&NEW, NEW_ABSENT[3].wrapping_sub(1));

        unsafe {
            let page = VirtualAlloc(
                std::ptr::null(),
                3 * PAGE,
                MEM_COMMIT | MEM_RESERVE,
                PAGE_EXECUTE_READWRITE,
            )
            .cast::<u8>();
            assert!(!page.is_null());
            let mut old = 0;
            assert_ne!(
                VirtualProtect(page.add(2 * PAGE).cast(), PAGE, PAGE_NOACCESS, &mut old),
                0
            );
            let patched = page.add(PAGE / 2);
            for (addr, bytes) in [(page, &reference), (patched, &optimized)] {
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), addr, bytes.len());
            }
            FlushInstructionCache(GetCurrentProcess(), page.cast(), PAGE);
            let reference: Probe = std::mem::transmute(page);
            let optimized: Probe = std::mem::transmute(patched);
            let data = page.add(PAGE);
            let mut expected = [0u8; PAGE];
            let fallback = [0, 0, 0, 0, 0, 17];
            let entities: Vec<_> = (0..PAGE / 32).map(|n| [0, 0, 0, 0, 0, 256 + n]).collect();
            for (index, entity) in entities.iter().enumerate() {
                expected[index * 32..index * 32 + 8]
                    .copy_from_slice(&(entity.as_ptr() as usize).to_le_bytes());
            }
            for flag in [0u8, 1, 2, 0xfe, 0xff] {
                for index in 0..PAGE / 32 {
                    expected[index * 32 + 12] = flag.wrapping_add(index as u8);
                }
                std::ptr::copy_nonoverlapping(expected.as_ptr(), data, PAGE);
                for index in 0..PAGE / 32 {
                    let mut before = [index as u32, (PAGE / 32) as u32];
                    let mut after = before;
                    let (mut old_regs, mut new_regs) = ([0; 4], [0; 4]);
                    assert_eq!(reference(data, &mut before, fallback.as_ptr(), &mut old_regs), 1);
                    assert_eq!(optimized(data, &mut after, fallback.as_ptr(), &mut new_regs), 1);
                    assert_eq!(new_regs[..3], old_regs[..3]);
                    assert_eq!(after, before);
                }
            }
            assert_ne!(VirtualFree(page.cast(), 0, MEM_RELEASE), 0);
        }
    }
}
