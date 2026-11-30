//! What the machine is, as the `call` line of a grobx report says it: the fields `cpu`, `cpu-id`, `simd`, `os`, and
//! `bits`.

#[cfg(any(target_arch = "aarch64", test))]
mod aarch64;
#[cfg(target_arch = "x86_64")]
mod x86;

#[cfg(target_arch = "aarch64")]
use self::aarch64::{cpu, cpu_id, simd};
#[cfg(target_arch = "x86_64")]
use self::x86::{cpu, cpu_id, simd};

/// The lines `cpu=`, `cpu-id=`, `simd=`, `os=`, and `bits=`, `none` where a field has no value.
pub(crate) fn lines() -> String {
    let none = || String::from("none");
    format!(
        "cpu={cpu}\ncpu-id={id}\nsimd={simd}\nos={os}\nbits={bits}",
        cpu = cpu().unwrap_or_else(none),
        id = cpu_id().unwrap_or_else(none),
        simd = simd().unwrap_or_else(none),
        os = std::env::consts::OS,
        bits = usize::BITS,
    )
}

/// `text` as a field's value: its words joined by `_`, and each `=` an `_`.
pub(crate) fn field_value(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<&str>>()
        .join("_")
        .replace('=', "_")
}

/// The bytes before the first NUL byte, all of them where none is NUL, as a field's value.
fn text_before_nul(bytes: &[u8]) -> Option<String> {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let text = field_value(&String::from_utf8_lossy(&bytes[..end]));
    if text.is_empty() { None } else { Some(text) }
}

/// The names of the extensions that are offered.
fn offered_names(offered: &[(&str, bool)]) -> Option<String> {
    let names: Vec<&str> = offered
        .iter()
        .filter(|(_, on)| *on)
        .map(|(name, _)| *name)
        .collect();
    if names.is_empty() {
        None
    } else {
        Some(names.join(","))
    }
}

#[cfg(test)]
mod tests {
    use super::{lines, offered_names, text_before_nul};

    #[test]
    fn the_lines() {
        let lines = lines();
        let pairs: Vec<_> = lines
            .lines()
            .map(|line| line.split_once('=').unwrap_or((line, "")))
            .collect();
        let keys: Vec<_> = pairs.iter().map(|(key, _)| *key).collect();
        assert_eq!(keys, ["cpu", "cpu-id", "simd", "os", "bits"], "{lines}");
        let spaced: Vec<_> = pairs
            .iter()
            .filter(|(_, v)| v.is_empty() || v.contains('=') || v.contains(char::is_whitespace))
            .collect();
        assert!(spaced.is_empty(), "{spaced:?}");
    }

    #[test]
    fn the_text_before_nul() {
        let cases: [(&[u8], Option<&str>); 5] = [
            (b"  A  maker=7 ", Some("A_maker_7")),
            (b"ends\0here", Some("ends")),
            (b"bad\xff", Some("bad\u{fffd}")),
            (b"   ", None),
            (b"", None),
        ];
        let failures: Vec<_> = cases
            .iter()
            .filter(|(bytes, want)| text_before_nul(bytes).as_deref() != *want)
            .collect();
        assert!(failures.is_empty(), "{failures:?}");
    }

    #[test]
    fn the_offered_names() {
        let some = offered_names(&[("a", true), ("b", false), ("c", true)]);
        assert_eq!(some.as_deref(), Some("a,c"));
        assert_eq!(offered_names(&[("a", false)]), None);
        assert_eq!(offered_names(&[]), None);
    }
}
