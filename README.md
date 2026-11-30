# grobx-probe

A speed probe: it computes the reduced grevlex Gröbner basis of one fixed system over GF(65521) on
one core, checks the basis, and prints how long that took, how many clock cycles, and what the
processor and the system are. The computation is the signature-based algorithm of
[grobx](https://grobx.com) 0.73.3, cut down to this system.

## Purpose

The probe compares the base speed of different systems. For that it is a program that stays as it
is: it will not be optimized, and its computation will not change, so a faster time says something
about the system, not about the program. It uses one core and no instructions past the baseline of
the system and the architecture. The compiler affects the time as well: compare runs of the programs
of one release, or of builds by the same Rust version. So does the system: the memory allocator is
the system's, on Linux with grobx's settings, so times compare best between machines with the same
system.

## Download

Each [release](https://github.com/code1-de/grobx-probe/releases) holds one program per system,
`grobx-probe-<version>-<system>`:

| system           | runs on                                        |
|------------------|------------------------------------------------|
| `linux-x86_64`   | Linux on x86-64, glibc 2.28 or later           |
| `linux-aarch64`  | Linux on aarch64, glibc 2.28 or later          |
| `windows-x86_64` | Windows on x86-64; the file name ends in `.exe`|
| `macos-arm64`    | macOS on Apple Silicon                         |
| `macos-x86_64`   | macOS on Intel                                 |

Download it into any directory and run it there. It needs about 500 MB of memory. On Linux and
macOS it first has to be made executable, and macOS holds back a program that a browser downloaded
until its quarantine mark is removed:

```sh
chmod +x grobx-probe-*
xattr -d com.apple.quarantine grobx-probe-*   # macOS
./grobx-probe-*
```

## Build requirements

- Linux with glibc or macOS, on x86-64 or aarch64, or Windows on x86-64
- Rust 1.97 or later, such as from [rustup.rs](https://rustup.rs)
- a C compiler's linker: gcc on Linux, the Xcode command line tools on macOS, the Visual C++ build
  tools on Windows

## Build and run

```sh
./build.sh
target/release/grobx-probe
```

`build.sh` builds for the baseline processor of the architecture, whatever the building machine has,
so that the times of different machines compare. It also keeps the building machine's paths out of
the program.

On Windows, `sh` is the one that comes with Git. For another target, name it. This needs its Rust
target (`rustup target add`), and the program is then in `target/<target>/release/`. A build for
macOS on another system needs [cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild), one
for Windows [cargo-xwin](https://github.com/rust-cross/cargo-xwin), and one for the other Linux
architecture a linker, which Cargo takes from `CARGO_TARGET_<TARGET>_LINKER`, or cargo-zigbuild
with a glibc version in the target's name, such as `aarch64-unknown-linux-gnu.2.28`.

```sh
./build.sh aarch64-unknown-linux-gnu
```

`grobx-probe --help` explains the output and how to get times that compare.

## License

GPL-3.0-only, see [LICENSE](LICENSE). Copyright Code1 GmbH.
