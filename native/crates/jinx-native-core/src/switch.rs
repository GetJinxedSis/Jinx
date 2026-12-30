//! On/off switches, and variables that take one of a few words, read from
//! the environment.
//!
//! Environment lookups for `JINX_NATIVE_*`, `LARP_*`, and `DARNER_*` variables
//! check `JINX_NATIVE_<SUFFIX>`, then `LARP_<SUFFIX>`, then `DARNER_<SUFFIX>`.
//!
//! The switch words: `1`, `on`, `true` and `yes` turn a switch on; `0`,
//! `off`, `false`, `no` and an empty value turn it off. Any other value turns
//! the switch on, with a warning. A word variable ([`word`]) takes one of the
//! words its reader lists. Both ignore case, and surrounding whitespace,
//! which cmd keeps: `set DARNER_X=0 && ...` stores `"0 "`.

use std::ffi::{OsStr, OsString};

/// Prefixes probed in precedence order for dual-prefix environment variables.
const ENV_PREFIXES: [&str; 3] = ["JINX_NATIVE_", "LARP_", "DARNER_"];

/// Strip any leading `JINX_NATIVE_`, `LARP_`, or `DARNER_` prefix from `name`.
fn env_suffix(name: &str) -> Option<&str> {
    ENV_PREFIXES.iter().find_map(|prefix| name.strip_prefix(prefix))
}

/// Look up `name` using a caller-supplied getter, probing `JINX_NATIVE_<suffix>`,
/// `LARP_<suffix>`, and `DARNER_<suffix>` in order when `name` begins with any of
/// those prefixes (otherwise probing `name` verbatim).
fn lookup_env_os_with(name: &str, get: impl Fn(&str) -> Option<OsString>) -> Option<OsString> {
    if let Some(suffix) = env_suffix(name) {
        for prefix in ENV_PREFIXES {
            let candidate = format!("{prefix}{suffix}");
            if let Some(val) = get(&candidate) {
                return Some(val);
            }
        }
        None
    } else {
        get(name)
    }
}

/// Look up an environment variable as an [`OsString`], honoring
/// `JINX_NATIVE_*` -> `LARP_*` -> `DARNER_*` precedence for prefixed names.
pub fn env_var_os(name: &str) -> Option<OsString> {
    lookup_env_os_with(name, |key| std::env::var_os(key))
}

/// Look up an environment variable as a UTF-8 [`String`], honoring
/// `JINX_NATIVE_*` -> `LARP_*` -> `DARNER_*` precedence for prefixed names.
pub fn env_var(name: &str) -> Result<String, std::env::VarError> {
    match env_var_os(name) {
        Some(value) => value.into_string().map_err(std::env::VarError::NotUnicode),
        None => Err(std::env::VarError::NotPresent),
    }
}

/// Read the switch `name` from the environment: off when unset or an off
/// word, on for an on word, and on with a warning for any other value. Each
/// call reads the variable again and warns again, so a caller that needs a
/// fixed answer caches it.
pub fn on(name: &str) -> bool {
    value_on(name, env_var_os(name).as_deref())
}

/// Read a switch from a value already read, as [`on`] does; `name` is only
/// for the warning.
fn value_on(name: &str, value: Option<&OsStr>) -> bool {
    match said(value) {
        Said::Unset | Said::Off => false,
        Said::On => true,
        Said::Unknown(value) => {
            tracing::warn!("{name}: {value:?} is not a switch word, read as on; use 1 or 0");
            true
        }
    }
}

/// Read the word variable `name` from the environment: the one of `words`
/// it is set to, `None` when unset or empty, and `None` with a warning for
/// any other value (the caller decides what `None` means). Each call reads the variable again and warns again, so
/// a caller that needs a fixed answer caches it.
pub fn word<'a>(name: &str, words: &[&'a str]) -> Option<&'a str> {
    word_in(name, env_var_os(name).as_deref(), words)
}

/// Read a word variable from a value already read, as [`word`] does; `name`
/// is only for the warning. For a reader that keeps its own value parser.
pub fn word_in<'a>(name: &str, value: Option<&OsStr>, words: &[&'a str]) -> Option<&'a str> {
    let raw = value?;
    let lossy = raw.to_string_lossy();
    let said = lossy.trim();
    if said.is_empty() {
        return None;
    }
    let found = words.iter().copied().find(|w| w.eq_ignore_ascii_case(said));
    if found.is_none() {
        let list = words.join(", ");
        tracing::warn!("{name}: {raw:?} is none of {list}; ignored");
    }
    found
}

/// What a switch's raw value says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Said<'a> {
    Unset,
    Off,
    On,
    Unknown(&'a OsStr),
}

/// Classify a switch's raw value (see the module docs).
fn said(value: Option<&OsStr>) -> Said<'_> {
    let Some(value) = value else {
        return Said::Unset;
    };
    match value.to_string_lossy().trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => Said::On,
        "" | "0" | "off" | "false" | "no" => Said::Off,
        _ => Said::Unknown(value),
    }
}

#[cfg(test)]
mod tests {
    use super::{Said, lookup_env_os_with, said, value_on, word_in};
    use std::ffi::{OsStr, OsString};

    fn said_str(value: &str) -> Said<'_> {
        said(Some(OsStr::new(value)))
    }

    #[test]
    fn env_lookup_prefers_jinx_native_then_larp_then_darner() {
        let map = |pairs: &'static [(&'static str, &'static str)]| {
            move |key: &str| {
                pairs
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| OsString::from(v))
            }
        };
        let all = map(&[
            ("JINX_NATIVE_FOO", "native"),
            ("LARP_FOO", "larp"),
            ("DARNER_FOO", "darner"),
        ]);
        let larp_and_darner = map(&[("LARP_FOO", "larp"), ("DARNER_FOO", "darner")]);
        let only_darner = map(&[("DARNER_FOO", "darner")]);
        let none = map(&[]);
        let exact = map(&[("OTHER_FOO", "exact")]);

        for queried in ["JINX_NATIVE_FOO", "LARP_FOO", "DARNER_FOO"] {
            assert_eq!(lookup_env_os_with(queried, all), Some(OsString::from("native")));
            assert_eq!(lookup_env_os_with(queried, larp_and_darner), Some(OsString::from("larp")));
            assert_eq!(lookup_env_os_with(queried, only_darner), Some(OsString::from("darner")));
            assert_eq!(lookup_env_os_with(queried, none), None);
        }
        assert_eq!(lookup_env_os_with("OTHER_FOO", exact), Some(OsString::from("exact")));
        assert_eq!(lookup_env_os_with("MISSING_FOO", all), None);
    }

    #[test]
    fn unset_is_unset() {
        assert_eq!(said(None), Said::Unset);
    }

    #[test]
    fn off_words() {
        for value in [
            "0", "", "off", "OFF", "false", "No", " 0", "0 ", "0\r", " off ",
        ] {
            assert_eq!(
                said_str(value),
                Said::Off,
                "{value:?} should be an off word"
            );
        }
    }

    #[test]
    fn on_words() {
        for value in ["1", "on", "yes", "TRUE", " 1 "] {
            assert_eq!(said_str(value), Said::On, "{value:?} should be an on word");
        }
    }

    #[test]
    fn other_values_are_unknown() {
        for value in ["2", "00", "offline", "disabled", "\"0\""] {
            assert_eq!(
                said_str(value),
                Said::Unknown(OsStr::new(value)),
                "{value:?} should not be a switch word"
            );
        }
    }

    #[test]
    fn on_reads_unset_and_off_words_as_off_and_anything_else_as_on() {
        let on = |value: Option<&str>| value_on("JINX_NATIVE_TEST", value.map(OsStr::new));
        assert!(!on(None), "unset");
        assert!(!on(Some("0")), "\"0\", the documented off");
        assert!(!on(Some("")), "empty");
        assert!(on(Some("1")), "\"1\"");
        assert!(on(Some("garbage")), "an unknown word reads as on");
    }

    const WORDS: &[&str] = &["fast", "title", "free"];

    fn word_str(value: &str) -> Option<&'static str> {
        word_in("JINX_NATIVE_TEST", Some(OsStr::new(value)), WORDS)
    }

    #[test]
    fn word_unset_and_empty_are_none() {
        assert_eq!(word_in("JINX_NATIVE_TEST", None, WORDS), None, "unset");
        for value in ["", " ", "\r\n"] {
            assert_eq!(word_str(value), None, "{value:?} reads as unset");
        }
    }

    #[test]
    fn word_finds_each_listed_word_whatever_its_case_and_padding() {
        for (value, word) in [
            ("fast", "fast"),
            ("title", "title"),
            ("free", "free"),
            ("FREE", "free"),
            ("FAST", "fast"),
            ("Title", "title"),
            (" free ", "free"),
            ("free\r", "free"),
        ] {
            assert_eq!(word_str(value), Some(word), "{value:?} should be {word:?}");
        }
    }

    #[test]
    fn word_reads_other_values_as_unset() {
        // `fre` and `freely` are near the word `free`; `1` is a switch word,
        // not one of these.
        for value in ["fre", "freely", "fast title", "\"free\"", "1", "0"] {
            assert_eq!(word_str(value), None, "{value:?} should not be a word");
        }
    }

    #[cfg(unix)]
    #[test]
    fn word_reads_a_value_that_is_not_utf8_as_unset() {
        use std::os::unix::ffi::OsStrExt;
        let value = OsStr::from_bytes(b"fre\xffe");
        assert_eq!(word_in("JINX_NATIVE_TEST", Some(value), WORDS), None);
    }

    #[cfg(windows)]
    #[test]
    fn word_reads_a_value_that_is_not_utf16_text_as_unset() {
        use std::os::windows::ffi::OsStringExt;
        // `free` with a lone surrogate in it.
        let value = std::ffi::OsString::from_wide(&[0x66, 0x72, 0xD800, 0x65, 0x65]);
        assert_eq!(word_in("JINX_NATIVE_TEST", Some(&value), WORDS), None);
    }

    #[test]
    fn word_with_no_words_reads_everything_as_unset() {
        assert_eq!(word_in("JINX_NATIVE_TEST", Some(OsStr::new("fast")), &[]), None);
    }
}
