#!/usr/bin/env bash
# Baixa (uma vez, com SHA-256 fixado) o que o cross-build para webOS precisa em .build/.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p .build

fetch() { # url sha256 destino
  [ -e ".build/$3/.ok" ] && return
  local tmp=".build/$3.download"
  echo "Baixando $3..."
  curl -fsSL --retry 3 "$1" -o "$tmp"
  echo "$2  $tmp" | sha256sum -c --quiet
  rm -rf ".build/$3"; mkdir -p ".build/$3"
  tar xf "$tmp" -C ".build/$3" $4
  rm "$tmp"; touch ".build/$3/.ok"
}

fetch https://ziglang.org/download/0.15.2/zig-x86_64-linux-0.15.2.tar.xz \
  02aa270f183da276e5b5920b1dac44a63f1a49e55050ebde3aecc9eb82f93239 zig --strip-components=1
fetch https://github.com/rust-cross/cargo-zigbuild/releases/download/v0.25.1/cargo-zigbuild-x86_64-unknown-linux-musl.tar.xz \
  20a4b392889ff06823585df5df214db0ba10d083763efe2aa52f097f3fbb6715 zigbuild --strip-components=1
# SDL2 com backend webOS (janela, controle remoto, teclado virtual, ciclo de vida).
fetch https://github.com/webosbrew/SDL-webOS/releases/download/release-2.30.12-webos.8/SDL2-2.30.12-webos.tar.gz \
  451e636e88d52bdec15f1702a6903f4024748eff2727edf425f5aabbf2508960 sdl2-webos ""
