use std::path::Path;

fn rule_words(fnv: &str) -> Vec<u32> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/emit/by_hash/code.rs");
    let text = std::fs::read_to_string(path).unwrap();
    let mut words = Vec::new();
    for rule in text.split("Code {").skip(1) {
        if !rule.contains(&format!("fnv: {fnv},")) {
            continue;
        }
        let list = rule.split("words: &[").nth(1).unwrap();
        for line in list.lines().map(|l| l.split("//").next().unwrap().trim()) {
            let (line, end) = match line.split_once(']') {
                Some((line, _)) => (line, true),
                None => (line, false),
            };
            for word in line.split(',').map(str::trim).filter(|w| !w.is_empty()) {
                let hex = word.trim_start_matches("0x").replace('_', "");
                words.push(u32::from_str_radix(&hex, 16).unwrap());
            }
            if end {
                break;
            }
        }
    }
    assert!(!words.is_empty(), "no rule with fnv {fnv}");
    words
}

fn text(words: &[u32]) -> Vec<String> {
    let mut bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    bytes.extend(0xBF81_0000u32.to_le_bytes());
    let insts = larp_shader::gfx10::decode(&bytes).unwrap();
    insts[..insts.len() - 1]
        .iter()
        .map(|i| i.text(false))
        .collect()
}

#[test]
fn translated_writers_keep_the_visibility_in_the_high_bits() {
    assert_eq!(
        text(&rule_words("0x342a_9848_c7dc_1377")),
        [
            "s_and_b32 s39, s80, exec_lo",
            "s_mov_b32 s36, exec_lo",
            "v_fma_f32 v9, lit(0x427c0000), v9, 0.5",
            "v_cvt_u32_f32 v5, v9",
            "v_lshlrev_b32 v5, 2, v5",
            "v_lshl_or_b32 v6, v6, 2, v7",
        ]
    );
    assert_eq!(
        text(&[0x8700_7E50, 0xBEA4_037E, 0x8727_007E]),
        [
            "s_and_b32 s0, s80, exec_lo",
            "s_mov_b32 s36, exec_lo",
            "s_and_b32 s39, exec_lo, s0",
        ]
    );
    assert_eq!(
        text(&rule_words("0x40c3_10aa_bce1_82f4")),
        [
            "s_mov_b64 s[36:37], exec",
            "v_fma_f32 v5, lit(0x427c0000), v5, 0.5",
            "v_cvt_u32_f32 v5, v5",
            "v_lshlrev_b32 v5, 2, v5",
            "s_mov_b64 exec, s[36:37]",
        ]
    );
}

fn is_value_read(line: &str) -> bool {
    line.contains("float((_") && line.contains(" >> 2u) & 255u)")
}

fn is_class_read(line: &str) -> bool {
    let line = line.trim();
    (line.contains("asuint(float((_") && line.ends_with(" & 3u) & 255u));"))
        || (line.starts_with("uint _")
            && line.ends_with(" & 3u;")
            && line.matches('_').count() == 2)
}

#[test]
fn replacements_keep_the_visibility_in_the_high_bits() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shaders/replace");
    for (hash, want_stores, want_reads) in [
        ("96ccb14ef981fd85", 4, 8),
        ("0e64f14fae060d04", 4, 4),
        ("002e93a6cc2aa355", 2, 2),
        ("07c93bfb77fecebb", 1, 1),
        ("dbdbf36298727135", 2, 2),
        ("b1eb5db361c10621", 2, 9),
        ("c07823591d4c66c0", 2, 9),
    ] {
        let text = std::fs::read_to_string(dir.join(format!("{hash}.compute.hlsl"))).unwrap();
        let code: Vec<&str> = text
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect();
        let stores = code.iter().filter(|l| l.contains("mad(63.0f")).count();
        let ours = code
            .iter()
            .filter(|l| l.contains("mad(63.0f") && l.contains("<< 2u) |"))
            .count();
        assert_eq!(
            (stores, ours),
            (want_stores, want_stores),
            "{hash}: {ours} of {stores} stores ours"
        );
        let values = code.iter().filter(|l| is_value_read(l)).count();
        let classes = code.iter().filter(|l| is_class_read(l)).count();
        assert_eq!(
            (values, classes),
            (want_reads, want_reads),
            "{hash}: value and class reads"
        );
        assert!(
            !code.iter().any(|l| l.contains(">> 6u) & 3u")),
            "{hash} reads the class at bit 6"
        );
        assert!(
            !code.iter().any(|l| l.contains("float((63u & _")
                && l.contains(") & 255u)")
                && !l.contains("0.618")),
            "{hash} reads the value from the low six bits"
        );
    }
}

#[test]
fn no_other_replacement_writes_or_reads_the_console_atlas_layout() {
    let atlas = [
        "96ccb14ef981fd85",
        "0e64f14fae060d04",
        "002e93a6cc2aa355",
        "07c93bfb77fecebb",
        "dbdbf36298727135",
        "b1eb5db361c10621",
        "c07823591d4c66c0",
    ];
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shaders/replace");
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("hlsl") {
            continue;
        }
        let name = path.file_name().unwrap().to_str().unwrap();
        if atlas.iter().any(|h| name.starts_with(h)) {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let console = text
            .lines()
            .any(|l| l.contains("mad(63.0f, sqrt(") && l.contains("<< 6u) |"));
        assert!(!console, "{name} stores the console atlas layout");
    }
}
