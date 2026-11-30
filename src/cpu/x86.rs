//! The processor of an x86-64, from CPUID, with the code of grobx 0.204.0, so that the two read alike.

use std::arch::x86_64::__cpuid;
use std::ops::RangeInclusive;

use super::{field_value, offered_names, text_before_nul};

/// The leaf of CPUID whose `eax` is the highest extended leaf.
const EXTENDED_LEAVES: u32 = 0x8000_0000;
/// The leaves of CPUID that hold the processor's brand string, in order, each in `eax`, `ebx`, `ecx`, and `edx`.
const BRAND_LEAVES: RangeInclusive<u32> = 0x8000_0002..=0x8000_0004;
const BRAND_BYTES: usize = 48;
/// The leaf of CPUID that holds the vendor string in `ebx`, `edx`, and `ecx`, in that order.
const VENDOR_LEAF: u32 = 0;
/// The leaf of CPUID whose `eax` is the processor's signature.
const SIGNATURE_LEAF: u32 = 1;

// The fields of the signature, each its lowest bit and its width: Intel's SDM vol. 2A, CPUID leaf 01H, and AMD's APM
// vol. 3, CPUID `Fn0000_0001_EAX`.
const STEPPING: (u32, u32) = (0, 4);
const BASE_MODEL: (u32, u32) = (4, 4);
const BASE_FAMILY: (u32, u32) = (8, 4);
const EXTENDED_MODEL: (u32, u32) = (16, 4);
const EXTENDED_FAMILY: (u32, u32) = (20, 8);
/// The base family to which the extended family is added, and whose model, as family 6's, the extended model widens.
const FAMILY_EXTENDED: u32 = 0xF;
/// The other base family whose model the extended model widens: Intel's.
const FAMILY_SIX: u32 = 0x6;

/// The brand string.
pub(super) fn cpu() -> Option<String> {
    if __cpuid(EXTENDED_LEAVES).eax < *BRAND_LEAVES.end() {
        return None;
    }
    let mut bytes = [0; BRAND_BYTES];
    let read = BRAND_LEAVES
        .map(__cpuid)
        .flat_map(|r| [r.eax, r.ebx, r.ecx, r.edx])
        .flat_map(u32::to_le_bytes);
    for (byte, b) in bytes.iter_mut().zip(read) {
        *byte = b;
    }
    text_before_nul(&bytes)
}

/// The family, the model, and the stepping that the signature names, as Linux's `/proc/cpuinfo` gives them.
fn signature(eax: u32) -> [u32; 3] {
    let field = |(at, width): (u32, u32)| (eax >> at) & ((1 << width) - 1);
    let base_family = field(BASE_FAMILY);
    let family = if base_family == FAMILY_EXTENDED {
        base_family + field(EXTENDED_FAMILY)
    } else {
        base_family
    };
    let model = if base_family == FAMILY_EXTENDED || base_family == FAMILY_SIX {
        (field(EXTENDED_MODEL) << BASE_MODEL.1) | field(BASE_MODEL)
    } else {
        field(BASE_MODEL)
    };
    [family, model, field(STEPPING)]
}

/// `<vendor>-<family>.<model>.<stepping>`.
pub(super) fn cpu_id() -> Option<String> {
    let leaf = __cpuid(VENDOR_LEAF);
    let bytes: Vec<u8> = [leaf.ebx, leaf.edx, leaf.ecx]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    let vendor = field_value(&String::from_utf8_lossy(&bytes));
    if vendor.is_empty() {
        return None;
    }
    let [family, model, stepping] = signature(__cpuid(SIGNATURE_LEAF).eax);
    Some(format!("{vendor}-{family}.{model}.{stepping}"))
}

/// The instruction set extensions beyond baseline x86-64 that the processor and the system offer, by `std`'s names.
pub(super) fn simd() -> Option<String> {
    macro_rules! offered {
        ($($name:tt),*) => {
            [$(($name, std::arch::is_x86_feature_detected!($name))),*]
        };
    }
    offered_names(&offered!(
        "sse3",
        "ssse3",
        "sse4.1",
        "sse4.2",
        "popcnt",
        "lzcnt",
        "bmi1",
        "bmi2",
        "pclmulqdq",
        "avx",
        "avx2",
        "fma",
        "gfni",
        "vpclmulqdq",
        "avx512f",
        "avx512dq",
        "avx512bw",
        "avx512vl",
        "avx512ifma",
        "avx512vbmi2",
        "avx512vpopcntdq"
    ))
}

#[cfg(test)]
mod tests {
    use super::signature;

    #[test]
    fn the_signature() {
        // An extended family and model, family 6 with an extended model, and a family whose extended model is ignored.
        let cases = [
            (0x00A6_0F12, [25, 97, 2]),
            (0x000B_0671, [6, 183, 1]),
            (0x0001_0543, [5, 4, 3]),
        ];
        let failures: Vec<_> = cases
            .iter()
            .filter(|(eax, want)| signature(*eax) != *want)
            .collect();
        assert!(failures.is_empty(), "{failures:x?}");
    }
}
