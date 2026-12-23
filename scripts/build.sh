#!/usr/bin/env bash
# Compila para a TV (ARMv7, ABI soft-float com FPU em hardware) e empacota o .ipk em dist/.
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$PWD/.build/zigbuild:$PWD/.build/zig:$HOME/.cargo/bin:$PATH"
command -v cargo >/dev/null || { echo "Rust não encontrado: instale com https://rustup.rs" >&2; exit 1; }
scripts/toolchain.sh

TARGET=armv7-unknown-linux-gnueabi
# O alvo gnueabi emula ponto flutuante por software. Toda TV webOS tem VFPv3: usa a FPU sem mudar a
# convenção de chamada.
# O SDL2 vai no pacote, em lib/.
FLAGS="-C target-cpu=cortex-a9 -C target-feature=-soft-float,+vfp3,-neon"
FLAGS+=" -L $PWD/.build/sdl2-webos/lib -C link-arg=-Wl,-rpath,\$ORIGIN/lib"
export CARGO_TARGET_ARMV7_UNKNOWN_LINUX_GNUEABI_RUSTFLAGS="$FLAGS"
# glibc 2.17: compatível com webOS TV 3 em diante.
cargo zigbuild --release --target "$TARGET.2.17"

STAGE=.build/ipk
rm -rf "$STAGE" && mkdir -p "$STAGE/lib" "$STAGE/assets" dist
node scripts/rpath.mjs "target/$TARGET/release/xavier-launcher" "$STAGE/xavier-launcher"
cp appinfo.json "$STAGE/"
cp assets/*.png assets/fonts/LICENSE-Inter.txt "$STAGE/assets/"
cp -L .build/sdl2-webos/lib/libSDL2-2.0.so.0 "$STAGE/lib/"
chmod 755 "$STAGE/xavier-launcher" "$STAGE/lib/libSDL2-2.0.so.0"
ares-package "$STAGE" -o dist
