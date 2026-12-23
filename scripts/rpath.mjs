// Troca DT_RUNPATH por DT_RPATH num ELF de 32 bits little-endian (o linker do Zig só gera RUNPATH).
//
// O webOS põe /usr/lib no LD_LIBRARY_PATH, que vence o RUNPATH mas não o RPATH. Sem isto a TV carrega
// o SDL2 da LG, cujos eventos de tecla têm outro layout, e o controle remoto não funciona.
import { readFileSync, writeFileSync } from "node:fs";

const [PT_DYNAMIC, DT_NULL, DT_RPATH, DT_RUNPATH] = [2, 0, 15, 29];
const [, , input, output] = process.argv;
const elf = readFileSync(input);
if (elf.readUInt32BE(0) !== 0x7f454c46 || elf[4] !== 1 || elf[5] !== 1) throw new Error("não é ELF32 LE");

const [phoff, phentsize, phnum] = [elf.readUInt32LE(28), elf.readUInt16LE(42), elf.readUInt16LE(44)];
let changed = 0;
for (let i = 0; i < phnum; i++) {
  const ph = phoff + i * phentsize;
  if (elf.readUInt32LE(ph) !== PT_DYNAMIC) continue;
  const [start, size] = [elf.readUInt32LE(ph + 4), elf.readUInt32LE(ph + 16)];
  for (let at = start; at < start + size && elf.readUInt32LE(at) !== DT_NULL; at += 8) {
    if (elf.readUInt32LE(at) === DT_RUNPATH) {
      elf.writeUInt32LE(DT_RPATH, at);
      changed++;
    }
  }
}
if (changed !== 1) throw new Error(`esperava um DT_RUNPATH, encontrei ${changed}`);
writeFileSync(output, elf);
