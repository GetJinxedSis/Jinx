use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn is_rules_data(name: &str) -> bool {
    name.starts_with("emit/by_hash/") || name == "emit/sites/table.rs"
}

fn test_only_modules(name: &str, text: &str) -> Vec<String> {
    let dir = match name.strip_suffix(".rs") {
        Some("lib") => String::new(),
        Some(stem) if stem.ends_with("/mod") => stem.trim_end_matches("mod").to_owned(),
        Some(stem) => format!("{stem}/"),
        None => return Vec::new(),
    };
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    lines
        .windows(2)
        .filter(|w| w[0] == "#[cfg(test)]")
        .filter_map(|w| w[1].strip_prefix("mod ")?.strip_suffix(';'))
        .map(|module| format!("{dir}{module}.rs"))
        .collect()
}

#[test]
fn sources_holds_every_translator_source_once_and_no_rules_data_or_tests() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    files.sort();
    let texts: Vec<(String, String)> = files
        .iter()
        .map(|path| {
            let name = path.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
            (name, std::fs::read_to_string(path).unwrap())
        })
        .collect();
    let tests: BTreeSet<String> = texts.iter().flat_map(|(name, text)| test_only_modules(name, text)).collect();
    assert!(tests.contains("emit/buffer_tests.rs") && tests.contains("ir/tests.rs"), "{tests:?}");
    let sources = larp_shader::sources();
    let mut code = 0;
    let mut missing = Vec::new();
    for (name, text) in &texts {
        let listed = sources.iter().any(|s| s == text);
        if is_rules_data(name) || tests.contains(name) {
            assert!(!listed, "{name}: rules data and test-only modules are not the translator's sources");
        } else {
            code += 1;
            if !listed {
                missing.push(name.as_str());
            }
        }
    }
    assert!(missing.is_empty(), "sources not in `larp_shader::sources`: {missing:?}");
    assert_eq!(code, sources.len(), "`larp_shader::sources` holds an entry twice");
}

#[test]
fn finds_test_only_modules_beside_and_below_their_parent() {
    let decl = "#[cfg(test)]\nmod tests;\n#[cfg(test)]\n    mod more;\nmod kept;\n";
    assert_eq!(test_only_modules("ir.rs", decl), ["ir/tests.rs", "ir/more.rs"]);
    assert_eq!(test_only_modules("emit/mod.rs", decl), ["emit/tests.rs", "emit/more.rs"]);
    assert_eq!(test_only_modules("lib.rs", decl), ["tests.rs", "more.rs"]);
    assert!(test_only_modules("ir.rs", "#[cfg(test)]\nmod tests {\n}\n").is_empty());
}
