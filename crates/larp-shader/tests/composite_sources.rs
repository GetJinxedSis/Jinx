use std::path::Path;

fn composite_variants() -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../larp-gpu/src/tonemap.rs");
    let text = std::fs::read_to_string(path).unwrap();
    let list = text.split("COMPOSITE_VARIANTS: &[&str] = &[").nth(1).expect("the composite list");
    let list = list.split("];").next().unwrap();
    let hashes: Vec<String> = list.split('"').skip(1).step_by(2).map(str::to_owned).collect();
    assert!(!hashes.is_empty(), "no composite variants listed");
    for hash in &hashes {
        assert!(hash.len() == 16 && hash.bytes().all(|b| b.is_ascii_hexdigit()), "{hash}");
    }
    hashes
}

fn includes(source: &str) -> Vec<&str> {
    source
        .lines()
        .filter_map(|line| line.trim().strip_prefix("#include \""))
        .filter_map(|rest| rest.split_once('"').map(|(name, _)| name))
        .collect()
}

#[test]
fn every_composite_variant_has_hlsl_sources_whose_includes_resolve() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../shaders/replace");
    for hash in composite_variants() {
        let hdr = dir.join(format!("{hash}.pixel.hdr.hlsl"));
        assert!(hdr.is_file(), "{} is missing", hdr.display());
        for kind in ["pixel.hdr", "pixel", "pixel.vignette"] {
            let path = dir.join(format!("{hash}.{kind}.hlsl"));
            let Ok(source) = std::fs::read_to_string(&path) else { continue };
            for name in includes(&source) {
                assert!(dir.join(name).is_file(), "{} includes {name}, which is missing", path.display());
            }
        }
    }
}
