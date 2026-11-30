#!/bin/sh
# The binary that is passed on: the baseline processor of its architecture, and no path of the building machine in it.
# Without an argument it is built for this machine, into target/release. With a target, such as
# aarch64-unknown-linux-gnu, into target/<target>/release, linked by the linker cargo is told of for that target.
set -eu
cd "$(dirname "$0")"
target=${1:-$(rustc -vV | sed -n 's/^host: //p')}
case $target in
    x86_64-*) cpu=x86-64 ;;
    aarch64-*) cpu=generic ;;
    *)
        echo "build.sh: the probe is for x86_64 and aarch64, not $target" >&2
        exit 1
        ;;
esac
sysroot=$(rustc --print sysroot)
crates=${CARGO_HOME:-$HOME/.cargo}
RUSTFLAGS="-C target-cpu=$cpu --remap-path-prefix=$sysroot=/rustc --remap-path-prefix=$crates=/cargo" \
    exec cargo build --release ${1:+--target "$1"}
