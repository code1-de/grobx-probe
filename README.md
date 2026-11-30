# grobx-probe

A speed probe: it computes the reduced grevlex Gröbner basis of one fixed system over GF(65521) on
one core, checks the basis, and prints how long that took, how many clock cycles, and what the
processor and the system are. The computation is the signature-based algorithm of
[grobx](https://grobx.com) 0.73.3, cut down to this system.

## Purpose

The probe compares the base speed of different systems. For that it is a program that stays as it
is: it will not be optimized, and its computation will not change, so a faster time says something
about the system, not about the program. It uses one core and no instructions past the
architecture's baseline. The compiler affects the time as well: compare runs of the same binary, or
of builds by the same Rust version.

## Requirements

- Linux with glibc, on x86-64 or aarch64
- Rust 1.97 or later, such as from [rustup.rs](https://rustup.rs)
- a C compiler as the linker, such as gcc
- about 500 MB of memory to run

## Build and run

```sh
./build.sh
target/release/grobx-probe
```

`build.sh` builds for the baseline processor of the architecture, whatever the building machine has,
so that the times of different machines compare. It also keeps the building machine's paths out of
the program.

For the other architecture, name the target. This needs its Rust target (`rustup target add`) and a
linker for it, which Cargo takes from `CARGO_TARGET_<TARGET>_LINKER`. The program is then in
`target/<target>/release/`.

```sh
./build.sh aarch64-unknown-linux-gnu
```

`grobx-probe --help` explains the output and how to get times that compare.

## License

GPL-3.0-only, see [LICENSE](LICENSE). Copyright Code1 GmbH.
