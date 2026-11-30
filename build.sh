#!/bin/sh
# The binary that is passed on: the baseline processor of its architecture, and no path of the building machine in it.
# Without an argument it is built for this machine, into target/release. With a target, such as
# aarch64-unknown-linux-gnu, into target/<target>/release, linked by the linker cargo is told of for that target. A
# Linux target with a glibc version, such as x86_64-unknown-linux-gnu.2.28, is linked against that version by
# cargo-zigbuild, into target/<target without the version>/release. On a system that is not the target's,
# cargo-zigbuild builds for macOS and cargo-xwin for Windows.
set -eu
cd "$(dirname "$0")"
host=$(rustc -vV | sed -n 's/^host: //p')
target=${1:-$host}
case $target in
    x86_64-unknown-linux-gnu* | x86_64-apple-darwin | x86_64-pc-windows-*) flags='-C target-cpu=x86-64' ;;
    aarch64-unknown-linux-gnu* | aarch64-apple-darwin) flags='-C target-cpu=generic' ;;
    *)
        echo "build.sh: the probe is for Linux, macOS, and Windows on x86-64 or aarch64, not $target" >&2
        exit 1
        ;;
esac
# The program runs where no Visual C++ Redistributable is installed.
case $target in
    *-windows-msvc) flags="$flags -C target-feature=+crt-static" ;;
esac
case $host,$target in
    *-apple-darwin,*-apple-darwin | *-windows-*,*-windows-*) build=build ;;
    *,*-apple-darwin | *,*-linux-gnu.*) build=zigbuild ;;
    *,*-windows-msvc) build='xwin build' ;;
    *) build=build ;;
esac
# zig's linker takes a recent macOS as the oldest the program runs on, unless it is told the one rustc builds for.
case $target in
    *-apple-darwin)
        deployment=$(rustc --print deployment-target --target "$target")
        export "${deployment?}"
        ;;
esac
sysroot=$(rustc --print sysroot)
crates=${CARGO_HOME:-$HOME/.cargo}
# shellcheck disable=SC2086 # `xwin build` is two words
RUSTFLAGS="$flags --remap-path-prefix=$sysroot=/rustc --remap-path-prefix=$crates=/cargo" \
    exec cargo $build --release --locked ${1:+--target "$1"}
