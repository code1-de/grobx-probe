//! Computes the reduced grevlex Gröbner basis of the system in `instance.ms` over GF(65521) on one thread, and prints
//! whether the basis is right, how long that took, and what the processor is. It exits with status 1 where the basis is
//! wrong.
//!
//! The computation is the signature-based algorithm of grobx 0.73.3, cut down to what this one system takes it through.
//! A path that the system never takes is gone, and where taking it would be needed for a right result, the program
//! fails.

#[cfg(not(any(
    all(
        target_arch = "x86_64",
        any(target_os = "linux", target_os = "macos", windows)
    ),
    all(target_arch = "aarch64", any(target_os = "linux", target_os = "macos"))
)))]
compile_error!("the probe is for x86-64 Linux, macOS, and Windows and for aarch64 Linux and macOS");
// SSSE3 is the first extension past the baseline of x86-64 that no system's target has by itself but macOS's, which
// `.cargo/config.toml` overrides; Windows's baseline holds SSE3. A build for the building machine's own aarch64 turns
// CRC or LSE on.
#[cfg(any(
    target_feature = "ssse3",
    target_feature = "crc",
    target_feature = "lse"
))]
compile_error!(
    "build for the architecture's baseline processor: build.sh sets it, RUSTFLAGS overrides it"
);

mod cpu;
mod cycles;
mod f4;
mod field;
mod id;
mod matrix;
mod monomial;
mod narrow;
mod poly;
mod sig;
mod system;
mod table;

use std::io::Write;
use std::process::ExitCode;
use std::time::Instant;

use crate::cycles::Cycles;
use crate::table::Table;

/// The name and the version, which `--version` and `--help` start with.
macro_rules! title {
    () => {
        concat!("grobx-probe ", env!("CARGO_PKG_VERSION"))
    };
}

const VERSION: &str = concat!(title!(), "\n");

const HELP: &str = concat!(
    title!(),
    " – A speed probe. Copyright Code1 GmbH.

Usage: grobx-probe [-h | --help | -V | --version]

Computes the reduced grevlex Gröbner basis of sparse-19 over GF(65521), 19 polynomials in 19
variables: the file sparse-19-p65521.ms, in msolve's input format, of grobx's instance corpus,
grobx-corpus.zip on https://grobx.com/download.html. Prints its version, whether the basis is
right, how long that took in seconds, how many clock cycles, and what the processor and the
system are:

    version=",
    env!("CARGO_PKG_VERSION"),
    "
    correct=true
    time=4.759
    cycles=22.124e9
    cpu=<name>
    cpu-id=<id>
    simd=<extensions past the baseline>
    os=linux
    bits=64

The cycles are the program's own, without the kernel's. Where there is no count, cycles=none,
and a line cycles-error= says why: Linux gives none with a /proc/sys/kernel/perf_event_paranoid
above 2, and on macOS and Windows the probe counts none.

It is single-threaded: the time says how fast one core is, however many the machine has. It is
deterministic: its one seed is fixed, so every run does the same computation. It reads no file and
writes none.

It takes about 2.5 seconds on an Intel Core i7-14700K at 5 GHz, and needs about 500 MB of
memory. For times that compare, run it on an idle machine, pinned to one core, such as with
`taskset -c 2` on Linux, and run it several times.

Options:
  -h, --help       print this help
  -V, --version    print the version

Exit status:
  0    the basis is right, or the help or the version was written
  1    wrong basis, a failed run, or an unknown argument

The computation is the signature-based Gröbner basis algorithm of grobx 0.73.3, cut down to this
system. It runs on Linux and macOS, on x86-64 and aarch64, and on Windows on x86-64, with no
instructions past the baseline of the system and the architecture. The memory allocator is the
system's, on Linux with grobx's settings, so times compare best between machines with the same
system. License: GPL-3.0-only.

grobx: fast reduced Gröbner bases by F4 over GF(2), GF(p), and the rationals. https://grobx.com
"
);

/// FNV-1a over 128 bits of the basis text that grobx 0.73.3 writes for the system.
const EXPECTED: u128 = 0x47a4_5112_b344_36c8_b868_350a_0821_a93a;
const FNV_OFFSET: u128 = 144_066_263_297_769_815_596_495_629_667_062_367_629;
const FNV_PRIME: u128 = 309_485_009_821_345_068_724_781_371;
const HASH_SEED: u64 = 1;
/// glibc's allocator as grobx sets it, which the speed and the memory depend on.
#[cfg(target_os = "linux")]
const MALLOC: [(libc::c_int, libc::c_int); 2] = [
    (libc::M_TOP_PAD, 16 << 20),
    (libc::M_MMAP_THRESHOLD, 2 << 20),
];

/// Why the run has no result.
#[derive(Debug)]
struct Failed(&'static str);

fn digest(text: &str) -> u128 {
    text.bytes().fold(FNV_OFFSET, |hash, b| {
        (hash ^ u128::from(b)).wrapping_mul(FNV_PRIME)
    })
}

#[cfg(target_os = "linux")]
fn set_allocator() -> Result<(), Failed> {
    for (param, value) in MALLOC {
        // SAFETY: `mallopt` takes any parameter and value, and no other thread exists.
        if unsafe { libc::mallopt(param, value) } != 1 {
            return Err(Failed("mallopt refused a parameter"));
        }
    }
    Ok(())
}

fn basis() -> Result<String, Failed> {
    #[cfg(target_os = "linux")]
    set_allocator()?;
    let mut table = Table::new(HASH_SEED);
    let mut system = system::read(&mut table)?;
    let generators = std::mem::take(&mut system.generators);
    let basis = f4::run(system.field, &mut table, generators)?;
    Ok(system.write(&table, &basis))
}

fn print(text: &str) -> ExitCode {
    match std::io::stdout().write_all(text.as_bytes()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("grobx-probe: cannot write to standard output: {e}");
            ExitCode::FAILURE
        }
    }
}

fn probe() -> ExitCode {
    let cycles = Cycles::start();
    let start = Instant::now();
    let correct = match basis() {
        Ok(text) => digest(&text) == EXPECTED,
        Err(Failed(why)) => {
            eprintln!("grobx-probe: {why}");
            return ExitCode::FAILURE;
        }
    };
    let seconds = start.elapsed().as_secs_f64();
    let cycles = cycles.lines();
    let printed = print(&format!(
        "version={version}\ncorrect={correct}\ntime={seconds:.3}\n{cycles}\n{machine}\n",
        version = env!("CARGO_PKG_VERSION"),
        machine = cpu::lines()
    ));
    if correct { printed } else { ExitCode::FAILURE }
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [] => probe(),
        [arg] if arg == "-h" || arg == "--help" => print(HELP),
        [arg] if arg == "-V" || arg == "--version" => print(VERSION),
        _ => {
            eprintln!("grobx-probe: unknown arguments, see grobx-probe --help");
            ExitCode::FAILURE
        }
    }
}
