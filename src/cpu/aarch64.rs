//! The processor of an aarch64, which has no instruction that an unprivileged program could ask as it asks CPUID. Linux
//! shows the machine's name in the device tree and, in sysfs, the identification register of the core the program is
//! on; macOS gives the processor's name and family by `sysctl`. The code is grobx's, so that the two read alike.

#[cfg(all(target_arch = "aarch64", target_os = "linux"))]
use std::fs;

#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
pub(super) use self::apple::{cpu, cpu_id};
#[cfg(target_arch = "aarch64")]
use super::offered_names;
#[cfg(all(target_arch = "aarch64", target_os = "linux"))]
use super::text_before_nul;

// The fields of MIDR_EL1, each its lowest bit and its width: Arm's Architecture Reference Manual.
#[cfg(any(all(target_arch = "aarch64", target_os = "linux"), test))]
const IMPLEMENTER: (u32, u32) = (24, 8);
#[cfg(any(all(target_arch = "aarch64", target_os = "linux"), test))]
const VARIANT: (u32, u32) = (20, 4);
#[cfg(any(all(target_arch = "aarch64", target_os = "linux"), test))]
const PART: (u32, u32) = (4, 12);
#[cfg(any(all(target_arch = "aarch64", target_os = "linux"), test))]
const REVISION: (u32, u32) = (0, 4);

/// The machine's name; a machine without a device tree has none.
#[cfg(all(target_arch = "aarch64", target_os = "linux"))]
pub(super) fn cpu() -> Option<String> {
    text_before_nul(&fs::read("/proc/device-tree/model").ok()?)
}

#[cfg(all(target_arch = "aarch64", target_os = "linux"))]
pub(super) fn cpu_id() -> Option<String> {
    // SAFETY: `sched_getcpu` takes no argument and only says which core runs its caller.
    let core = u32::try_from(unsafe { libc::sched_getcpu() }).ok()?;
    let register = format!("/sys/devices/system/cpu/cpu{core}/regs/identification/midr_el1");
    identification(&fs::read_to_string(register).ok()?)
}

/// The brand string, and the CPU family as `Apple-<family>` in hexadecimal.
#[cfg(all(target_arch = "aarch64", target_os = "macos"))]
mod apple {
    use std::ffi::CStr;
    use std::ptr;

    use crate::cpu::text_before_nul;

    const BRAND: &CStr = c"machdep.cpu.brand_string";
    const FAMILY: &CStr = c"hw.cpufamily";
    /// Room for a brand string.
    const NAME_BYTES: usize = 128;

    /// Reads the value `name` into `into` and gives the bytes written; None where the kernel has no such value, or
    /// `into` is too short for it.
    fn sysctl(name: &CStr, into: &mut [u8]) -> Option<usize> {
        let mut len = into.len();
        // SAFETY: `name` ends in a NUL, `len` is the length of `into`, and the null new value sets nothing.
        let status = unsafe {
            libc::sysctlbyname(
                name.as_ptr(),
                into.as_mut_ptr().cast(),
                &raw mut len,
                ptr::null_mut(),
                0,
            )
        };
        (status == 0).then_some(len)
    }

    pub(in crate::cpu) fn cpu() -> Option<String> {
        let mut bytes = [0; NAME_BYTES];
        let len = sysctl(BRAND, &mut bytes)?;
        text_before_nul(bytes.get(..len)?)
    }

    pub(in crate::cpu) fn cpu_id() -> Option<String> {
        let mut family = [0; size_of::<u32>()];
        let len = sysctl(FAMILY, &mut family)?;
        (len == family.len()).then(|| format!("Apple-{:#010x}", u32::from_ne_bytes(family)))
    }
}

/// `<implementer>-<part>.<variant>.<revision>` of `MIDR_EL1` as sysfs writes it, in hexadecimal.
#[cfg(any(all(target_arch = "aarch64", target_os = "linux"), test))]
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
