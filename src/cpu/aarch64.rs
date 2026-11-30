//! The processor of an aarch64, which has no instruction that an unprivileged program could ask as it asks CPUID: the
//! machine's name from the device tree, the identification register of the core the program is on, which Linux shows in
//! sysfs, and the extensions the kernel offers.

#[cfg(target_arch = "aarch64")]
use std::fs;

#[cfg(target_arch = "aarch64")]
use super::{offered_names, text_before_nul};

// The fields of MIDR_EL1, each its lowest bit and its width: Arm's Architecture Reference Manual.
const IMPLEMENTER: (u32, u32) = (24, 8);
const VARIANT: (u32, u32) = (20, 4);
const PART: (u32, u32) = (4, 12);
const REVISION: (u32, u32) = (0, 4);

/// The machine's name; a machine without a device tree has none.
#[cfg(target_arch = "aarch64")]
pub(super) fn cpu() -> Option<String> {
    text_before_nul(&fs::read("/proc/device-tree/model").ok()?)
}

#[cfg(target_arch = "aarch64")]
pub(super) fn cpu_id() -> Option<String> {
    // SAFETY: `sched_getcpu` takes no argument and only says which core runs its caller.
    let core = u32::try_from(unsafe { libc::sched_getcpu() }).ok()?;
    let register = format!("/sys/devices/system/cpu/cpu{core}/regs/identification/midr_el1");
    identification(&fs::read_to_string(register).ok()?)
}

/// `<implementer>-<part>.<variant>.<revision>` of `MIDR_EL1` as sysfs writes it, in hexadecimal.
fn identification(register: &str) -> Option<String> {
    let midr = u64::from_str_radix(register.trim().strip_prefix("0x")?, 16).ok()?;
    let field = |(at, width): (u32, u32)| (midr >> at) & ((1 << width) - 1);
    Some(format!(
        "{implementer:#04x}-{part:#05x}.{variant}.{revision}",
        implementer = field(IMPLEMENTER),
        part = field(PART),
        variant = field(VARIANT),
        revision = field(REVISION),
    ))
}

/// The instruction set extensions beyond baseline aarch64 that the processor and the system offer, by `std`'s names.
#[cfg(target_arch = "aarch64")]
pub(super) fn simd() -> Option<String> {
    macro_rules! offered {
        ($($name:tt),*) => {
            [$(($name, std::arch::is_aarch64_feature_detected!($name))),*]
        };
    }
    offered_names(&offered!(
        "aes", "pmull", "sha2", "sha3", "crc", "lse", "rdm", "fp16", "fhm", "fcma", "dotprod",
        "rcpc", "i8mm", "bf16", "sve", "sve2"
    ))
}

#[cfg(test)]
mod tests {
    use super::identification;

    #[test]
    fn the_identification() {
        let cases = [
            // A Cortex-A76 r4p1, as sysfs writes it, and a Cortex-A72.
            ("0x00000000414fd0b1\n", Some("0x41-0xd0b.4.1")),
            ("0x410fd083", Some("0x41-0xd08.0.3")),
            ("0x0", Some("0x00-0x000.0.0")),
            ("414fd0b1", None),
            ("0xgg", None),
            ("", None),
        ];
        let failures: Vec<_> = cases
            .iter()
            .filter(|(register, want)| identification(register).as_deref() != *want)
            .collect();
        assert!(failures.is_empty(), "{failures:?}");
    }
}
